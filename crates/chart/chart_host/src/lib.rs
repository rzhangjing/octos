//! GPUI 中的 WebView 图表宿主。
//!
//! 一个 `ChartHost` 对应一个 WebView 实体。GPUI 只负责给它矩形区域、
//! 处理窗口生命周期和把协议消息转发给页面；不解析 ECharts option。

use std::sync::mpsc::{self, Receiver};

use chart_core::ChartError;
use chart_protocol::{BridgeMessage, WebEvent};
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled as _, Window, div,
};
use gpui_webview::WebView;
use wry::WebViewBuilder;

mod server;

use server::StaticServer;

fn bootstrap_script(initial_messages: &[String]) -> String {
    let initial = initial_messages.join(",");
    format!(
        r#"
(function () {{
    window.__CHART_HOST_PENDING__ = window.__CHART_HOST_PENDING__ || [];
    window.__CHART_HOST_PENDING__.push(...[{initial}]);
    window.__CHART_PAGE_READY__ = false;
    window.__CHART_PAGE_HANDLE__ = null;
    window.__CHART_HOST_DISPATCH__ = function (message) {{
        if (window.__CHART_PAGE_READY__ && window.__CHART_PAGE_HANDLE__) {{
            window.__CHART_PAGE_HANDLE__(message);
        }} else {{
            window.__CHART_HOST_PENDING__.push(message);
        }}
    }};
}})();
"#
    )
}

/// 图表宿主错误。
#[derive(Debug)]
pub enum ChartHostError {
    /// wry WebView 创建或操作失败。
    WebView(String),
    /// 桥接消息编码失败。
    Bridge(ChartError),
    /// 页面加载失败。
    Load(String),
    /// 页面静态资源缺失或无法启动本地服务。
    Asset(String),
}

impl std::fmt::Display for ChartHostError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WebView(message) => write!(formatter, "webview: {message}"),
            Self::Bridge(error) => write!(formatter, "bridge: {error}"),
            Self::Load(message) => write!(formatter, "load: {message}"),
            Self::Asset(message) => write!(formatter, "asset: {message}"),
        }
    }
}

impl std::error::Error for ChartHostError {}

impl From<wry::Error> for ChartHostError {
    fn from(error: wry::Error) -> Self {
        Self::WebView(error.to_string())
    }
}

impl From<ChartError> for ChartHostError {
    fn from(error: ChartError) -> Self {
        Self::Bridge(error)
    }
}

impl From<std::io::Error> for ChartHostError {
    fn from(error: std::io::Error) -> Self {
        Self::Asset(error.to_string())
    }
}

/// 一个 WebView 图表宿主。
pub struct ChartHost {
    webview: Entity<WebView>,
    events: Receiver<String>,
    /// 本地页面服务器；保持在 ChartHost 生命周期内。
    server: Option<StaticServer>,
}

impl ChartHost {
    /// 在 GPUI 窗口中创建一个 WebView 图表宿主。
    pub fn new(window: &mut Window, cx: &mut App, url: &str) -> Result<Self, ChartHostError> {
        Self::new_with_messages(window, cx, url, &[])
    }

    /// 创建宿主，并把首批命令放入页面启动队列。
    ///
    /// 这些命令会随初始化脚本一起注入，页面注册好处理器后再按顺序执行，
    /// 因此不需要等待页面加载完成后再发 `Init` / `SetOption`。
    pub fn new_with_messages(
        window: &mut Window,
        cx: &mut App,
        url: &str,
        messages: &[BridgeMessage],
    ) -> Result<Self, ChartHostError> {
        let encoded = messages
            .iter()
            .map(BridgeMessage::to_json)
            .collect::<Result<Vec<_>, _>>()?;
        let script = bootstrap_script(&encoded);
        let (event_tx, events) = mpsc::channel::<String>();
        let builder = WebViewBuilder::new()
            .with_url(url)
            .with_initialization_script(&script)
            .with_ipc_handler(move |request| {
                let _ = event_tx.send(request.body().to_owned());
            });
        let webview = WebView::build(builder, window, cx)?;
        let webview = cx.new(|_| webview);
        Ok(Self {
            webview,
            events,
            server: None,
        })
    }

    /// 从本地构建目录启动静态服务并创建图表宿主。
    pub fn new_local(
        window: &mut Window,
        cx: &mut App,
        root: impl AsRef<std::path::Path>,
        messages: &[BridgeMessage],
    ) -> Result<Self, ChartHostError> {
        let server = StaticServer::start(root.as_ref().to_path_buf())?;
        let url = server.index_url();
        let mut host = Self::new_with_messages(window, cx, &url, messages)?;
        host.server = Some(server);
        Ok(host)
    }

    /// 发送一条桥接消息到 ECharts 页面。
    pub fn dispatch(
        &mut self,
        cx: &mut App,
        message: &BridgeMessage,
    ) -> Result<(), ChartHostError> {
        let json = message.to_json()?;
        let script =
            format!("window.__CHART_HOST_DISPATCH__ && window.__CHART_HOST_DISPATCH__({json});");
        self.webview.update(cx, |view, _cx| {
            let _ = view.raw().evaluate_script(&script);
        });
        Ok(())
    }

    /// 取出页面发回的全部事件。
    pub fn take_events(&self) -> Vec<BridgeMessage> {
        self.events
            .try_iter()
            .filter_map(|body| BridgeMessage::from_json(&body).ok())
            .collect()
    }

    /// 加载新 URL。
    pub fn navigate(&mut self, cx: &mut App, url: &str) -> Result<(), ChartHostError> {
        self.webview.update(cx, |view, _cx| {
            let _ = view.load_url(url);
        });
        Ok(())
    }

    /// 页面就绪事件是否到达。
    pub fn clear_events(&self) {
        while self.events.try_recv().is_ok() {}
    }

    /// 读取页面发来的单个事件。
    pub fn next_event(&self) -> Option<WebEvent> {
        self.events.try_iter().find_map(|body| {
            let message = BridgeMessage::from_json(&body).ok()?;
            match message {
                BridgeMessage::Web(event) => Some(event),
                BridgeMessage::Host(_) => None,
            }
        })
    }
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.webview.clone())
    }
}
