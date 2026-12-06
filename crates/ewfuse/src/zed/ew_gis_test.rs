//! `ew_gis_test` desktop adapter.
//!
//! The forms are generated from `ew_gis_test::ElementPage`. Each element page
//! owns a full parameter/style/batch schema; the GPUI layer only creates
//! widgets, reads them back and forwards the resulting `Settings` to the
//! package runner.

use std::{collections::HashMap, time::Duration};

use super::ew_gis::{broadcast_clear_test_elements, broadcast_test_elements};
use editor::Editor;
use ew_gis_test::{
    Category, ElementPage, FieldKind, FieldSpec, FormState, Settings, SuiteReport, element_page,
    element_pages, preview_elements, run_category,
};
use gpui::{
    App, AppContext as _, Context, IntoElement, Render, ScrollHandle, TitlebarOptions, Window,
    WindowBounds, WindowKind, WindowOptions, div, prelude::*, px, size,
};
use release_channel::ReleaseChannel;
use ui_input::InputField;

/// `ZED_EW_GIS_TEST_OPEN=1` opens the test window at startup.
pub const ENV_OPEN: &str = "ZED_EW_GIS_TEST_OPEN";

/// Add preview scenes to the viewer in small batches. A single 4000-element
/// input forces one huge geometry rebuild; chunking lets the renderer publish
/// frames between batches while the UI stays responsive.
const PREVIEW_CHUNK: usize = 500;
const PREVIEW_CHUNK_DELAY_MS: u64 = 8;

struct PageState {
    form: FormState,
    inputs: HashMap<String, gpui::Entity<InputField>>,
    report: Option<SuiteReport>,
    status: String,
}

impl PageState {
    fn new(page: &ElementPage) -> Self {
        Self {
            form: page.defaults(),
            inputs: HashMap::new(),
            report: None,
            status: format!("{}：修改参数后点击运行。", page.title),
        }
    }
}

async fn send_preview_in_chunks(
    preview: Vec<ew_gis::scene::plot::PlotElement>,
    cx: &mut gpui::AsyncApp,
) -> usize {
    let mut panels = 0;
    for chunk in preview.chunks(PREVIEW_CHUNK) {
        panels = broadcast_test_elements(chunk.to_vec());
        cx.background_executor()
            .timer(std::time::Duration::from_millis(PREVIEW_CHUNK_DELAY_MS))
            .await;
    }
    panels
}

/// Test bench window state.
pub struct EwGisTestView {
    active: Category,
    pages: HashMap<Category, PageState>,
    core_settings: Settings,
    core_report: Option<SuiteReport>,
    scroll: ScrollHandle,
}

fn needs_input(kind: &FieldKind) -> bool {
    !matches!(kind, FieldKind::Bool | FieldKind::Choice { .. })
}

