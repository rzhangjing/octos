//! `Help > Visual Assets Test`: preview the Rust visual-assets component
//! library in a WebView window.
//!
//! The component library renders self-contained HTML/SVG, so this window only
//! has to write `index.html` to a cache directory and hand that directory to
//! `chart_host`'s local static server. The window has no project dependency and
//! can be opened before any workspace exists.
//!
//! WebView2 must not be created directly inside the menu action callback; the
//! action uses [`open_later`], matching the ECharts test window.

use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use chart_host::ChartHost;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions, div, px, size,
};

/// Cache subdirectory that holds the generated page.
const DEMO_DIR: &str = "visual-assets-demo";

/// `ZED_VISUAL_ASSETS_TEST_OPEN` — open the window at startup for verification.
pub const ENV_OPEN: &str = "ZED_VISUAL_ASSETS_TEST_OPEN";

struct VisualAssetsTestView {
    host: Option<Entity<ChartHost>>,
    error: Option<String>,
}

impl VisualAssetsTestView {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        match Self::build(window, cx) {
            Ok(host) => Self {
                host: Some(host),
                error: None,
            },
            Err(error) => {
                log::error!("[visual-assets-test] failed to create view: {error:#}");
                Self {
                    host: None,
                    error: Some(format!("{error:#}")),
                }
            }
        }
    }

    fn build(window: &mut Window, cx: &mut App) -> Result<Entity<ChartHost>> {
        let directory = paths::temp_dir().join(DEMO_DIR);
        write_demo_page(&directory)?;
        let host = ChartHost::new_local(window, cx, &directory, &[])?;
        Ok(cx.new(|_| host))
    }
}

impl Render for VisualAssetsTestView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let content = if let Some(host) = &self.host {
            div().size_full().child(host.clone())
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .text_color(gpui::rgb(0xff6b7d))
                .child(
                    self.error
                        .clone()
                        .unwrap_or_else(|| "Visual assets test unavailable".into()),
                )
        };
        div().size_full().bg(gpui::rgb(0x04172d)).child(content)
    }
}

fn write_demo_page(directory: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    std::fs::write(directory.join("index.html"), visual_assets::demo_page())
}

/// Delay WebView creation until the menu event handler has returned.
pub fn open_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
        cx.update(open);
    })
    .detach();
}

/// Open or focus the visual-assets test window.
pub fn open(cx: &mut App) {
    if cx.try_global::<theme::GlobalTheme>().is_none() {
        log::info!("[visual-assets-test] waiting for the theme before opening the window");
        cx.spawn(async move |cx| {
            for _ in 0..300 {
                if cx.update(|cx| cx.try_global::<theme::GlobalTheme>().is_some()) {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
            }
            cx.update(open);
        })
        .detach();
        return;
    }

    if let Some(existing) = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<VisualAssetsTestView>())
    {
        if let Err(error) = existing.update(cx, |_, window, _| window.activate_window()) {
            log::warn!("[visual-assets-test] could not focus the window: {error}");
        }
        return;
    }

    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Visual Assets Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1440.), px(960.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        let view = VisualAssetsTestView::new(window, cx);
        cx.new(|_| view)
    }) {
        Ok(_) => log::info!("[visual-assets-test] window opened"),
        Err(error) => log::error!("[visual-assets-test] could not open the window: {error}"),
    }
}

/// Register the startup override, if any. Called once from `zed::init`.
pub fn init(cx: &mut App) {
    if std::env::var(ENV_OPEN).is_ok_and(|value| value != "0") {
        log::info!("[visual-assets-test] opening the window at startup ({ENV_OPEN})");
        cx.defer(open_later);
    }
}
