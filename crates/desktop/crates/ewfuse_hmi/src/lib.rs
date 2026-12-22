//! ewfuse 显控（HMI）面板 —— 第一版骨架 + 窗口菜单栏。
//!
//! 目标：把"显控业务面板"从 0 到 1 落到结构上，先把三条主线立起来：
//!
//! 1. **Tag 数据模型**（`Tag` / `TagQuality` / `TagStore`）：所有显控界面都围绕"点位"组织，
//!    先有统一的点位值与质量戳，后面接 Modbus/OPC UA/PLC 只是换采集源。
//! 2. **采集源**（`SystemSource`）：当前先用 `sysinfo` 采本机 CPU/内存，外加两条演示点位，
//!    用来验证刷新、趋势、报警三条链路；换工业协议时实现同一个 `Source` 接口即可。
//! 3. **三块面板视图**：KPI 卡片 / 趋势曲线 / 报警列表 —— 版式按显控习惯（左上数值、右上状态、
//!    趋势横跨、报警在底部滚动）。
//!
//! 窗口自带菜单栏：文件 / 视图 / 采样 / 报警。
//!
//! 说明：本文件是**独立窗口**形态（`open_window`），先保证能看、能量、能验证；
//! 后续要做成 zed 的 dock panel（`workspace::Panel`）只需要把 `HmiWindow::render` 的主体
//! 搬进 `impl Panel`，数据层不用动。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, Focusable, IntoElement, Render, Size,
    Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
};
use sysinfo::{Pid, ProcessesToUpdate, System};
use ui::{
    Button, ButtonStyle, ContextMenu, ContextMenuEntry, Label, LabelSize, PopoverMenu, prelude::*,
};

actions!(ewfuse_hmi, [OpenHmi]);

/// 点位质量（对应工业现场的 Good/Bad/Uncertain）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TagQuality {
    Good,
    Uncertain,
    Bad,
}

impl TagQuality {
    fn label(self) -> &'static str {
        match self {
            TagQuality::Good => "GOOD",
            TagQuality::Uncertain => "UNCERTAIN",
            TagQuality::Bad => "BAD",
        }
    }
}

/// 一个点位：显控里最小的数据单元。
pub struct Tag {
    pub id: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub value: f64,
    pub quality: TagQuality,
    pub updated_at: Instant,
    /// 趋势用的环形历史（保留最近 N 个采样）。
    pub history: VecDeque<f64>,
}

impl Tag {
    const HISTORY_LEN: usize = 60;

    fn new(id: &'static str, name: &'static str, unit: &'static str, value: f64) -> Self {
        let mut history = VecDeque::with_capacity(Self::HISTORY_LEN);
        history.push_back(value);
        Self {
            id,
            name,
            unit,
            value,
            quality: TagQuality::Good,
            updated_at: Instant::now(),
            history,
        }
    }

    fn push(&mut self, value: f64, quality: TagQuality) {
        self.value = value;
        self.quality = quality;
        self.updated_at = Instant::now();
        if self.history.len() == Self::HISTORY_LEN {
            self.history.pop_front();
        }
        self.history.push_back(value);
    }

    /// 归一化后的历史，供趋势条绘制（0.0..=1.0）。
    fn normalized_history(&self) -> Vec<f32> {
        let min = self.history.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = self
            .history
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);
        let span = (max - min).max(1e-6);
        self.history
            .iter()
            .map(|v| (((v - min) / span) as f32).clamp(0.0, 1.0))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlarmLevel {
    Info,
    Warning,
    Critical,
}

impl AlarmLevel {
    fn label(self) -> &'static str {
        match self {
            AlarmLevel::Info => "INFO",
            AlarmLevel::Warning => "WARN",
            AlarmLevel::Critical => "CRIT",
        }
    }
}

pub struct Alarm {
    pub level: AlarmLevel,
    pub message: String,
    pub raised_at: Instant,
}

/// 采集源抽象：换 Modbus / OPC UA / PLC 时实现这个 trait 即可，面板层不用改。
pub trait Source {
    fn sample(&mut self, tags: &mut [Tag]);
}

