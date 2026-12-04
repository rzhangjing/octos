//! 一条用户操作，以及从数据库读出的记录。
//!
//! 这里有三层数据结构：
//!
//! * [`OperationLog`] —— 调用方构造的「待记录操作」，字段可选、内容未经校验；
//! * `PendingLog` —— 入队后的形态，多了记录器打的时间点，仅 crate 内部可见；
//! * [`LogEntry`] —— 从数据库读出的「已成事实」的记录，字段已规范化为最终值。
//!
//! 三者之间的转换由 [`OperationLog::normalize`] 与存储层负责，方向都是单向的。

use time::OffsetDateTime;

use crate::error::{Error, Result};

/// 操作人 ID 的最大长度。
///
/// 按字符（不是字节）计算，中文 ID 不会被误判为超长。
pub const MAX_USER_ID: usize = 64;
/// 操作人显示名的最大长度。
pub const MAX_USER_NAME: usize = 64;
/// 动作名的最大长度。
pub const MAX_ACTION: usize = 64;
/// 操作对象的最大长度。
pub const MAX_TARGET: usize = 128;
/// 结果描述的最大长度。
pub const MAX_RESULT: usize = 64;
/// 详情文本的最大长度（超出截断）。
///
/// 详情是唯一允许截断的字段：它会带上变更前后等大段信息，
/// 而截断比拒绝写入更符合「审计留痕」的目标。
pub const MAX_DETAIL: usize = 4096;

/// 一条待记录的用户操作。
///
/// 只有用户发起的操作才应该构造它；系统自身的动作（定时任务、初始化、内部补偿）
/// 不要调用记录器——这是「只记录用户操作」的边界。
///
/// 发生时间不需要填：`Recorder::log()` 会用当前时间打点，并保证时间戳严格递增。
///
/// 所有字段都是公开的，但推荐用构建器方法（[`Self::target`] 等）逐步补充，
/// 这样调用处读起来更接近自然语言。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationLog {
    /// 操作人 ID（登录名、用户 ID）。
    ///
    /// 必填；经 [`Self::normalize`] 去空白后不能为空，且不超过 [`MAX_USER_ID`]。
    pub user_id: String,
    /// 操作人显示名（可选，便于阅读）。
    ///
    /// 空字符串会被规范化为 `None`，因此不必区分「没填」与「填了空串」。
    pub user_name: Option<String>,
    /// 做了什么，如 `删除订单`、`导出报表`。
    ///
    /// 必填；去空白后不能为空，且不超过 [`MAX_ACTION`]。
    pub action: String,
    /// 操作对象，如 `order:O-88231`。
    ///
    /// 建议用「类型:标识」的形式，既能直接展示，也便于关键字检索。
    pub target: Option<String>,
    /// 结果，如 `成功` / `失败：余额不足`。
    pub result: Option<String>,
    /// 附加信息：参数、变更前后、失败原因（超长自动截断）。
    ///
    /// 超过 [`MAX_DETAIL`] 时保留前 `MAX_DETAIL` 个字符并追加省略号，
    /// 因此最终长度最多为 `MAX_DETAIL + 1`。
    pub detail: Option<String>,
}

impl OperationLog {
    /// 新建一条操作记录。
    ///
    /// `user_id` 与 `action` 为必填项；其余字段留空，随后用
    /// [`Self::with_user_name`]、[`Self::target`]、[`Self::result`]、
    /// [`Self::detail`] 补充。参数接受任何 `Into<String>` 类型。
    pub fn new(user_id: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            user_id: user_id.into(),
            user_name: None,
            action: action.into(),
            target: None,
            result: None,
            detail: None,
        }
    }

    /// 补充操作人显示名。
    ///
    /// 纯展示用途，不参与任何匹配逻辑（关键字检索会匹配它）。
    #[must_use]
    pub fn with_user_name(mut self, user_name: impl Into<String>) -> Self {
        self.user_name = Some(user_name.into());
        self
    }

    /// 指定操作对象。
    ///
    /// 建议写成 `order:O-88231` 这类「类型:标识」，便于人工阅读与关键字检索。
    #[must_use]
    pub fn target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// 指定结果。
    ///
    /// 失败也应被记录并明确写出原因，审计价值往往高于成功记录。
    #[must_use]
    pub fn result(mut self, result: impl Into<String>) -> Self {
        self.result = Some(result.into());
        self
    }

    /// 指定附加信息。
    ///
    /// 内容可以很长，[`Self::normalize`] 会做截断，因此调用方无需自行裁剪。
    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// 去空白、校验长度、截断详情。
    ///
    /// 校验顺序：先 trim 必填字段并判空，再检查长度，最后处理可选字段
    /// （空白串折叠为 `None`）与详情截断。
    ///
    /// 错误：必填字段为空或超长时返回 [`Error::Invalid`]；
    /// 详情永不报错，只会被截断。
    pub(crate) fn normalize(mut self) -> Result<Self> {
        self.user_id = self.user_id.trim().to_owned();
        self.action = self.action.trim().to_owned();
        if self.user_id.is_empty() {
            return Err(Error::Invalid("user_id 不能为空".to_owned()));
        }
        if self.action.is_empty() {
            return Err(Error::Invalid("action 不能为空".to_owned()));
        }
        check_len("user_id", &self.user_id, MAX_USER_ID)?;
        check_len("action", &self.action, MAX_ACTION)?;

        self.user_name = normalize_opt(self.user_name, MAX_USER_NAME, "user_name")?;
        self.target = normalize_opt(self.target, MAX_TARGET, "target")?;
        self.result = normalize_opt(self.result, MAX_RESULT, "result")?;
        // 详情只截断、不拒绝：它是唯一允许超长的字段。
        self.detail = match self.detail {
            Some(detail) => {
                let detail = detail.trim();
                if detail.is_empty() {
                    None
                } else {
                    Some(truncate(detail, MAX_DETAIL))
                }
            }
            None => None,
        };
        Ok(self)
    }
}

