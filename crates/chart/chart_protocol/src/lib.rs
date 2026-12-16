//! GPUI 图表宿主与 WebView 页面之间的协议。
//!
//! 协议只承载控制消息和事件；ECharts option 仍是完整 JSON 文档，
//! 不在协议层封装或改写 ECharts API。

use chart_core::{ChartDataRef, ChartId, ChartRoute, ChartThemeMode, EChartsOption};
use serde::{Deserialize, Serialize};

/// 当前协议版本。
pub const PROTOCOL_VERSION: u32 = 1;

/// 带请求 ID 和版本号的协议信封。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envelope<T> {
    /// 协议版本。
    pub version: u32,
    /// 请求关联 ID。
    pub request_id: u64,
    /// 消息内容。
    pub payload: T,
}

impl<T> Envelope<T> {
    /// 创建当前版本的信封。
    pub fn new(request_id: u64, payload: T) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request_id,
            payload,
        }
    }
}

/// Host 发往 WebView 的命令。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostCommand {
    /// 初始化页面。
    Init {
        /// 初始路由。
        route: Option<ChartRoute>,
        /// 初始主题。
        theme: ChartThemeMode,
    },
    /// 切换页面路由。
    SetRoute {
        /// 新路由。
        route: ChartRoute,
    },
    /// 设置完整 ECharts option。
    SetOption {
        /// 图表 ID。
        chart_id: ChartId,
        /// ECharts option。
        option: EChartsOption,
        /// 是否替换旧 option。
        not_merge: bool,
    },
    /// 增量更新 ECharts option。
    UpdateOption {
        /// 图表 ID。
        chart_id: ChartId,
        /// 部分 option。
        option: EChartsOption,
    },
    /// 替换图表数据。
    SetData {
        /// 图表 ID。
        chart_id: ChartId,
        /// 图表数据。
        data: serde_json::Value,
    },
    /// 调整图表区域尺寸。
    Resize {
        /// 图表 ID。
        chart_id: ChartId,
        /// 宽，像素。
        width: f32,
        /// 高，像素。
        height: f32,
    },
    /// 切换主题。
    SetTheme {
        /// 主题模式。
        theme: ChartThemeMode,
    },
    /// 设置可见性。
    SetVisibility {
        /// 图表 ID。
        chart_id: ChartId,
        /// 是否可见。
        visible: bool,
    },
    /// 销毁图表实例。
    Dispose {
        /// 图表 ID。
        chart_id: ChartId,
    },
    /// 关闭页面。
    Shutdown,
}

/// WebView 发回 Host 的事件。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WebEvent {
    /// 页面初始化完成。
    Ready,
    /// 图表渲染完成。
    Rendered {
        /// 图表 ID。
        chart_id: ChartId,
    },
    /// 图表点击。
    ChartClicked {
        /// 图表 ID。
        chart_id: ChartId,
        /// 系列下标。
        series_index: Option<usize>,
        /// 数据下标。
        data_index: Option<usize>,
        /// 被点击的值。
        value: Option<serde_json::Value>,
    },
    /// 框选事件。
    BrushSelected {
        /// 图表 ID。
        chart_id: ChartId,
        /// ECharts 原始选区数据。
        selected: serde_json::Value,
    },
    /// 数据缩放事件。
    DataZoom {
        /// 图表 ID。
        chart_id: ChartId,
        /// 起始百分比。
        start: f64,
        /// 结束百分比。
        end: f64,
    },
    /// 页面请求数据。
    RequestData {
        /// 图表 ID。
        chart_id: ChartId,
        /// 数据集标识。
        dataset: Option<String>,
    },
    /// 页面错误。
    Error {
        /// 关联图表。
        chart_id: Option<ChartId>,
        /// 错误文本。
        message: String,
    },
    /// 性能指标。
    Metrics {
        /// 首次渲染耗时，毫秒。
        first_render_ms: Option<f64>,
        /// 当前渲染帧耗时，毫秒。
        frame_ms: Option<f64>,
        /// 可见图表数量。
        visible_charts: usize,
    },
}

/// 双向桥接消息。
///
/// 使用 untagged 形式：命令和事件本身都有 `type` 字段，页面和宿主
/// 只需发送对应方向的消息对象。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BridgeMessage {
    /// Host 到 WebView。
    Host(HostCommand),
    /// WebView 到 Host。
    Web(WebEvent),
}

impl BridgeMessage {
    /// 把消息编码为 JSON 文本。
    pub fn to_json(&self) -> Result<String, chart_core::ChartError> {
        Ok(serde_json::to_string(self)?)
    }

    /// 从 JSON 文本解析消息。
    pub fn from_json(value: &str) -> Result<Self, chart_core::ChartError> {
        Ok(serde_json::from_str(value)?)
    }
}

/// 校验协议版本并解码类型化信封。
pub fn decode_envelope<T>(value: &str) -> Result<Envelope<T>, chart_core::ChartError>
where
    T: for<'de> Deserialize<'de>,
{
    let envelope: Envelope<T> = serde_json::from_str(value)?;
    if envelope.version != PROTOCOL_VERSION {
        return Err(chart_core::ChartError::Protocol(format!(
            "expected protocol version {PROTOCOL_VERSION}, got {}",
            envelope.version
        )));
    }
    Ok(envelope)
}

/// 编码类型化信封。
pub fn encode_envelope<T>(request_id: u64, payload: T) -> Result<String, chart_core::ChartError>
where
    T: Serialize,
{
    Ok(serde_json::to_string(&Envelope::new(request_id, payload))?)
}

/// 数据引用校验辅助类型。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataReference {
    /// 数据集标识。
    pub dataset: String,
    /// 图表 ID。
    pub chart_id: ChartId,
}

impl From<ChartDataRef> for DataReference {
    fn from(value: ChartDataRef) -> Self {
        Self {
            dataset: value.dataset,
            chart_id: value.chart_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chart_core::ChartId;

    #[test]
    fn host_command_roundtrips() {
        let command = HostCommand::SetOption {
            chart_id: ChartId::from("c1"),
            option: serde_json::json!({"series": [{"type": "line", "data": [1, 2]}]}),
            not_merge: true,
        };
        let json = encode_envelope(7, command.clone()).unwrap();
        let envelope: Envelope<HostCommand> = decode_envelope(&json).unwrap();
        assert_eq!(envelope.request_id, 7);
        assert_eq!(envelope.payload, command);
    }

    #[test]
    fn bridge_message_roundtrips() {
        let message = BridgeMessage::Web(WebEvent::ChartClicked {
            chart_id: ChartId::from("c1"),
            series_index: Some(0),
            data_index: Some(3),
            value: Some(serde_json::json!(12.5)),
        });
        let json = message.to_json().unwrap();
        assert_eq!(BridgeMessage::from_json(&json).unwrap(), message);
    }

    #[test]
    fn host_bridge_message_is_a_direct_command() {
        let message = BridgeMessage::Host(HostCommand::Shutdown);
        let json = message.to_json().unwrap();
        assert_eq!(json, r#"{"type":"shutdown"}"#);
    }

    #[test]
    fn unknown_protocol_version_is_rejected() {
        let raw = r#"{"version":99,"request_id":1,"payload":{"type":"shutdown"}}"#;
        assert!(decode_envelope::<HostCommand>(raw).is_err());
    }
}