/// 本机采集源：CPU / 内存 + 两条演示点位（随机游走，用来验证趋势与报警）。
pub struct SystemSource {
    sys: System,
    pid: Pid,
    demo_pressure: f64,
    demo_flow: f64,
}

impl SystemSource {
    fn new() -> Self {
        Self {
            sys: System::new(),
            pid: sysinfo::get_current_pid().unwrap_or(Pid::from_u32(0)),
            demo_pressure: 0.42,
            demo_flow: 0.55,
        }
    }
}

impl Source for SystemSource {
    fn sample(&mut self, tags: &mut [Tag]) {
        self.sys
            .refresh_processes(ProcessesToUpdate::Some(&[self.pid]), true);
        let cpu = self
            .sys
            .process(self.pid)
            .map(|p| p.cpu_usage() as f64)
            .unwrap_or(0.0);
        let mem_mb = self
            .sys
            .process(self.pid)
            .map(|p| p.memory() as f64 / 1024.0 / 1024.0)
            .unwrap_or(0.0);

        // 演示点位：缓慢随机游走，落在 0..100
        self.demo_pressure = (self.demo_pressure + 0.02).clamp(0.12, 0.96);
        self.demo_flow = (self.demo_flow + 0.013).clamp(0.05, 0.98);

        let values = [
            cpu,
            mem_mb,
            self.demo_pressure * 100.0,
            self.demo_flow * 100.0,
        ];
        for (tag, value) in tags.iter_mut().zip(values) {
            let quality = if value.is_finite() {
                TagQuality::Good
            } else {
                TagQuality::Bad
            };
            tag.push(value, quality);
        }
    }
}

/// 面板状态：点位 + 报警。
pub struct HmiState {
    pub tags: Vec<Tag>,
    pub alarms: VecDeque<Alarm>,
    source: Box<dyn Source>,
    last_sample: Instant,
}

impl HmiState {
    fn new() -> Self {
        let tags = vec![
            Tag::new("cpu", "CPU 占用", "%", 0.0),
            Tag::new("mem", "进程内存", "MB", 0.0),
            Tag::new("pressure", "系统压力", "%", 42.0),
            Tag::new("flow", "处理流量", "%", 55.0),
        ];
        Self {
            tags,
            alarms: VecDeque::new(),
            source: Box::new(SystemSource::new()),
            last_sample: Instant::now(),
        }
    }

    fn sample(&mut self) {
        let tags = &mut self.tags;
        self.source.sample(tags);
        self.last_sample = Instant::now();

        // 简单的阈值报警：演示"报警从数据里长出来"，而不是硬编码列表。
        let triggered = tags.iter().find_map(|tag| {
            let limit = match tag.id {
                "cpu" => Some((85.0, AlarmLevel::Critical, "CPU 占用超过 85%")),
                "pressure" => Some((80.0, AlarmLevel::Warning, "系统压力超过 80%")),
                _ => None,
            }?;
            if tag.value >= limit.0 {
                Some((
                    limit.1,
                    format!("{}：{:.1}{}", limit.2, tag.value, tag.unit),
                ))
            } else {
                None
            }
        });

        if let Some((level, message)) = triggered {
            if self.alarms.front().map(|a| a.message.as_str()) != Some(message.as_str()) {
                self.alarms.push_front(Alarm {
                    level,
                    message,
                    raised_at: Instant::now(),
                });
                while self.alarms.len() > 50 {
                    self.alarms.pop_back();
                }
            }
        }
    }
}

pub struct HmiWindow {
    state: HmiState,
    focus_handle: FocusHandle,
    show_kpi: bool,
    show_trend: bool,
    show_alarms: bool,
    paused: bool,
    interval_ms: u64,
}

