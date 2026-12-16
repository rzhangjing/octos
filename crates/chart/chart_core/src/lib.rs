//! 图表领域的共享类型。
//!
//! 本 crate 不依赖 GPUI、WebView 或 ECharts 运行时，只定义可序列化的
//! 路由、标识、主题和错误，供协议、宿主、规格和前端桥接共享。

use serde::{Deserialize, Serialize};
use std::fmt;

/// ECharts option 文档。保持为 JSON 值，避免在 Rust 侧重写 ECharts API。
pub type EChartsOption = serde_json::Value;

/// 图表实例唯一标识。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChartId(pub String);

impl ChartId {
    /// 创建图表 ID。
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// 读取字符串形式。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ChartId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for ChartId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// 图表类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    /// 折线图。
    #[default]
    Line,
    /// 柱状图。
    Bar,
    /// 散点图。
    Scatter,
    /// 饼图。
    Pie,
    /// 仪表盘。
    Gauge,
    /// 热力图。
    Heatmap,
    /// 其他标准 ECharts 类型。
    Custom,
}

/// 图表主题。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartTheme {
    /// 浅色主题。
    Light,
    /// 深色主题。
    Dark,
    /// 跟随应用设置。
    #[default]
    Auto,
}

/// 图表路由描述。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartRoute {
    /// 图表 ID。
    pub id: ChartId,
    /// 路由标题。
    pub title: String,
    /// 图表类型。
    #[serde(default)]
    pub kind: ChartKind,
    /// 数据集标识；由数据服务解释。
    #[serde(default)]
    pub dataset: Option<String>,
}

/// 图表数据引用。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartDataRef {
    /// 图表 ID。
    pub chart_id: ChartId,
    /// 数据集标识。
    pub dataset: String,
}

/// 图表页面的主题消息。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartThemeMode {
    /// 浅色。
    Light,
    /// 深色。
    Dark,
    /// 跟随宿主。
    Auto,
}

impl From<ChartTheme> for ChartThemeMode {
    fn from(value: ChartTheme) -> Self {
        match value {
            ChartTheme::Light => Self::Light,
            ChartTheme::Dark => Self::Dark,
            ChartTheme::Auto => Self::Auto,
        }
    }
}

/// 图表层错误。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartError {
    /// 路由或标识非法。
    InvalidId(String),
    /// 序列化或反序列化失败。
    Serialization(String),
    /// 图表宿主失败。
    Host(String),
    /// 数据查询失败。
    Data(String),
    /// 请求的图表不存在。
    NotFound(String),
    /// 协议版本不兼容。
    Protocol(String),
}

impl fmt::Display for ChartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(message) => write!(formatter, "invalid chart id: {message}"),
            Self::Serialization(message) => write!(formatter, "chart serialization: {message}"),
            Self::Host(message) => write!(formatter, "chart host: {message}"),
            Self::Data(message) => write!(formatter, "chart data: {message}"),
            Self::NotFound(message) => write!(formatter, "chart not found: {message}"),
            Self::Protocol(message) => write!(formatter, "chart protocol: {message}"),
        }
    }
}

impl std::error::Error for ChartError {}

/// 将 serde_json 错误转换为图表错误。
impl From<serde_json::Error> for ChartError {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_ids_roundtrip_through_json() {
        let id = ChartId::from("target-42");
        let encoded = serde_json::to_string(&id).unwrap();
        let decoded: ChartId = serde_json::from_str(&encoded).unwrap();
        assert_eq!(id, decoded);
    }

    #[test]
    fn theme_mode_maps_from_theme() {
        assert_eq!(ChartThemeMode::from(ChartTheme::Dark), ChartThemeMode::Dark);
    }

    #[test]
    fn chart_error_is_displayable() {
        let error = ChartError::Host("webview offline".into());
        assert!(error.to_string().contains("webview offline"));
    }
}