/// 入队后的记录：内容 + 记录器打的时间点。
///
/// 仅 crate 内部使用：由 `Recorder::log` 构造，由存储层消费。
/// 它存在的意义是把「打点」与「入队」放在同一处，避免调用方伪造时间。
#[derive(Clone, Debug)]
pub(crate) struct PendingLog {
    /// 记录器在入队瞬间读到的时间；写入时会被调整为严格递增的微秒时间戳。
    pub(crate) occurred_at: OffsetDateTime,
    /// 已经规范化过的操作内容。
    pub(crate) log: OperationLog,
}

/// 从数据库读出的一条记录。
///
/// 与 [`OperationLog`] 的区别：时间戳一定存在（它是主键），
/// 且所有字段都已是规范化后的最终值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// 发生时间，也是这条记录的主键。
    ///
    /// 由写入线程保证严格递增，因此可以直接作为翻页游标。
    pub occurred_at: OffsetDateTime,
    /// 操作人 ID。
    pub user_id: String,
    /// 操作人显示名。
    pub user_name: Option<String>,
    /// 做了什么。
    pub action: String,
    /// 操作对象。
    pub target: Option<String>,
    /// 结果。
    pub result: Option<String>,
    /// 附加信息。
    pub detail: Option<String>,
}

/// 校验字段的字符数不超过 `max`。
///
/// 参数：`field` 为字段名（用于错误消息），`value` 为已 trim 的值，
/// `max` 为上限。超长时返回 [`Error::Invalid`]。
fn check_len(field: &str, value: &str, max: usize) -> Result<()> {
    if value.chars().count() > max {
        return Err(Error::Invalid(format!("{field} 超过 {max} 个字符")));
    }
    Ok(())
}

/// 规范化可选字段：trim、空白折叠为 `None`、超长报错。
///
/// 参数：`value` 为原始可选值，`max` 为字符数上限，`field` 为字段名。
fn normalize_opt(value: Option<String>, max: usize, field: &str) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    check_len(field, value, max)?;
    Ok(Some(value.to_owned()))
}

/// 按字符截断文本，并在末尾追加省略号 `…`。
///
/// 字符数不超过 `max` 时原样返回；否则保留前 `max` 个字符再加一个省略号，
/// 因此返回值长度最多为 `max + 1`。按字符而非字节切分，不会产生非法 UTF-8。
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

/// 单元测试：校验、去空白、可选字段折叠与详情截断。
#[cfg(test)]
mod tests {
    use super::*;

    /// 空白（含全角空格之外的普通空白）的操作人或动作必须在入队前被拒绝。
    #[test]
    fn rejects_empty_identity_and_action() {
        assert!(OperationLog::new(" ", "登录").normalize().is_err());
        assert!(OperationLog::new("u-1", "  ").normalize().is_err());
    }

    /// 必填字段会被 trim，可选字段的纯空白会被折叠成 `None`。
    #[test]
    fn trims_and_drops_empty_optionals() {
        let log = OperationLog::new(" u-1 ", " 登录 ")
            .target("   ")
            .result(" 成功 ")
            .normalize()
            .expect("valid");
        assert_eq!(log.user_id, "u-1");
        assert_eq!(log.action, "登录");
        assert_eq!(log.target, None);
        assert_eq!(log.result.as_deref(), Some("成功"));
    }

    /// 超长详情会被截断，且长度恰为 `MAX_DETAIL + 1`（含省略号）。
    #[test]
    fn truncates_oversized_detail() {
        let log = OperationLog::new("u-1", "导出")
            .detail("x".repeat(MAX_DETAIL + 100))
            .normalize()
            .expect("valid");
        let detail = log.detail.expect("detail");
        assert_eq!(detail.chars().count(), MAX_DETAIL + 1);
        assert!(detail.ends_with('…'));
    }
}
