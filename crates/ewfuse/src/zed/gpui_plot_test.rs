//! GPUI Plot 测试窗口。
//!
//! 左侧列出 gpui_plot 支持的全部绘图类型，右侧绘制当前选中的类型。

use gpui::{
    App, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, div, px, size,
};
use gpui_plot::{
    Arrow, Arrows, Axis, Bar, BarChart, BoxElem, BoxPlot, Color32, FilledArea, HLine, Heatmap,
    Line, Plot, PlotBounds, PlotImage, PlotPoint, PlotPoints, PlotTheme, Points, Polygon, Span,
    Text, VLine,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlotKind {
    Line,
    Points,
    Arrows,
    BarChart,
    BoxPlot,
    Heatmap,
    PlotImage,
    Text,
    Polygon,
    FilledArea,
    HLine,
    VLine,
    Span,
}

impl PlotKind {
    const ALL: [Self; 13] = [
        Self::Line,
        Self::Points,
        Self::Arrows,
        Self::BarChart,
        Self::BoxPlot,
        Self::Heatmap,
        Self::PlotImage,
        Self::Text,
        Self::Polygon,
        Self::FilledArea,
        Self::HLine,
        Self::VLine,
        Self::Span,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Points => "Points",
            Self::Arrows => "Arrows",
            Self::BarChart => "BarChart",
            Self::BoxPlot => "BoxPlot",
            Self::Heatmap => "Heatmap",
            Self::PlotImage => "PlotImage",
            Self::Text => "Text",
            Self::Polygon => "Polygon",
            Self::FilledArea => "FilledArea",
            Self::HLine => "HLine",
            Self::VLine => "VLine",
            Self::Span => "Span",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Line => "折线 / 时间序列，支持 Arc 数据共享",
            Self::Points => "散点图，支持标记半径与颜色",
            Self::Arrows => "向量箭头，含箭头头部",
            Self::BarChart => "柱状图，支持正负柱高",
            Self::BoxPlot => "箱线图：箱体、中位数、上下须",
            Self::Heatmap => "二维矩阵热力图",
            Self::PlotImage => "坐标域内的图像占位与坐标变换",
            Self::Text => "图内文本标注",
            Self::Polygon => "任意凸/凹多边形",
            Self::FilledArea => "两条曲线之间的填充区域",
            Self::HLine => "水平参考线",
            Self::VLine => "垂直参考线",
            Self::Span => "X 区间高亮",
        }
    }

    fn element_id(self) -> &'static str {
        match self {
            Self::Line => "gpui-plot-test-line",
            Self::Points => "gpui-plot-test-points",
            Self::Arrows => "gpui-plot-test-arrows",
            Self::BarChart => "gpui-plot-test-bar-chart",
            Self::BoxPlot => "gpui-plot-test-box-plot",
            Self::Heatmap => "gpui-plot-test-heatmap",
            Self::PlotImage => "gpui-plot-test-image",
            Self::Text => "gpui-plot-test-text",
            Self::Polygon => "gpui-plot-test-polygon",
            Self::FilledArea => "gpui-plot-test-filled-area",
            Self::HLine => "gpui-plot-test-hline",
            Self::VLine => "gpui-plot-test-vline",
            Self::Span => "gpui-plot-test-span",
        }
    }
}

struct GpuiPlotTestView {
    selected: usize,
}

impl GpuiPlotTestView {
    fn new() -> Self {
        let selected = std::env::var("ZED_GPUI_PLOT_TEST_KIND")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .map(|index| index.min(PlotKind::ALL.len() - 1))
            .unwrap_or(0);
        Self { selected }
    }

    fn kind(&self) -> PlotKind {
        PlotKind::ALL[self.selected]
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        cx.notify();
    }

    fn item_button(
        &self,
        index: usize,
        kind: PlotKind,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let selected = self.selected == index;
        div()
            .id(("gpui-plot-type", index))
            .w_full()
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .bg(if selected {
                gpui::rgb(0x2f6feb)
            } else {
                gpui::rgb(0x2a2a2a)
            })
            .text_color(if selected {
                gpui::rgb(0xffffff)
            } else {
                gpui::rgb(0xc8c8c8)
            })
            .on_click(cx.listener(move |view, _, _, cx| view.select(index, cx)))
            .child(kind.label())
            .into_any_element()
    }
}

