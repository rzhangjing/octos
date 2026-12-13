//! 作用于 8 个 Key 字段的谓词。
//!
//! 一个过滤器是各字段规则的 AND 组合。它刻意只包含数据：存储核不需要知道
//! 字段的业务含义就能求值。
//!

use crate::{DataError, Key8};

/// 单个字段的限制。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum KeyRule {
    /// 不限制该字段。
    #[default]
    Any,
    /// 精确等于某个值。
    Eq(i64),
    /// 属于给定的候选集合。
    In(Vec<i64>),
    /// 位于闭区间。
    Range {
        /// 下界，包含。
        lo: i64,
        /// 上界，包含。
        hi: i64,
    },
}

impl KeyRule {
    fn matches(&self, value: i64) -> bool {
        match self {
            Self::Any => true,
            Self::Eq(expected) => value == *expected,
            Self::In(values) => values.contains(&value),
            Self::Range { lo, hi } => value >= *lo && value <= *hi,
        }
    }

    fn is_any(&self) -> bool {
        matches!(self, Self::Any)
    }
}

/// 8 个 Key 字段限制的 AND 组合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyFilter {
    /// 每个 Key 字段一条规则，位置即字段下标。
    rules: [KeyRule; 8],
    /// 构造期间是否出现越界字段。
    invalid_field: bool,
    /// 构造期间是否出现同一字段的冲突规则。
    conflict: bool,
}

// 实现说明（靠近实现，文件头只保留用途）：
//
// 规则组合：
//   8 个字段各一条规则；
//   多个字段之间是 AND；
//   同一字段重复设置视为冲突；
//   空过滤器表示全部，但清除接口会拒绝。
//
// 匹配：
//   Any 始终为真；
//   Eq 比较单值；
//   In 检查候选集合；
//   Range 是闭区间。
//
// 前缀优化：
//   从字段 0 开始连续的 Eq 可以交给 BTree 前缀扫描；
//   一旦遇到非 Eq 就停止；
//   剩余字段仍由 matches 做二次过滤。
//
// 错误：
//   越界字段 -> InvalidKeyField；
//   冲突规则 -> ConflictingFilter；
//   清除时无限制 -> UnrestrictedClear。
//
// 过滤器是纯值对象，可安全复用。
// 清除时必须要求受限过滤器。
// 空过滤器表示全部。
// 字段越界和冲突由 validate 报告。

impl KeyFilter {
    pub fn new() -> Self {
        Self::default()
    }

    /// 把一个字段限制为精确值。
    ///
    /// 这是最常用的构造方式；如果要组合多个字段，可以连续调用。
    pub fn eq(mut self, field: usize, value: i64) -> Self {
        // 规则写入由 `set` 统一处理字段越界和重复规则。
        self.set(field, KeyRule::Eq(value));
        self
    }

    /// 把一个字段限制为多个候选值之一。
    ///
    /// 空集合不会匹配任何 Key；清除接口会因此得到零删除，而不是误删。
    pub fn in_values(mut self, field: usize, values: Vec<i64>) -> Self {
        self.set(field, KeyRule::In(values));
        self
    }

    /// 把一个字段限制为闭区间。
    ///
    /// `lo > hi` 视为冲突规则，调用 `validate` 时会返回错误。
    pub fn range(mut self, field: usize, lo: i64, hi: i64) -> Self {
        // 先记录区间本身是否合法，再把规则交给统一的 set 路径。
        if lo > hi {
            self.conflict = true;
        }
        self.set(field, KeyRule::Range { lo, hi });
        self
    }

    /// 精确匹配这个 Key。
    ///
    /// 等价于给 8 个字段分别设置 `Eq`，通常走哈希索引而不是前缀扫描。
    pub fn exact(key: Key8) -> Self {
        let mut filter = Self::new();
        for (field, value) in key.0.iter().enumerate() {
            filter.rules[field] = KeyRule::Eq(*value);
        }
        filter
    }

    /// 是否至少限制了一个字段。
    pub fn is_restricted(&self) -> bool {
        self.rules.iter().any(|rule| !rule.is_any())
    }

    pub fn is_conflicted(&self) -> bool {
        // 冲突标志只在构造阶段设置，之后保持稳定，便于统一校验。
        self.conflict
    }

