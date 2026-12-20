//! 绘图库统一错误类型。

use std::fmt;

/// 绘图库错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlotError {
    /// 通用错误消息。
    Message(String),
    /// 输入数据无效。
    InvalidData(String),
    /// 不支持的图型或操作。
    Unsupported(String),
    /// 文件读写错误。
    Io(String),
    /// 数据解析错误。
    Parse(String),
}

impl PlotError {
    /// 创建通用错误。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }

    /// 创建无效数据错误。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn invalid_data(message: impl Into<String>) -> Self {
        Self::InvalidData(message.into())
    }

    /// 创建不支持的图型或操作错误。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::Unsupported(message.into())
    }

    /// 创建文件读写错误。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn io(message: impl Into<String>) -> Self {
        Self::Io(message.into())
    }

    /// 创建数据解析错误。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：解析输入文本并转换为内部结构。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn parse(message: impl Into<String>) -> Self {
        Self::Parse(message.into())
    }
}

impl fmt::Display for PlotError {
    /// 功能：格式化输出（`fmt`）。
    /// 输入：`self`、`formatter`。
    /// 返回：返回 `fmt::Result`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message)
            | Self::InvalidData(message)
            | Self::Unsupported(message)
            | Self::Io(message)
            | Self::Parse(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for PlotError {}

impl From<String> for PlotError {
    /// 功能：从（`from`）。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

impl From<&str> for PlotError {
    /// 功能：从（`from`）。
    /// 输入：`message`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn from(message: &str) -> Self {
        Self::Message(message.to_owned())
    }
}

impl From<std::io::Error> for PlotError {
    /// 功能：从（`from`）。
    /// 输入：`error`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<serde_json::Error> for PlotError {
    /// 功能：从（`from`）。
    /// 输入：`error`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn from(error: serde_json::Error) -> Self {
        Self::Parse(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `converts_common_error_sources` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn converts_common_error_sources() {
        assert_eq!(
            PlotError::from("message"),
            PlotError::Message("message".into())
        );
        assert!(matches!(
            PlotError::from(std::io::Error::other("io")),
            PlotError::Io(message) if message.contains("io")
        ));
        let parse = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        assert!(matches!(PlotError::from(parse), PlotError::Parse(_)));
    }
}