impl Render for GpuiPlotTestView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected;
        let kind = self.kind();
        let plot = build_plot(kind);

        div()
            .size_full()
            .flex()
            .bg(gpui::rgb(0x1e1e1e))
            .text_color(gpui::rgb(0xd4d4d4))
            .child(
                div()
                    .w(px(250.))
                    .h_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .bg(gpui::rgb(0x252526))
                    .border_r_1()
                    .border_color(gpui::rgb(0x3a3a3a))
                    .child(div().text_xl().child("GPUI Plot Test"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(gpui::rgb(0x8a8a8a))
                            .child("点击类型切换，右侧为 GPUI 原生绘制。"),
                    )
                    .child(div().h(px(6.)))
                    .child(
                        div()
                            .id("gpui-plot-type-list")
                            .flex()
                            .flex_col()
                            .gap_1()
                            .overflow_y_scroll()
                            .children(
                                PlotKind::ALL
                                    .iter()
                                    .enumerate()
                                    .map(|(index, kind)| self.item_button(index, *kind, cx)),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_sm()
                            .text_color(gpui::rgb(0x9a9a9a))
                            .child(format!(
                                "{}/{} · {}",
                                selected + 1,
                                PlotKind::ALL.len(),
                                kind.label()
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(gpui::rgb(0x8a8a8a))
                            .child(kind.description()),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_lg().child(kind.label()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(gpui::rgb(0x9a9a9a))
                                    .child("左键拖动平移 · 滚轮缩放 · 右键框选缩放 · 双击重置"),
                            ),
                    )
                    .child(div().h(px(300.)).min_h_0().child(plot)),
            )
    }
}

fn build_plot(kind: PlotKind) -> Plot {
    let mut plot = Plot::new(kind.element_id())
        .theme(PlotTheme::dark())
        .x_axis(Axis::linear().label("X").ticks(6))
        .y_axis(Axis::linear().label("Y").ticks(6));

    match kind {
        PlotKind::Line => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(sine_points(0.0, 10.0, 160, 1.0, 0.0)).name("sine"));
                ui.line(
                    Line::new(sine_points(0.0, 10.0, 160, 0.6, 1.5))
                        .color(Color32::from_rgb(78, 201, 176))
                        .name("cosine"),
                );
            });
        }
        PlotKind::Points => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let points = (0..80)
                    .map(|index| {
                        let x = index as f64 / 8.0;
                        PlotPoint::new(x, (x * 1.7).sin() * 1.4 + (index % 7) as f64 * 0.08 - 0.2)
                    })
                    .collect::<Vec<_>>();
                ui.points(
                    Points::new(PlotPoints::from(points))
                        .radius(3.5)
                        .name("samples"),
                );
            });
        }
        PlotKind::Arrows => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let arrows = (0..12).map(|index| {
                    let x = (index % 4) as f64 * 2.0 + 1.0;
                    let y = (index / 4) as f64 * 1.5 - 1.5;
                    Arrow::new(PlotPoint::new(x, y), PlotPoint::new(x + 1.0, y + 0.6))
                });
                ui.arrows(Arrows::new(arrows).head_size(10.0).name("vectors"));
            });
        }
        PlotKind::BarChart => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let bars = (0..9).map(|index| {
                    let x = index as f64 + 1.0;
                    let y = (index as f64 * 1.3).sin() * 1.8;
                    Bar::new(x, y, 0.62)
                });
                ui.bar_chart(BarChart::new(bars).name("bars"));
            });
        }
        PlotKind::BoxPlot => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let boxes = (0..6).map(|index| {
                    let x = index as f64 * 1.4 + 1.0;
                    let base = (index as f64 * 1.1).sin() * 0.8;
                    BoxElem::new(x, base - 1.2, base - 0.5, base, base + 0.6, base + 1.3, 0.6)
                });
                ui.box_plot(BoxPlot::new(boxes).name("boxes"));
            });
        }
        PlotKind::Heatmap => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 8.0));
                let values = (0..8)
                    .map(|row| {
                        (0..12)
                            .map(|col| ((row as f64 * 0.8).sin() + (col as f64 * 0.5).cos()) * 2.0)
                            .collect()
                    })
                    .collect();
                ui.heatmap(
                    Heatmap::new(values)
                        .colors(
                            Color32::from_rgb(24, 38, 64),
                            Color32::from_rgb(100, 190, 255),
                        )
                        .name("matrix"),
                );
            });
        }
        PlotKind::PlotImage => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 6.0));
                ui.image(
                    PlotImage::new(PlotPoint::new(1.0, 1.0), 8.0, 4.0)
                        .cells(16)
                        .label("PlotImage")
                        .name("image"),
                );
            });
        }
        PlotKind::Text => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 10.0));
                ui.text(
                    Text::new(PlotPoint::new(1.0, 8.0), "Text item")
                        .size(18.0)
                        .color(Color32::from_rgb(100, 190, 255)),
                );
                ui.text(Text::new(PlotPoint::new(5.0, 5.0), "center").size(14.0));
                ui.text(Text::new(PlotPoint::new(9.0, 2.0), "right").size(14.0));
            });
        }
        PlotKind::Polygon => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 10.0));
                let polygon = [(2.0, 2.0), (8.0, 2.5), (9.0, 7.0), (5.0, 8.5), (1.5, 6.0)]
                    .into_iter()
                    .map(|(x, y)| PlotPoint::new(x, y));
                ui.polygon(Polygon::new(polygon).name("polygon"));
            });
        }
        PlotKind::FilledArea => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let upper = sine_points(0.0, 10.0, 140, 1.0, 0.5);
                let lower = sine_points(0.0, 10.0, 140, 0.5, -1.2);
                ui.filled_area(
                    FilledArea::new(upper, lower)
                        .fill(Color32::from_rgba_unmultiplied(78, 201, 176, 80))
                        .name("area"),
                );
            });
        }
        PlotKind::HLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(sine_points(0.0, 10.0, 120, 1.0, 0.0)).name("sine"));
                ui.hline(HLine::new(1.2).name("alarm"));
                ui.hline(
                    HLine::new(-0.8)
                        .color(Color32::from_rgb(78, 201, 176))
                        .name("lower"),
                );
            });
        }
        PlotKind::VLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(sine_points(0.0, 10.0, 120, 1.0, 0.0)).name("sine"));
                ui.vline(VLine::new(3.0).name("marker"));
                ui.vline(
                    VLine::new(7.0)
                        .color(Color32::from_rgb(197, 134, 192))
                        .name("marker 2"),
                );
            });
        }
        PlotKind::Span => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(sine_points(0.0, 10.0, 120, 1.0, 0.0)).name("sine"));
                ui.span(Span::new().x_range(3.0, 6.0).name("selection"));
            });
        }
    }

    plot
}