impl HmiWindow {
    fn new(cx: &mut Context<Self>) -> Self {
        // 采样循环：周期可调（菜单「采样」），暂停时跳过采样但仍重排定时器。
        cx.spawn(async move |this, cx| {
            loop {
                let interval = this.update(cx, |this, _| this.interval_ms).unwrap_or(500);
                cx.background_executor()
                    .timer(Duration::from_millis(interval))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        if !this.paused {
                            this.state.sample();
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        Self {
            state: HmiState::new(),
            focus_handle: cx.focus_handle(),
            show_kpi: true,
            show_trend: true,
            show_alarms: true,
            paused: false,
            interval_ms: 500,
        }
    }

    fn status_color(&self, quality: TagQuality, cx: &App) -> gpui::Hsla {
        match quality {
            TagQuality::Good => cx.theme().status().success,
            TagQuality::Uncertain => cx.theme().status().warning,
            TagQuality::Bad => cx.theme().status().error,
        }
    }

    fn render_kpi(&self, tag: &Tag, cx: &Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let status_color = self.status_color(tag.quality, cx);

        v_flex()
            .flex_1()
            .gap_1()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .bg(colors.element_background)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        Label::new(tag.name)
                            .size(LabelSize::Small)
                            .color(ui::Color::Muted),
                    )
                    .child(
                        Label::new(tag.quality.label())
                            .size(LabelSize::XSmall)
                            .color(ui::Color::Custom(status_color)),
                    ),
            )
            .child(
                h_flex()
                    .items_baseline()
                    .gap_1()
                    .child(
                        Label::new(format!("{:.1}", tag.value))
                            .size(LabelSize::Large)
                            .color(ui::Color::Default),
                    )
                    .child(
                        Label::new(tag.unit)
                            .size(LabelSize::Small)
                            .color(ui::Color::Muted),
                    ),
            )
    }

    fn render_trend(&self, tag: &Tag, cx: &Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let bars = tag
            .normalized_history()
            .into_iter()
            .map(|v| {
                div()
                    .w(px(6.))
                    .h(px(8.0 + v * 72.0))
                    .rounded_sm()
                    .bg(colors.text_accent.opacity(0.35 + v * 0.65))
            })
            .collect::<Vec<_>>();

        v_flex()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .bg(colors.element_background)
            .child(
                h_flex()
                    .justify_between()
                    .child(Label::new(format!("趋势 · {}", tag.name)).size(LabelSize::Small))
                    .child(
                        Label::new(format!("最近 {} 点", tag.history.len()))
                            .size(LabelSize::XSmall)
                            .color(ui::Color::Muted),
                    ),
            )
            .child(h_flex().items_end().gap_1().h(px(84.)).children(bars))
    }

    fn render_alarms(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let rows = self
            .state
            .alarms
            .iter()
            .take(8)
            .map(|alarm| {
                let level_color = match alarm.level {
                    AlarmLevel::Info => colors.text_muted,
                    AlarmLevel::Warning => cx.theme().status().warning,
                    AlarmLevel::Critical => cx.theme().status().error,
                };
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Label::new(alarm.level.label())
                            .size(LabelSize::XSmall)
                            .color(ui::Color::Custom(level_color)),
                    )
                    .child(Label::new(alarm.message.clone()).size(LabelSize::Small))
            })
            .collect::<Vec<_>>();

        v_flex()
            .gap_1()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .bg(colors.element_background)
            .child(
                h_flex()
                    .justify_between()
                    .child(Label::new("报警").size(LabelSize::Small))
                    .child(
                        Label::new(format!("{} 条", self.state.alarms.len()))
                            .size(LabelSize::XSmall)
                            .color(ui::Color::Muted),
                    ),
            )
            .children(rows)
            .when(self.state.alarms.is_empty(), |this| {
                this.child(
                    Label::new("暂无报警")
                        .size(LabelSize::Small)
                        .color(ui::Color::Muted),
                )
            })
    }

    /// 菜单栏：文件 / 视图 / 采样 / 报警。
    ///
    /// 每个菜单在渲染时构建成 `ContextMenu` 实体，触发器是 `PopoverMenu` 按钮，
    /// 这样不依赖 Workspace 的菜单体系（面板是独立窗口）。
    fn render_menu_bar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();

        let file_menu = {
            let weak = weak.clone();
            ContextMenu::build(window, cx, move |menu, _window, _cx| {
                menu.item(
                    ContextMenuEntry::new("关闭窗口")
                        .handler(move |window, _cx| window.remove_window()),
                )
                .item(
                    ContextMenuEntry::new("清空报警").handler(move |_window, cx| {
                        weak.update(cx, |this, cx| {
                            this.state.alarms.clear();
                            cx.notify();
                        })
                        .ok();
                    }),
                )
            })
        };

        let view_menu = {
            let weak = weak.clone();
            ContextMenu::build(window, cx, move |menu, _window, _cx| {
                let mut menu = menu;
                for (label, field) in [("显示 KPI 卡片", 0usize), ("显示趋势", 1), ("显示报警", 2)]
                {
                    let weak = weak.clone();
                    menu = menu.item(ContextMenuEntry::new(label).handler(move |_window, cx| {
                        weak.update(cx, |this, cx| {
                            match field {
                                0 => this.show_kpi = !this.show_kpi,
                                1 => this.show_trend = !this.show_trend,
                                _ => this.show_alarms = !this.show_alarms,
                            }
                            cx.notify();
                        })
                        .ok();
                    }));
                }
                menu
            })
        };

        let sample_menu = {
            let weak = weak.clone();
            ContextMenu::build(window, cx, move |menu, _window, _cx| {
                let weak_pause = weak.clone();
                let mut menu = menu.item(ContextMenuEntry::new("暂停 / 继续").handler(
                    move |_window, cx| {
                        weak_pause
                            .update(cx, |this, cx| {
                                this.paused = !this.paused;
                                cx.notify();
                            })
                            .ok();
                    },
                ));
                for ms in [500u64, 1000, 2000] {
                    let weak = weak.clone();
                    menu = menu.item(
                        ContextMenuEntry::new(format!("采样周期 {} ms", ms)).handler(
                            move |_window, cx| {
                                weak.update(cx, |this, cx| {
                                    this.interval_ms = ms;
                                    cx.notify();
                                })
                                .ok();
                            },
                        ),
                    );
                }
                menu
            })
        };

        let alarm_menu = {
            ContextMenu::build(window, cx, move |menu, _window, _cx| {
                menu.item(
                    ContextMenuEntry::new("清空报警").handler(move |_window, cx| {
                        weak.update(cx, |this, cx| {
                            this.state.alarms.clear();
                            cx.notify();
                        })
                        .ok();
                    }),
                )
            })
        };

        let colors = cx.theme().colors().clone();
        h_flex()
            .gap_1()
            .items_center()
            .w_full()
            .px_2()
            .py_1()
            .bg(colors.title_bar_background)
            .border_b_1()
            .border_color(colors.border)
            .child(menu_button("hmi-menu-file", "文件", file_menu))
            .child(menu_button("hmi-menu-view", "视图", view_menu))
            .child(menu_button("hmi-menu-sample", "采样", sample_menu))
            .child(menu_button("hmi-menu-alarm", "报警", alarm_menu))
            .child(
                Label::new(format!(
                    "{} · {}ms",
                    if self.paused {
                        "已暂停"
                    } else {
                        "采样中"
                    },
                    self.interval_ms
                ))
                .size(LabelSize::XSmall)
                .color(ui::Color::Muted),
            )
            // 空白处可拖动窗口（只有这里吃拖拽，避免吞掉按钮的点击）
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(gpui::WindowControlArea::Drag),
            )
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        Label::new(format!("报警 {} 条", self.state.alarms.len()))
                            .size(LabelSize::XSmall)
                            .color(ui::Color::Muted),
                    )
                    .child(window_control(
                        "hmi-minimize",
                        "—",
                        gpui::WindowControlArea::Min,
                    ))
                    .child(window_control(
                        "hmi-maximize",
                        "□",
                        gpui::WindowControlArea::Max,
                    ))
                    .child(window_control(
                        "hmi-close",
                        "✕",
                        gpui::WindowControlArea::Close,
                    )),
            )
    }
}

