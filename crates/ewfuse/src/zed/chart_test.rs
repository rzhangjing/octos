//! ECharts 测试窗口。
//!
//! 只用于验证 GPUI -> WebView2 -> ECharts 页面这条链路。
//! 正式图表页面应在业务模块中通过 `chart_host` 集成。

use anyhow::{Result, anyhow};
use chart_core::{ChartId, ChartKind, ChartRoute, ChartThemeMode, EChartsOption};
use chart_host::ChartHost;
use chart_protocol::{BridgeMessage, HostCommand};
use chart_spec::line_chart;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TitlebarOptions,
    Window, WindowBounds, WindowKind, WindowOptions, div, px, size,
};
use serde_json::json;
use std::io::Write as _;
use std::sync::Once;

const CHART_ID: &str = "echarts-test";

struct ChartTestView {
    host: Option<Entity<ChartHost>>,
    error: Option<String>,
    variant: usize,
    theme: ChartThemeMode,
    status: String,
}

impl ChartTestView {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        match Self::build(window, cx) {
            Ok(host) => Self {
                host: Some(host),
                error: None,
                variant: 0,
                theme: ChartThemeMode::Auto,
                status: "数据方案 1 / 主题 自动（灰黑）".into(),
            },
            Err(error) => {
                log::error!("[chart-test] failed to create chart view: {error:#}");
                Self {
                    host: None,
                    error: Some(format!("{error:#}")),
                    variant: 0,
                    theme: ChartThemeMode::Auto,
                    status: "图表宿主不可用".into(),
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
        let option = chart_option(0);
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

    fn dispatch_command(&mut self, cx: &mut Context<Self>, command: HostCommand) {
        let Some(host) = &self.host else {
            return;
        };
        let message = BridgeMessage::Host(command);
        if let Err(error) = host.update(cx, |host, cx| host.dispatch(cx, &message)) {
            log::error!("[chart-test] failed to dispatch command: {error}");
            self.status = format!("发送失败：{error}");
        }
    }

    fn cycle_data(&mut self, cx: &mut Context<Self>) {
        self.variant = (self.variant + 1) % 3;
        self.status = format!(
            "数据方案 {} / 主题 {}",
            self.variant + 1,
            theme_display(self.theme)
        );
        self.dispatch_command(
            cx,
            HostCommand::SetOption {
                chart_id: ChartId::from(CHART_ID),
                option: chart_option(self.variant),
                not_merge: true,
            },
        );
        cx.notify();
    }

    fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        self.theme = if self.theme == ChartThemeMode::Light {
            ChartThemeMode::Dark
        } else {
            ChartThemeMode::Light
        };
        self.status = format!(
            "数据方案 {} / 主题 {}",
            self.variant + 1,
            theme_display(self.theme)
        );
        self.dispatch_command(cx, HostCommand::SetTheme { theme: self.theme });
        self.dispatch_command(
            cx,
            HostCommand::SetOption {
                chart_id: ChartId::from(CHART_ID),
                option: chart_option(self.variant),
                not_merge: true,
            },
        );
        cx.notify();
    }

    fn action_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: ControlAction,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .id(id)
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .bg(gpui::rgb(0x2f6feb))
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| match action {
                ControlAction::NextData => view.cycle_data(cx),
                ControlAction::ToggleTheme => view.cycle_theme(cx),
            }))
            .child(label)
            .into_any_element()
    }
}

impl Render for ChartTestView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme_button_label = if self.theme == ChartThemeMode::Light {
            "切换为深色主题"
        } else {
            "切换为浅色主题"
        };
        let chart_pane = if let Some(host) = self.host.clone() {
            div().flex_1().h_full().min_w_0().child(host)
        } else {
            div().flex_1().h_full().p_4().child(
                self.error
                    .clone()
                    .unwrap_or_else(|| "ECharts test unavailable".into()),
            )
        };

        div()
            .size_full()
            .flex()
            .bg(gpui::rgb(0x1e1e1e))
            .text_color(gpui::rgb(0xd4d4d4))
            .child(
                div()
                    .w(gpui::relative(0.5))
                    .h_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .bg(gpui::rgb(0x252526))
                    .border_r_1()
                    .border_color(gpui::rgb(0x3a3a3a))
                    .child(div().text_xl().child("ECharts Test"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(gpui::rgb(0x9a9a9a))
                            .child("左侧：GPUI 控件  |  右侧：WebView2 ECharts"),
                    )
                    .child(self.action_button(
                        "chart-test-next-data",
                        "切换数据",
                        ControlAction::NextData,
                        cx,
                    ))
                    .child(self.action_button(
                        "chart-test-toggle-theme",
                        theme_button_label,
                        ControlAction::ToggleTheme,
                        cx,
                    ))
                    .child(
                        div()
                            .text_sm()
                            .text_color(gpui::rgb(0xb0b0b0))
                            .child(self.status.clone()),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_sm()
                            .text_color(gpui::rgb(0x8a8a8a))
                            .child("GPUI 按钮通过 chart_protocol 更新右侧 ECharts。"),
                    ),
            )
            .child(chart_pane)
    }
}

#[derive(Clone, Copy)]
enum ControlAction {
    NextData,
    ToggleTheme,
}

fn theme_display(theme: ChartThemeMode) -> &'static str {
    match theme {
        ChartThemeMode::Light => "浅色",
        ChartThemeMode::Dark => "深色",
        ChartThemeMode::Auto => "自动（灰黑）",
    }
}

fn chart_option(variant: usize) -> EChartsOption {
    let categories = ["0", "1", "2", "3", "4"]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let (a, b): ([i32; 5], Option<[i32; 5]>) = match variant % 3 {
        0 => ([12, 20, 15, 28, 22], None),
        1 => ([18, 14, 25, 21, 30], Some([8, 12, 10, 16, 14])),
        _ => ([5, 9, 7, 13, 11], None),
    };
    let mut series = vec![json!({
        "name": "series A",
        "data": a
    })];
    if let Some(b) = b {
        series.push(json!({
            "name": "series B",
            "data": b
        }));
    }
    line_chart("ECharts Test", &categories, series)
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