fn sine_points(min_x: f64, max_x: f64, count: usize, amplitude: f64, offset: f64) -> PlotPoints {
    let points = (0..count)
        .map(|index| {
            let t = index as f64 / (count.saturating_sub(1).max(1)) as f64;
            let x = min_x + (max_x - min_x) * t;
            PlotPoint::new(x, (x * 1.5 + offset).sin() * amplitude + offset)
        })
        .collect::<Vec<_>>();
    PlotPoints::from(points)
}

/// 延后到菜单事件结束后再创建窗口。
pub fn open_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(16))
            .await;
        cx.update(open);
    })
    .detach();
}

/// 打开或聚焦 GPUI Plot 测试窗口。
pub fn open(cx: &mut App) {
    if let Some(existing) = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<GpuiPlotTestView>())
    {
        if let Err(error) = existing.update(cx, |_, window, _| window.activate_window()) {
            log::warn!("[gpui-plot-test] could not focus the window: {error}");
        }
        return;
    }

    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("GPUI Plot Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    match cx.open_window(options, |_, cx| cx.new(|_| GpuiPlotTestView::new())) {
        Ok(_) => log::info!("[gpui-plot-test] window opened"),
        Err(error) => log::error!("[gpui-plot-test] could not open the window: {error}"),
    }
}

/// 调试入口：`ZED_GPUI_PLOT_TEST_OPEN=1` 启动后自动打开。
pub fn init(cx: &mut App) {
    if std::env::var("ZED_GPUI_PLOT_TEST_ACTION").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1600))
                .await;
            cx.update(|cx| {
                cx.dispatch_action(&zed_actions::OpenGpuiPlotTest);
            });
        })
        .detach();
    }

    if std::env::var("ZED_GPUI_PLOT_TEST_OPEN").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open);
        })
        .detach();
    }
}
