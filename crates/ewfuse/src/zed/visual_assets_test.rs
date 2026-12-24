//! `Help > Visual Assets Test`: open the native GPUI visual-assets gallery.
//!
//! The gallery is the client-side adapter of the `visual_assets` Rust library.
//! It renders the generated SVG assets with GPUI's SVG renderer, so this window
//! does not use a WebView, a browser, or Node.js.
//!
//! Set `ZED_VISUAL_ASSETS_TEST_OPEN=1` to open on startup and optionally
//! `ZED_VISUAL_ASSETS_TEST_TAB=scene` to choose the initial gallery tab.

use std::time::Duration;

use gpui::{
    App, AppContext as _, TitlebarOptions, WindowBounds, WindowKind, WindowOptions, px, size,
};
use visual_assets_gpui::{GallerySection, VisualAssetsGallery};

/// `ZED_VISUAL_ASSETS_TEST_OPEN` — open the window at startup for verification.
pub const ENV_OPEN: &str = "ZED_VISUAL_ASSETS_TEST_OPEN";
/// `ZED_VISUAL_ASSETS_TEST_TAB` — start on a specific gallery tab, e.g. `scene`.
pub const ENV_TAB: &str = "ZED_VISUAL_ASSETS_TEST_TAB";

/// Delay creation until the menu event handler has returned.
pub fn open_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
        cx.update(open);
    })
    .detach();
}

/// Open or focus the visual-assets gallery window.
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
        .find_map(|window| window.downcast::<VisualAssetsGallery>())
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
    let initial_section = std::env::var(ENV_TAB)
        .ok()
        .and_then(|key| GallerySection::from_key(&key));
    match cx.open_window(options, move |_window, cx| {
        cx.new(move |_| {
            let mut gallery = VisualAssetsGallery::new();
            if let Some(section) = initial_section {
                gallery.select_section(section);
            }
            gallery
        })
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
