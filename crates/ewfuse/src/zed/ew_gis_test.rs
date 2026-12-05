//! `ew_gis_test` desktop adapter.
//!
//! All test cases live in the `ew_gis_test` package under
//! `crates/fundamental/ew_gis_test`; this file only renders the tabbed GPUI
//! window and forwards the selected category/settings to the package runner.

use std::collections::HashMap;

use ew_gis_test::{Category, Settings, SuiteReport, run_all, run_category};
use gpui::{
    App, AppContext as _, Context, IntoElement, Render, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, div, prelude::*, px, size,
};
use release_channel::ReleaseChannel;

/// `ZED_EW_GIS_TEST_OPEN=1` opens the test window at startup.
pub const ENV_OPEN: &str = "ZED_EW_GIS_TEST_OPEN";

/// Test bench window state.
pub struct EwGisTestView {
    active: Category,
    settings: Settings,
    reports: HashMap<Category, SuiteReport>,
    status: String,
}

impl EwGisTestView {
    /// Create the empty bench.
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            active: Category::Point,
            settings: Settings::default(),
            reports: HashMap::new(),
            status: "选择分类，调整参数，运行当前分类。".to_owned(),
        }
    }

    fn run_active(&mut self, cx: &mut Context<Self>) {
        let report = run_category(self.active, &self.settings);
        self.status = format!(
            "{}: {} cases, {} passed / {} failed",
            self.active.label(),
            report.outcomes.len(),
            report.passed(),
            report.failed()
        );
        self.reports.insert(self.active, report);
        cx.notify();
    }

    fn run_all(&mut self, cx: &mut Context<Self>) {
        for category in Category::ALL {
            self.reports
                .insert(category, run_category(category, &self.settings));
        }
        let report = run_all(&self.settings);
        self.status = format!(
            "ALL: {} cases, {} passed / {} failed",
            report.outcomes.len(),
            report.passed(),
            report.failed()
        );
        cx.notify();
    }

    fn tab_button(&self, category: Category, cx: &mut Context<Self>) -> gpui::AnyElement {
        let active = self.active == category;
        div()
            .id(format!("ew-gis-test-tab-{}", category.label()))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(if active {
                gpui::rgb(0x2f6feb)
            } else {
                gpui::rgb(0x24262b)
            })
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| {
                view.active = category;
                view.status = category.description().to_owned();
                cx.notify();
            }))
            .child(category.label())
            .into_any_element()
    }

    fn control(
        &self,
        label: &'static str,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .id(format!("ew-gis-test-control-{label}"))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(gpui::rgb(0x30343b))
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| {
                action(view, cx);
                cx.notify();
            }))
            .child(label)
            .into_any_element()
    }

    fn render_report(&self) -> impl IntoElement {
        let report = self.reports.get(&self.active);
        let summary = match report {
            Some(report) => format!(
                "{} cases · {} passed / {} failed",
                report.outcomes.len(),
                report.passed(),
                report.failed()
            ),
            None => "尚未运行".to_owned(),
        };
        let rows: Vec<gpui::AnyElement> = report
            .map(|report| {
                report
                    .outcomes
                    .iter()
                    .map(|outcome| {
                        let color = if outcome.ok() {
                            gpui::rgb(0x5bd68a)
                        } else {
                            gpui::rgb(0xff6b6b)
                        };
                        let mut lines = vec![
                            div()
                                .text_color(color)
                                .child(format!(
                                    "{} — {} — {:.1} ms",
                                    outcome.id,
                                    outcome.name,
                                    outcome.duration.as_secs_f64() * 1000.0
                                ))
                                .into_any_element(),
                        ];
                        if let Some(panic) = &outcome.panic {
                            lines.push(
                                div()
                                    .text_color(gpui::rgb(0xff6b6b))
                                    .child(format!("PANIC: {panic}"))
                                    .into_any_element(),
                            );
                        }
                        for check in &outcome.result.checks {
                            if !check.passed {
                                lines.push(
                                    div()
                                        .text_color(gpui::rgb(0xffb0b0))
                                        .child(format!("FAIL: {}", check.name))
                                        .into_any_element(),
                                );
                            }
                        }
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(lines)
                            .into_any_element()
                    })
                    .collect()
            })
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_color(gpui::rgb(0xd7dae1)).child(summary))
            .child(
                div()
                    .id("ew-gis-test-report")
                    .max_h(px(430.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(rows),
            )
    }
}

impl Render for EwGisTestView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active;
        let mut tabs = Vec::new();
        for category in Category::ALL {
            tabs.push(self.tab_button(category, cx));
        }
        div()
            .size_full()
            .bg(gpui::rgb(0x101114))
            .text_color(gpui::white())
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xl().child("EW GIS API Test Package"))
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(active.description()),
            )
            .child(div().flex().flex_wrap().gap_1().children(tabs))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(format!(
                        "数量 {} / 顶点 {}",
                        self.settings.count, self.settings.vertices
                    ))
                    .child(self.control(
                        "数量 -",
                        |view, _cx| {
                            view.settings.count = view.settings.count.saturating_sub(1).max(1);
                        },
                        cx,
                    ))
                    .child(self.control(
                        "数量 +",
                        |view, _cx| {
                            view.settings.count = (view.settings.count + 1).min(100);
                        },
                        cx,
                    ))
                    .child(self.control(
                        "顶点 -",
                        |view, _cx| {
                            view.settings.vertices =
                                view.settings.vertices.saturating_sub(1).max(2);
                        },
                        cx,
                    ))
                    .child(self.control(
                        "顶点 +",
                        |view, _cx| {
                            view.settings.vertices = (view.settings.vertices + 1).min(64);
                        },
                        cx,
                    ))
                    .child(self.control(
                        if self.settings.fill {
                            "填充 [x]"
                        } else {
                            "填充 [ ]"
                        },
                        |view, _cx| view.settings.fill = !view.settings.fill,
                        cx,
                    ))
                    .child(self.control(
                        if self.settings.stroke {
                            "描边 [x]"
                        } else {
                            "描边 [ ]"
                        },
                        |view, _cx| view.settings.stroke = !view.settings.stroke,
                        cx,
                    ))
                    .child(self.control(
                        if self.settings.label {
                            "标签 [x]"
                        } else {
                            "标签 [ ]"
                        },
                        |view, _cx| view.settings.label = !view.settings.label,
                        cx,
                    ))
                    .child(self.control("运行当前分类", |view, cx| view.run_active(cx), cx))
                    .child(self.control("运行全部", |view, cx| view.run_all(cx), cx)),
            )
            .child(
                div()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(self.status.clone()),
            )
            .child(self.render_report())
    }
}

/// Open (or focus) the test window.
pub fn open(cx: &mut App) {
    if let Some(existing) = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<EwGisTestView>())
    {
        if let Err(error) = existing.update(cx, |_, window, _| window.activate_window()) {
            log::warn!("[ew-gis-test] could not focus the window: {error}");
        }
        return;
    }

    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("EW GIS API Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1180.), px(800.)), cx)),
        kind: WindowKind::Normal,
        app_id: Some(ReleaseChannel::global(cx).app_id().to_owned()),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        cx.new(|cx| EwGisTestView::new(window, cx)).into()
    }) {
        Ok(_) => log::info!("[ew-gis-test] window opened"),
        Err(error) => log::error!("[ew-gis-test] could not open the window: {error}"),
    }
}

/// Register the startup override.
pub fn init(cx: &mut App) {
    if std::env::var(ENV_OPEN).is_ok_and(|value| value != "0") {
        cx.defer(open);
    }
}