impl EwGisTestView {
    /// Create the bench.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut pages = HashMap::new();
        for page in element_pages() {
            pages.insert(page.category, PageState::new(page));
        }
        let mut view = Self {
            active: Category::Point,
            pages,
            core_settings: Settings::default(),
            core_report: None,
            scroll: ScrollHandle::new(),
        };
        view.ensure_inputs(window, cx);
        view
    }

    fn ensure_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = element_page(self.active) else {
            return;
        };
        let Some(state) = self.pages.get_mut(&self.active) else {
            return;
        };
        for field in page.fields().filter(|field| needs_input(&field.kind)) {
            if state.inputs.contains_key(&field.key) {
                continue;
            }
            let value = state
                .form
                .get(&field.key)
                .unwrap_or(field.default.as_str())
                .to_owned();
            let placeholder = field.help.clone();
            let input = cx.new(|cx| InputField::new(&mut *window, cx, &placeholder));
            input.update(cx, |input, cx| input.set_text(&value, window, cx));
            state.inputs.insert(field.key.clone(), input);
        }
    }

    fn sync_inputs(&mut self, cx: &mut Context<Self>) {
        for state in self.pages.values_mut() {
            for (key, input) in &state.inputs {
                let text = input.read(cx).text(cx);
                state.form.set(key, text);
            }
        }
    }

    fn select(&mut self, category: Category, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_inputs(cx);
        self.active = category;
        self.ensure_inputs(window, cx);
        cx.notify();
    }

    fn run_active(&mut self, cx: &mut Context<Self>) {
        self.sync_inputs(cx);
        let category = self.active;
        let settings = self
            .pages
            .get(&category)
            .map(|state| state.form.to_settings())
            .unwrap_or_default();
        if element_page(category).is_none() {
            let report = run_category(category, &self.core_settings);
            self.core_report = Some(report);
            cx.notify();
            return;
        }

        if let Some(state) = self.pages.get_mut(&category) {
            state.status = "运行中…".to_owned();
        }
        cx.notify();

        cx.spawn(async move |weak, cx| {
            let run_settings = settings.clone();
            let report = cx
                .background_spawn(async move { run_category(category, &run_settings) })
                .await;
            let preview_settings = settings;
            let preview = cx
                .background_spawn(async move { preview_elements(category, &preview_settings) })
                .await;
            let added = send_preview_in_chunks(preview, cx).await;
            cx.update(|cx| {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                view.update(cx, |view, cx| {
                    if let Some(state) = view.pages.get_mut(&category) {
                        state.status = format!(
                            "{} cases · {} passed / {} failed · 已追加到 {} 个面板",
                            report.outcomes.len(),
                            report.passed(),
                            report.failed(),
                            added
                        );
                        state.report = Some(report);
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn run_all_elements(&mut self, cx: &mut Context<Self>) {
        self.sync_inputs(cx);
        let mut tasks = Vec::new();
        for page in element_pages() {
            let settings = self
                .pages
                .get(&page.category)
                .map(|state| state.form.to_settings())
                .unwrap_or_default();
            if let Some(state) = self.pages.get_mut(&page.category) {
                state.status = "运行中…".to_owned();
            }
            tasks.push((page.category, settings));
        }
        cx.notify();

        cx.spawn(async move |weak, cx| {
            for (category, settings) in tasks {
                let run_settings = settings.clone();
                let report = cx
                    .background_spawn(async move { run_category(category, &run_settings) })
                    .await;
                let preview_settings = settings;
                let preview = cx
                    .background_spawn(async move { preview_elements(category, &preview_settings) })
                    .await;
                let added = send_preview_in_chunks(preview, cx).await;
                cx.update(|cx| {
                    let Some(view) = weak.upgrade() else {
                        return;
                    };
                    view.update(cx, |view, cx| {
                        if let Some(state) = view.pages.get_mut(&category) {
                            state.status = format!(
                                "{} cases · {} passed / {} failed · 已追加到 {} 个面板",
                                report.outcomes.len(),
                                report.passed(),
                                report.failed(),
                                added
                            );
                            state.report = Some(report);
                        }
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    fn reset_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = element_page(self.active) else {
            return;
        };
        let Some(state) = self.pages.get_mut(&self.active) else {
            return;
        };
        state.form = page.defaults();
        for field in page.fields() {
            if let Some(input) = state.inputs.get(&field.key) {
                input.update(cx, |input, cx| {
                    input.set_text(&field.default, window, cx);
                });
            }
        }
        state.report = None;
        state.status = "已恢复默认值。".to_owned();
        cx.notify();
    }

    fn clear_all_test_content(&mut self, cx: &mut Context<Self>) {
        broadcast_clear_test_elements();
        for state in self.pages.values_mut() {
            state.report = None;
            state.status = "已清除 EW GIS 测试内容。".to_owned();
        }
        self.core_report = None;
        cx.notify();
    }

    fn element_tab(&self, page: &'static ElementPage, cx: &mut Context<Self>) -> gpui::AnyElement {
        let active = self.active == page.category;
        div()
            .id(format!("ew-gis-test-page-{}", page.category.label()))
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
            .on_click(cx.listener(move |view, _, window, cx| {
                view.select(page.category, window, cx);
            }))
            .child(page.category.label())
            .into_any_element()
    }

    fn core_tab(&self, category: Category, cx: &mut Context<Self>) -> gpui::AnyElement {
        let active = self.active == category;
        div()
            .id(format!("ew-gis-test-core-{}", category.label()))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(if active {
                gpui::rgb(0x6b4fbb)
            } else {
                gpui::rgb(0x24262b)
            })
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, window, cx| {
                view.select(category, window, cx);
            }))
            .child(category.label())
            .into_any_element()
    }

    fn bool_button(
        &self,
        category: Category,
        field: &FieldSpec,
        value: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let key = field.key.clone();
        div()
            .id(format!("ew-gis-test-bool-{}-{}", category.label(), key))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(if value {
                gpui::rgb(0x2f6feb)
            } else {
                gpui::rgb(0x30343b)
            })
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| {
                if let Some(state) = view.pages.get_mut(&category) {
                    let next = !value;
                    state.form.set(&key, if next { "1" } else { "0" });
                }
                cx.notify();
            }))
            .child(if value { "✓" } else { " " })
            .into_any_element()
    }

    fn choice_buttons(
        &self,
        category: Category,
        field: &FieldSpec,
        value: &str,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let FieldKind::Choice { options } = &field.kind else {
            return div().into_any_element();
        };
        let mut buttons = Vec::new();
        for option in options {
            let selected = option.value == value;
            let option_value = option.value.clone();
            let key = field.key.clone();
            buttons.push(
                div()
                    .id(format!("{}-{}-{}", category.label(), key, option_value))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if selected {
                        gpui::rgb(0x2f6feb)
                    } else {
                        gpui::rgb(0x30343b)
                    })
                    .text_color(gpui::white())
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(state) = view.pages.get_mut(&category) {
                            state.form.set(&key, &option_value);
                        }
                        cx.notify();
                    }))
                    .child(option.label.clone())
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(buttons)
            .into_any_element()
    }

    fn field_row(
        &self,
        page: &'static ElementPage,
        field: &FieldSpec,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let state = self.pages.get(&page.category);
        let value = state
            .and_then(|state| state.form.get(&field.key))
            .unwrap_or(field.default.as_str())
            .to_owned();
        let control = match &field.kind {
            FieldKind::Bool => self.bool_button(
                page.category,
                field,
                value == "1" || value == "true" || value == "yes",
                cx,
            ),
            FieldKind::Choice { .. } => self.choice_buttons(page.category, field, &value, cx),
            _ => state
                .and_then(|state| state.inputs.get(&field.key))
                .cloned()
                .map(IntoElement::into_any_element)
                .unwrap_or_else(|| {
                    div()
                        .text_color(gpui::rgb(0x8a8f99))
                        .child("（输入框未初始化）")
                        .into_any_element()
                }),
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded_md()
            .bg(gpui::rgb(0x181a1f))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .w(px(210.))
                            .text_color(gpui::rgb(0xd7dae1))
                            .child(field.label.clone()),
                    )
                    .child(control),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(gpui::rgb(0x8a8f99))
                    .child(format!("{}  ·  key={}", field.help, field.key)),
            )
            .into_any_element()
    }

    fn render_form(&self, page: &'static ElementPage, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut sections = Vec::new();
        for section in &page.sections {
            let mut rows = Vec::new();
            for field in &section.fields {
                rows.push(self.field_row(page, field, cx));
            }
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_2()
                    .rounded_lg()
                    .bg(gpui::rgb(0x1f2228))
                    .child(div().text_lg().child(section.title.clone()))
                    .children(rows)
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(sections)
            .into_any_element()
    }

    fn render_report(report: Option<&SuiteReport>) -> gpui::AnyElement {
        let Some(report) = report else {
            return div()
                .text_color(gpui::rgb(0x8a8f99))
                .child("尚未运行")
                .into_any_element();
        };
        let mut rows = Vec::new();
        for outcome in &report.outcomes {
            let color = if outcome.ok() {
                gpui::rgb(0x5bd68a)
            } else {
                gpui::rgb(0xff6b6b)
            };
            let mut lines = vec![
                div()
                    .text_color(color)
                    .child(format!(
                        "{} — {} — {:.1} ms — {} passed / {} failed",
                        outcome.id,
                        outcome.name,
                        outcome.duration.as_secs_f64() * 1000.0,
                        outcome.passed(),
                        outcome.failed()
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
                            .child(format!("FAIL: {} {:?}", check.name, check.detail))
                            .into_any_element(),
                    );
                }
            }
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(lines)
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(format!(
                "{} cases · {} passed / {} failed",
                report.outcomes.len(),
                report.passed(),
                report.failed()
            ))
            .children(rows)
            .into_any_element()
    }

    fn render_page(&self, page: &'static ElementPage, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.pages.get(&page.category);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xl().child(page.title.clone()))
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(page.description.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(gpui::rgb(0x30343b))
                            .child(format!(
                                "数量 {} / 顶点 {}",
                                state.map(|state| state.form.usize("count", 4)).unwrap_or(4),
                                state
                                    .map(|state| state.form.usize("vertices", 6))
                                    .unwrap_or(6)
                            )),
                    )
                    .child(self.action_button("运行本页", Action::Run, cx))
                    .child(self.action_button("重置表单", Action::Reset, cx))
                    .child(self.action_button("运行全部元素页", Action::RunAll, cx))
                    .child(self.action_button("清除全部测试内容", Action::Clear, cx)),
            )
            .child(
                div()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(state.map(|state| state.status.clone()).unwrap_or_default()),
            )
            .child(self.render_form(page, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_2()
                    .rounded_lg()
                    .bg(gpui::rgb(0x1f2228))
                    .child(div().text_lg().child("测试结果"))
                    .child(Self::render_report(
                        state.and_then(|state| state.report.as_ref()),
                    )),
            )
    }
}

#[derive(Clone, Copy)]
enum Action {
    Run,
    RunAll,
    Reset,
    Clear,
}

impl EwGisTestView {
    fn action_button(
        &self,
        label: &'static str,
        action: Action,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .id(format!("ew-gis-test-action-{label}"))
            .px_3()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(gpui::rgb(0x2f6feb))
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, window, cx| match action {
                Action::Run => view.run_active(cx),
                Action::RunAll => view.run_all_elements(cx),
                Action::Reset => view.reset_active(window, cx),
                Action::Clear => view.clear_all_test_content(cx),
            }))
            .child(label)
            .into_any_element()
    }

    fn render_core(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .child(format!("核心 API · {}", self.active.label())),
            )
            .child(
                div()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(self.active.description()),
            )
            .child(self.action_button("运行此分类", Action::Run, cx))
            .child(Self::render_report(self.core_report.as_ref()))
    }
}

impl Render for EwGisTestView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut element_tabs = Vec::new();
        for page in element_pages() {
            element_tabs.push(self.element_tab(page, cx));
        }
        let core_categories: Vec<Category> = Category::ALL
            .into_iter()
            .filter(|category| element_page(*category).is_none())
            .collect();
        let mut core_tabs = Vec::new();
        for category in core_categories {
            core_tabs.push(self.core_tab(category, cx));
        }

        let body = if let Some(page) = element_page(self.active) {
            self.render_page(page, cx).into_any_element()
        } else {
            self.render_core(cx).into_any_element()
        };

        div()
            .size_full()
            .bg(gpui::rgb(0x101114))
            .text_color(gpui::white())
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_2xl().child("EW GIS Element Test Lab"))
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child("每个标绘元素一个页面：几何参数、完整样式、批量设置和测试结果。"),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(self.action_button("清除全部测试内容", Action::Clear, cx)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0x8a8f99))
                    .child("标绘元素"),
            )
            .child(div().flex().flex_wrap().gap_1().children(element_tabs))
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0x8a8f99))
                    .child("核心 API"),
            )
            .child(div().flex().flex_wrap().gap_1().children(core_tabs))
            .child(
                div()
                    .id("ew-gis-test-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(body),
            )
    }
}