/// 窗口控制按钮：**不自己处理点击**，而是标记成系统的窗口控制区
/// （`WindowControlArea::{Min,Max,Close}`），由 Windows 走 WM_NCHITTEST 原生完成
/// 最小化/最大化/关闭。这也是 zed 自己标题栏按钮的做法。
fn window_control(
    id: &'static str,
    label: &'static str,
    area: gpui::WindowControlArea,
) -> impl IntoElement {
    h_flex()
        .id(id)
        .justify_center()
        .content_center()
        .occlude()
        .w(px(36.))
        .h_full()
        .text_size(px(11.))
        .hover(|style| style.bg(gpui::black().opacity(0.25)))
        .window_control_area(area)
        .child(Label::new(label).size(LabelSize::Small))
}

fn menu_button(
    id: &'static str,
    label: &'static str,
    menu: gpui::Entity<ContextMenu>,
) -> impl IntoElement {
    PopoverMenu::new(id)
        .menu(move |_window, _cx| Some(menu.clone()))
        .trigger(Button::new(id, label).style(ButtonStyle::Subtle))
}

impl Focusable for HmiWindow {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// agent 动态（P5 显控融合）：把 octos 桥接层记录的最近事件画成列表。
fn render_agent_activity(cx: &mut App) -> impl IntoElement {
    let items = octos_bridge::activity::recent(6);
    v_flex()
        .gap_1()
        .p_2()
        .rounded_md()
        .bg(cx.theme().colors().panel_background)
        .child(Label::new("Agent 动态").size(LabelSize::Small))
        .when(items.is_empty(), |this| {
            this.child(Label::new("暂无活动").size(LabelSize::XSmall))
        })
        .children(items.into_iter().map(|item| {
            Label::new(format!(
                "{:.0}s 前  {}",
                item.at.elapsed().as_secs_f32(),
                item.kind.label()
            ))
            .size(LabelSize::XSmall)
        }))
}

impl Render for HmiWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let elapsed = self.state.last_sample.elapsed().as_millis();
        let menu_bar = self.render_menu_bar(window, cx);