    pub fn has_invalid_field(&self) -> bool {
        self.invalid_field
    }

    /// 校验结构；可选择要求过滤器必须带限制。
    pub fn validate(&self, require_restricted: bool) -> Result<(), DataError> {
        if self.invalid_field {
            // 越界字段优先报告，因为后续规则索引无法可靠解释。
            return Err(DataError::InvalidKeyField);
        }
        if self.conflict {
            // 同一字段两条规则会让 AND 语义变得不可预测。
            return Err(DataError::ConflictingFilter);
        }
        if require_restricted && !self.is_restricted() {
            return Err(DataError::UnrestrictedClear);
        }
        Ok(())
    }

    /// 前导连续精确匹配字段。
    ///
    /// 用于把 `[Eq, Eq, Any, ...]` 转成主索引前缀扫描。
    pub fn leading_eq_prefix(&self) -> Option<Vec<i64>> {
        // 只有从字段 0 开始连续出现的 Eq 才能直接交给 BTree 前缀扫描。
        let mut prefix = Vec::new();
        for rule in &self.rules {
            match rule {
                KeyRule::Eq(value) => prefix.push(*value),
                _ => break,
            }
        }
        if prefix.is_empty() {
            None
        } else {
            Some(prefix)
        }
    }

    /// 判断 Key 是否满足所有已配置的字段规则。
    pub fn matches(&self, key: &Key8) -> bool {
        // 每个字段独立匹配，整体是 AND；Any 始终返回 true。
        self.rules
            .iter()
            .enumerate()
            .all(|(field, rule)| rule.matches(key.0[field]))
    }

    fn set(&mut self, field: usize, rule: KeyRule) {
        if field >= self.rules.len() {
            self.invalid_field = true;
            return;
        }
        if !self.rules[field].is_any() {
            self.conflict = true;
        }
        self.rules[field] = rule;
    }
}

#[cfg(test)]
mod tests {
    use super::KeyFilter;
    use crate::{DataError, Key8};

    fn key() -> Key8 {
        Key8::new([10, 20, 30, 40, 50, 60, 70, 80])
    }

    // 测试 `multiple_fields_are_anded`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn multiple_fields_are_anded() {
        let filter = KeyFilter::new().eq(0, 10).eq(2, 30);
        assert!(filter.matches(&key()));
        assert!(!filter.matches(&Key8::new([10, 20, 31, 40, 50, 60, 70, 80])));
    }

    // 测试 `in_and_range_match_inclusively`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn in_and_range_match_inclusively() {
        let filter = KeyFilter::new().in_values(1, vec![20, 21]).range(2, 30, 30);
        assert!(filter.matches(&key()));
        assert!(!KeyFilter::new().range(2, 31, 40).matches(&key()));
    }

    // 测试 `leading_eq_prefix_stops_at_the_first_non_eq`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn leading_eq_prefix_stops_at_the_first_non_eq() {
        let filter = KeyFilter::new().eq(0, 10).eq(1, 20).range(2, 0, 100);
        assert_eq!(filter.leading_eq_prefix(), Some(vec![10, 20]));
        assert_eq!(KeyFilter::new().range(0, 0, 10).leading_eq_prefix(), None);
    }

    // 测试 `duplicate_field_rule_is_reported_as_conflict`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn duplicate_field_rule_is_reported_as_conflict() {
        let filter = KeyFilter::new().eq(0, 1).eq(0, 2);
        assert_eq!(filter.validate(true), Err(DataError::ConflictingFilter));
    }

    // 测试 `unrestricted_filter_requires_an_explicit_clear`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn unrestricted_filter_requires_an_explicit_clear() {
        let filter = KeyFilter::new();
        assert!(!filter.is_restricted());
        assert_eq!(filter.validate(true), Err(DataError::UnrestrictedClear));
        assert!(filter.validate(false).is_ok());
    }

    // 测试 `invalid_field_is_reported`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn invalid_field_is_reported() {
        let filter = KeyFilter::new().eq(8, 1);
        assert_eq!(filter.validate(false), Err(DataError::InvalidKeyField));
    }

    // 测试 `exact_matches_only_that_key`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn exact_matches_only_that_key() {
        let filter = KeyFilter::exact(key());
        assert!(filter.matches(&key()));
        assert!(!filter.matches(&Key8::default()));
    }
}