/// Open (or focus) the test window.
pub fn open(cx: &mut App) {
    init_editor_factory(cx);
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
            title: Some("EW GIS Element Test Lab".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(900.)), cx)),
        // The test bench is auxiliary: opening it must not take keyboard/wheel
        // focus away from the EW GIS map. Clicking a field focuses it normally.
        focus: false,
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

/// Ensure `ui_input::InputField` can construct an underlying editor.
///
/// `editor::init` normally installs this factory for the workspace. The test
/// window can be opened by `ZED_EW_GIS_TEST_OPEN` before that path, so install
/// the same factory defensively; the `OnceLock` makes this idempotent.
fn init_editor_factory(_cx: &mut App) {
    if ui_input::ERASED_EDITOR_FACTORY.get().is_none() {
        let _ = ui_input::ERASED_EDITOR_FACTORY.set(|window, cx| {
            cx.new(|cx| Editor::single_line(window, cx))
                .update(cx, |editor, cx| editor.erased(cx))
        });
    }
}

/// Register the startup override.
pub fn init(cx: &mut App) {
    init_editor_factory(cx);
    if std::env::var(ENV_OPEN).is_ok_and(|value| value != "0") {
        // `theme_settings` and the editor factory are installed during main
        // app startup. A direct `defer` can run before `GlobalTheme` exists,
        // so give startup one short turn before opening the test window.
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;
            cx.update(open);
        })
        .detach();
    }
}