        v_flex()
            .key_context("HmiWindow")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(colors.editor_background)
            .child(menu_bar)
            .child(
                v_flex()
                    .gap_3()
                    .p_4()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(Label::new("显控面板").size(LabelSize::Large))
                            .child(
                                Label::new(format!("上次采样 {}ms 前", elapsed))
                                    .size(LabelSize::XSmall)
                                    .color(ui::Color::Muted),
                            ),
                    )
                    .when(self.show_kpi, |this| {
                        this.child(
                            v_flex()
                                .gap_3()
                                .child(
                                    h_flex().gap_3().children(
                                        self.state.tags[0..2]
                                            .iter()
                                            .map(|tag| self.render_kpi(tag, cx)),
                                    ),
                                )
                                .child(
                                    h_flex().gap_3().children(
                                        self.state.tags[2..4]
                                            .iter()
                                            .map(|tag| self.render_kpi(tag, cx)),
                                    ),
                                ),
                        )
                    })
                    .when(self.show_trend, |this| {
                        this.child(self.render_trend(&self.state.tags[2], cx))
                    })
                    .when(self.show_alarms, |this| this.child(self.render_alarms(cx)))
                    .child(render_agent_activity(cx)),
            )
    }
}

/// 打开显控面板窗口。
pub fn open_window(cx: &mut App) {
    // 用当前显示器 + 正确 display_id 计算 bounds：否则 DPI 缩放下内容会被放大裁切
    let display_id = cx.active_display().map(|display| display.id());
    let bounds = Bounds::centered(display_id, size(px(1000.), px(760.)), cx);
    cx.open_window(
        WindowOptions {
            // 不要系统标题栏条：菜单栏自己就是标题区（右上角画 最小化/最大化/关闭）
            titlebar: None,
            focus: true,
            show: true,
            kind: gpui::WindowKind::Normal,
            window_background: cx.theme().window_background_appearance(),
            // 用系统标题栏：Windows 自带 最小化/最大化/关闭（最稳，不受自绘布局影响）
            window_decorations: Some(gpui::WindowDecorations::Server),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id,
            window_min_size: Some(Size {
                width: px(560.),
                height: px(360.),
            }),
            ..Default::default()
        },
        |_window, cx| cx.new(|cx| HmiWindow::new(cx)),
    )
    .ok();
}

/// 注册全局动作：任何地方派发 `ewfuse_hmi::OpenHmi` 都会打开面板。
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenHmi, cx| open_window(cx));
}
