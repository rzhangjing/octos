//! ECharts 测试窗口。
//!
//! 只用于验证 GPUI -> WebView2 -> ECharts 页面这条链路。
//! 正式图表页面应在业务模块中通过 `chart_host` 集成。

use anyhow::{Result, anyhow};
use chart_core::{ChartId, ChartKind, ChartRoute, ChartThemeMode};
use chart_host::ChartHost;
use chart_protocol::{BridgeMessage, HostCommand};
use chart_spec::line_chart;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions, div, px, size,
};
use serde_json::json;
use std::io::Write as _;
use std::sync::Once;

const CHART_ID: &str = "echarts-test";

struct ChartTestView {
    host: Option<Entity<ChartHost>>,
    error: Option<String>,
}

impl ChartTestView {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        match Self::build(window, cx) {
            Ok(host) => Self {
                host: Some(host),
                error: None,
            },
            Err(error) => {
                log::error!("[chart-test] failed to create chart view: {error:#}");
                Self {
                    host: None,
                    error: Some(format!("{error:#}")),
                }
            }
        }
    }

    fn build(window: &mut Window, cx: &mut App) -> Result<Entity<ChartHost>> {
        let dist_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../chart/web/chart_page/dist");
        if !dist_dir.is_dir() {
            return Err(anyhow!(
                "chart page dist not found: {} (run pnpm build in crates/chart/web/chart_page)",
                dist_dir.display()
            ));
        }

        let chart_id = ChartId::from(CHART_ID);
        let route = ChartRoute {
            id: chart_id.clone(),
            title: "ECharts Test".into(),
            kind: ChartKind::Line,
            dataset: None,
        };
        let option = line_chart(
            "ECharts Test",
            &["0".into(), "1".into(), "2".into(), "3".into(), "4".into()],
            vec![json!({
                "name": "series A",
                "data": [12, 20, 15, 28, 22]
            })],
        );
        let messages = [
            BridgeMessage::Host(HostCommand::Init {
                route: Some(route),
                theme: ChartThemeMode::Auto,
            }),
            BridgeMessage::Host(HostCommand::SetOption {
                chart_id,
                option,
                not_merge: true,
            }),
        ];
        let host = ChartHost::new_local(window, cx, &dist_dir, &messages)?;
        Ok(cx.new(|_| host))
    }
}

impl Render for ChartTestView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(host) = &self.host {
            return div().size_full().child(host.clone());
        }
        div().size_full().p_4().child(
            self.error
                .clone()
                .unwrap_or_else(|| "ECharts test unavailable".into()),
        )
    }
}

fn install_panic_logger() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let message = format!(
                "chart panic: {info}\nbacktrace:\n{}\n",
                std::backtrace::Backtrace::force_capture()
            );
            let dir = std::env::var_os("LOCALAPPDATA")
                .map(std::path::PathBuf::from)
                .map(|path| path.join("ewfuse").join("logs"))
                .unwrap_or_else(std::env::temp_dir);
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("chart_panic.log"))
            {
                let _ = file.write_all(message.as_bytes());
                let _ = file.flush();
            }
            eprintln!("{message}");
            previous(info);
        }));
    });
}

/// 延后到当前菜单事件处理结束再创建 WebView2 窗口。
pub fn open_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(16))
            .await;
        cx.update(open);
    })
    .detach();
}

/// 打开或聚焦 ECharts 测试窗口。
pub fn open(cx: &mut App) {
    install_panic_logger();
    if let Some(existing) = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<ChartTestView>())
    {
        if let Err(error) = existing.update(cx, |_, window, _| window.activate_window()) {
            log::warn!("[chart-test] could not focus the window: {error}");
        }
        return;
    }

    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("ECharts Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(900.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        let view = ChartTestView::new(window, cx);
        cx.new(|_| view).into()
    }) {
        Ok(_) => log::info!("[chart-test] window opened"),
        Err(error) => log::error!("[chart-test] could not open the window: {error}"),
    }
}

/// 调试入口：`ZED_ECHARTS_TEST_OPEN=1` 启动后自动打开测试窗口。
pub fn init(cx: &mut App) {
    if std::env::var("ZED_ECHARTS_TEST_ACTION").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1600))
                .await;
            cx.update(|cx| {
                cx.dispatch_action(&zed_actions::OpenEChartsTest);
            });
        })
        .detach();
    }

    if std::env::var("ZED_ECHARTS_TEST_OPEN").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open);
        })
        .detach();
    }
}
