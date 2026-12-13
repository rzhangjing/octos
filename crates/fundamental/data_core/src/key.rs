//! 每个存储对象使用的 8 字段整数 Key。
//!
//! 字段本身刻意不设类型：[`crate::TypeSchema`] 为每个数据族赋予含义。
//! 排序使用 8 个 `i64` 的自然字典序，因此前缀和范围扫描可以直接作用于
//! `BTreeMap<Key8, _>`。

/// 在类型内标识一个对象的 8 个 `i64` 字段。
///
/// Key 按值复制、哈希和排序。有符号值按普通 `i64` 比较排序（不是补码位模式），
/// 因此前缀范围用 `i64::MIN` 和 `i64::MAX` 构造。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key8(
    /// 按 schema 顺序排列的 8 个索引字段。
    pub [i64; 8],
);

// 实现说明（靠近实现，避免头部文档过期）：
//
// Key 是 Copy 值语义，修改返回新值。
// 前缀范围用未指定字段的 MIN/MAX 构造闭区间。
// sortable_bytes 只用于外部有序 KV，内部索引使用 Ord。
//
// Key8 是 Copy 值语义。
// 前缀范围使用 MIN/MAX。
// sortable_bytes 仅用于外部有序 KV。

impl Key8 {
    /// 用 8 个字段构造 Key。
    pub const fn new(fields: [i64; 8]) -> Self {
        Self(fields)
    }

    /// 读取一个字段；索引超出 `0..8` 时返回 `None`。
    pub fn get(&self, index: usize) -> Option<i64> {
        self.0.get(index).copied()
    }

    /// 返回替换一个字段后的副本。
    pub fn with(self, index: usize, value: i64) -> Option<Self> {
        if index >= self.0.len() {
            return None;
        }
        // 先复制再修改，避免影响原 Key（Key 是 Copy 值语义）。
        let mut fields = self.0;
        fields[index] = value;
        Some(Self(fields))
    }

    /// 判断 `prefix` 是否匹配本 Key 的前导字段。
    pub fn starts_with(&self, prefix: &[i64]) -> bool {
        prefix.len() <= self.0.len() && self.0[..prefix.len()] == *prefix
    }

    /// 前导字段前缀的闭区间上下界。
    ///
    /// 返回 `None` 表示前缀长度超过 8。
    pub fn prefix_range(prefix: &[i64]) -> Option<(Self, Self)> {
        if prefix.len() > 8 {
            return None;
        }
        // 未指定的尾部字段分别取最小值和最大值，形成完整闭区间。
        let mut lo = [i64::MIN; 8];
        let mut hi = [i64::MAX; 8];
        lo[..prefix.len()].copy_from_slice(prefix);
        hi[..prefix.len()].copy_from_slice(prefix);
        Some((Self(lo), Self(hi)))
    }

    /// 适合外部有序 KV 的大端、翻符号位编码。
    ///
    /// 翻转符号位可把有符号 `i64` 的排序映射为无符号字节序，因此字节字典序
    /// 比较与 [`Key8`] 的 [`Ord`] 一致。
    pub fn sortable_bytes(&self) -> [u8; 64] {
        // 每个 i64 固定编码为 8 字节，总长度因此固定为 64 字节。
        let mut out = [0u8; 64];
        for (index, value) in self.0.iter().enumerate() {
            // 翻转最高位，把有符号排序映射为无符号排序。
            let sortable = (*value as u64) ^ 0x8000_0000_0000_0000;
            out[index * 8..index * 8 + 8].copy_from_slice(&sortable.to_be_bytes());
        }
        out
    }
}

impl From<[i64; 8]> for Key8 {
    fn from(fields: [i64; 8]) -> Self {
        Self(fields)
    }
}

impl From<Key8> for [i64; 8] {
    fn from(key: Key8) -> Self {
        key.0
    }
}

#[cfg(test)]
mod tests {
    use super::Key8;

    // 测试 `prefix_range_covers_every_suffix`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn prefix_range_covers_every_suffix() {
        let (lo, hi) = Key8::prefix_range(&[1, 2]).expect("two-field prefix");
        assert_eq!(lo.0[..2], [1, 2]);
        assert_eq!(hi.0[..2], [1, 2]);
        assert_eq!(lo.0[2..], [i64::MIN; 6]);
        assert_eq!(hi.0[2..], [i64::MAX; 6]);
        assert!(Key8::new([1, 2, i64::MIN, 0, 0, 0, 0, 0]) >= lo);
        assert!(Key8::new([1, 2, i64::MAX, 0, 0, 0, 0, 0]) <= hi);
    }

    // 测试 `prefix_range_rejects_more_than_eight_fields`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn prefix_range_rejects_more_than_eight_fields() {
        assert!(Key8::prefix_range(&[0; 9]).is_none());
    }

    // 测试 `sortable_bytes_order_matches_numeric_order`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn sortable_bytes_order_matches_numeric_order() {
        let values = [i64::MIN, -10, -1, 0, 1, 10, i64::MAX];
        let keys: Vec<Key8> = values
            .iter()
            .map(|value| Key8::new([*value, 0, 0, 0, 0, 0, 0, 0]))
            .collect();
        for pair in keys.windows(2) {
            assert!(pair[0] < pair[1]);
            assert!(pair[0].sortable_bytes() < pair[1].sortable_bytes());
        }
    }

    // 测试 `with_rejects_an_out_of_range_field`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn with_rejects_an_out_of_range_field() {
        let key = Key8::default();
        assert!(key.with(8, 1).is_none());
        assert_eq!(key.with(7, 1).expect("last field").0[7], 1);
    }
}
