//! GPUI Plot 测试窗口。
//!
//! 左侧列出 `GraphType` 目录中的全部类型，右侧绘制当前选中的类型。

use std::sync::Arc;

use gpui::{
    App, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, div, px, size,
};
use gpui_plot::{
    Alluvial, Andrews, Area, Arrow, Arrows, Axis, Bar, BarChart, Bars3D, BoxElem, BoxPlot,
    BubbleMatrix, Bullet, Candlestick, Chord, ClusterPlot, Color32, ColumnRole, Contour, DataTable,
    Dendrogram, DensityDots, Durov, FilledArea, FloatingBars3D, FloatingColumn, Function3D, Gantt,
    GanttTask, GraphCategory, GraphPage, GraphType, GroupedBarChart, HLine, Heatmap, Histogram,
    HistogramDistribution, ImageData, KiteDiagram, Layer, Legend, Line, Line3D, LineMode, Lollipop,
    Matrix, Network, NetworkEdge, NetworkNode, Ohlc, Parallel, Parametric3D, Pie, Pie3D, Piper,
    Plot, PlotBounds, PlotImage, PlotInteractions, PlotPoint, PlotPoints, PlotTheme, Points,
    PolarBar, PolarBubble, PolarContour, PolarHeatmap, PolarLine, Polygon, QQPlot, Radar, RangeBar,
    Ribbon3D, Ridgeline, RightAxis, RowLine, Rug, RugAxis, Sankey, Scatter3D, SharedXAxis,
    SharedYAxis, SmithChart, Span, StackedArea, StackedBarChart, StackedBars3D, StackedBridge,
    StackedHeatmap3D, StackedHistogram, StackedHistogramMode, Stiff, Sunburst, Surface3D, Template,
    Ternary, Ternary3D, Text, TopAxis, Treemap, VLine, Vector3, Vector3D, Violin, Waterfall,
    Waterfall3D, Windrose,
};

struct GpuiPlotTestView {
    selected: usize,
}

impl GpuiPlotTestView {
    fn new() -> Self {
        let selected = std::env::var("ZED_GPUI_PLOT_TEST_KIND")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .map(|index| index.min(GraphType::ALL.len() - 1))
            .unwrap_or(0);
        Self { selected }
    }

    fn graph_type(&self) -> GraphType {
        GraphType::ALL[self.selected]
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        cx.notify();
    }

    fn item_button(
        &self,
        index: usize,
        graph_type: GraphType,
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
            .child(graph_type.name())
            .into_any_element()
    }
}

impl Render for GpuiPlotTestView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected;
        let graph_type = self.graph_type();
        let plot = build_plot(graph_type);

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
                                GraphType::ALL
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
                                GraphType::ALL.len(),
                                graph_type.name()
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(gpui::rgb(0x8a8a8a))
                            .child(graph_type.description()),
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
                            .child(div().text_lg().child(graph_type.name()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(gpui::rgb(0x9a9a9a))
                                    .child("左键拖动平移 · 滚轮缩放 · 右键框选缩放 · 双击重置"),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(GraphPage::new().add_plot(plot)),
                    ),
            )
    }
}

fn is_3d_graph_type(graph_type: GraphType) -> bool {
    graph_type.category() == GraphCategory::ThreeD
        || matches!(
            graph_type,
            GraphType::Ternary3D
                | GraphType::Ternary3DLine
                | GraphType::Ternary3DError
                | GraphType::Ternary3DLineError
                | GraphType::Ternary3DDrop
                | GraphType::Ternary3DLineDrop
                | GraphType::Ternary3DLineErrorDrop
                | GraphType::Ternary3DErrorDrop
        )
}

fn build_plot(graph_type: GraphType) -> Plot {
    let mut legend = if std::env::var("ZED_GPUI_PLOT_TEST_LEGEND_TITLE").as_deref() == Ok("1") {
        Legend::right().title("Plot Legend")
    } else {
        Legend::right()
    };
    if std::env::var("ZED_GPUI_PLOT_TEST_LEGEND_HORIZONTAL").as_deref() == Ok("1") {
        legend = legend.horizontal();
    }
    if let Ok(width) = std::env::var("ZED_GPUI_PLOT_TEST_LEGEND_WIDTH") {
        if let Ok(width) = width.parse::<f32>() {
            legend = legend.width(width);
        }
    }
    if let Ok(value) = std::env::var("ZED_GPUI_PLOT_TEST_LEGEND_CONTROLS") {
        legend = legend.show_controls(value != "0");
    }
    let mut plot = Plot::new(graph_type.element_id())
        .theme(PlotTheme::dark())
        .legend(legend)
        .x_axis(Axis::linear().label("X").ticks(6))
        .y_axis(Axis::linear().label("Y").ticks(6));
    if std::env::var("ZED_GPUI_PLOT_TEST_TITLE").as_deref() == Ok("1") {
        plot = plot.title("Plot Title");
    }
    if std::env::var("ZED_GPUI_PLOT_TEST_SUBTITLE").as_deref() == Ok("1") {
        plot = plot.subtitle("Plot Subtitle");
    }

    match graph_type {
        GraphType::Line => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(line_points(0.0, 10.0, 160, 1.0, 0.0)).name("sine"));
                ui.line(
                    Line::new(line_points(0.0, 10.0, 160, 0.6, 1.5))
                        .color(Color32::from_rgb(78, 201, 176))
                        .name("cosine"),
                );
            });
        }
        GraphType::LineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(
                    Line::new(line_points(0.0, 10.0, 30, 1.0, 0.0))
                        .markers(3.5)
                        .name("line + symbol"),
                );
            });
        }
        GraphType::LineErrorY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let errors: Arc<[f64]> = (0..30)
                    .map(|index| 0.2 + (index % 4) as f64 * 0.1)
                    .collect();
                ui.line(
                    Line::new(line_points(0.0, 10.0, 30, 1.0, 0.0))
                        .markers(3.0)
                        .error_y(errors)
                        .name("line + Y error"),
                );
            });
        }
        GraphType::LineErrorX => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let errors: Arc<[f64]> = (0..30)
                    .map(|index| 0.08 + (index % 3) as f64 * 0.04)
                    .collect();
                ui.line(
                    Line::new(line_points(0.0, 10.0, 30, 1.0, 0.0))
                        .markers(3.0)
                        .error_x(errors)
                        .name("line + X error"),
                );
            });
        }
        GraphType::LineErrorXY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let errors_x: Arc<[f64]> = (0..30)
                    .map(|index| 0.08 + (index % 3) as f64 * 0.04)
                    .collect();
                let errors_y: Arc<[f64]> = (0..30)
                    .map(|index| 0.2 + (index % 4) as f64 * 0.1)
                    .collect();
                ui.line(
                    Line::new(line_points(0.0, 10.0, 30, 1.0, 0.0))
                        .markers(3.0)
                        .error_x(errors_x)
                        .error_y(errors_y)
                        .name("line + XY error"),
                );
            });
        }
        GraphType::HorizontalStep => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(
                    Line::new(line_points(0.0, 10.0, 30, 1.0, 0.0))
                        .mode(LineMode::HorizontalStep)
                        .name("horizontal step"),
                );
            });
        }
        GraphType::Spline => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(
                    Line::new(line_points(0.0, 10.0, 16, 1.0, 0.0))
                        .mode(LineMode::Spline)
                        .name("spline"),
                );
            });
        }
        GraphType::VerticalStep => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(
                    Line::new(line_points(0.0, 10.0, 16, 1.0, 0.0))
                        .mode(LineMode::VerticalStep)
                        .name("vertical step"),
                );
            });
        }
        GraphType::Lollipop => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.lollipop(
                    Lollipop::new(line_points(0.0, 10.0, 16, 1.0, 0.0))
                        .marker_radius(4.0)
                        .name("lollipop"),
                );
            });
        }
        GraphType::VerticalDropLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.lollipop(
                    Lollipop::new(line_points(0.0, 10.0, 16, 1.0, 0.0))
                        .marker_radius(0.0)
                        .name("drop line"),
                );
            });
        }
        GraphType::Scatter | GraphType::BinnedScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.points(Points::new(scatter_points()).radius(3.5).name("samples"));
            });
        }
        GraphType::ColorMappedScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let colors: Arc<[Color32]> = (0..80)
                    .map(|index| {
                        Color32::from_rgb(
                            80 + (index * 7 % 150) as u8,
                            120 + (index * 3 % 120) as u8,
                            180 + (index % 70) as u8,
                        )
                    })
                    .collect();
                ui.points(
                    Points::new(scatter_points())
                        .colors(colors)
                        .radius(3.5)
                        .name("color mapped"),
                );
            });
        }
        GraphType::ScatterErrorY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let errors: Arc<[f64]> = (0..40)
                    .map(|index| 0.25 + (index % 5) as f64 * 0.1)
                    .collect();
                ui.points(
                    Points::new(error_scatter_points())
                        .radius(3.0)
                        .error_y(errors)
                        .name("scatter with Y error"),
                );
            });
        }
        GraphType::ScatterErrorX => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let errors: Arc<[f64]> = (0..40)
                    .map(|index| 0.25 + (index % 5) as f64 * 0.1)
                    .collect();
                ui.points(
                    Points::new(error_scatter_points())
                        .radius(3.0)
                        .error_x(errors)
                        .name("scatter with X error"),
                );
            });
        }
        GraphType::ScatterErrorXY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let errors: Arc<[f64]> = (0..40)
                    .map(|index| 0.25 + (index % 5) as f64 * 0.1)
                    .collect();
                let errors_y: Arc<[f64]> = (0..40)
                    .map(|index| 0.2 + (index % 4) as f64 * 0.12)
                    .collect();
                ui.points(
                    Points::new(error_scatter_points())
                        .radius(3.0)
                        .error_x(errors)
                        .error_y(errors_y)
                        .name("scatter with XY error"),
                );
            });
        }
        GraphType::Bubble => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let sizes: Arc<[f32]> = (0..30)
                    .map(|index| 3.0 + (index % 7) as f32 * 1.3)
                    .collect();
                ui.points(Points::new(bubble_points()).sizes(sizes).name("bubble"));
            });
        }
        GraphType::BubbleErrorY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let sizes: Arc<[f32]> = (0..30)
                    .map(|index| 3.0 + (index % 7) as f32 * 1.3)
                    .collect();
                let errors: Arc<[f64]> = (0..30)
                    .map(|index| 0.2 + (index % 4) as f64 * 0.1)
                    .collect();
                ui.points(
                    Points::new(bubble_points())
                        .sizes(sizes)
                        .error_y(errors)
                        .name("bubble + Y error"),
                );
            });
        }
        GraphType::BubbleErrorX => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let sizes: Arc<[f32]> = (0..30)
                    .map(|index| 3.0 + (index % 7) as f32 * 1.3)
                    .collect();
                let errors: Arc<[f64]> = (0..30)
                    .map(|index| 0.08 + (index % 3) as f64 * 0.04)
                    .collect();
                ui.points(
                    Points::new(bubble_points())
                        .sizes(sizes)
                        .error_x(errors)
                        .name("bubble + X error"),
                );
            });
        }
        GraphType::BubbleErrorXY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let sizes: Arc<[f32]> = (0..30)
                    .map(|index| 3.0 + (index % 7) as f32 * 1.3)
                    .collect();
                let errors_x: Arc<[f64]> = (0..30)
                    .map(|index| 0.08 + (index % 3) as f64 * 0.04)
                    .collect();
                let errors_y: Arc<[f64]> = (0..30)
                    .map(|index| 0.2 + (index % 4) as f64 * 0.1)
                    .collect();
                ui.points(
                    Points::new(bubble_points())
                        .sizes(sizes)
                        .error_x(errors_x)
                        .error_y(errors_y)
                        .name("bubble + XY error"),
                );
            });
        }
        GraphType::ColorMappedBubble => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let sizes: Arc<[f32]> = (0..30)
                    .map(|index| 3.0 + (index % 7) as f32 * 1.3)
                    .collect();
                let colors: Arc<[Color32]> = (0..30)
                    .map(|index| {
                        Color32::from_rgb(
                            80 + (index * 9 % 150) as u8,
                            110 + (index * 5 % 130) as u8,
                            200 + (index % 50) as u8,
                        )
                    })
                    .collect();
                ui.points(
                    Points::new(bubble_points())
                        .sizes(sizes)
                        .colors(colors)
                        .name("color bubble"),
                );
            });
        }
        GraphType::Vector | GraphType::VectorAngle => {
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
        GraphType::Radar => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.radar(
                    Radar::new(vec![
                        vec![0.8, 0.6, 0.9, 0.4, 0.7, 0.5],
                        vec![0.4, 0.8, 0.5, 0.9, 0.3, 0.6],
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .name("radar"),
                );
            });
        }
        GraphType::RadarFilled => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.radar(
                    Radar::new(vec![
                        vec![0.8, 0.6, 0.9, 0.4, 0.7, 0.5],
                        vec![0.4, 0.8, 0.5, 0.9, 0.3, 0.6],
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .filled(true)
                    .name("radar filled"),
                );
            });
        }
        GraphType::RadarScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.radar(
                    Radar::new(vec![
                        vec![0.8, 0.6, 0.9, 0.4, 0.7, 0.5],
                        vec![0.4, 0.8, 0.5, 0.9, 0.3, 0.6],
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .line(false)
                    .name("radar scatter"),
                );
            });
        }
        GraphType::RadarLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.radar(
                    Radar::new(vec![
                        vec![0.8, 0.6, 0.9, 0.4, 0.7, 0.5],
                        vec![0.4, 0.8, 0.5, 0.9, 0.3, 0.6],
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .markers(false)
                    .name("radar line"),
                );
            });
        }
        GraphType::RadarFilledScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.radar(
                    Radar::new(vec![
                        vec![0.8, 0.6, 0.9, 0.4, 0.7, 0.5],
                        vec![0.4, 0.8, 0.5, 0.9, 0.3, 0.6],
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .filled(true)
                    .line(false)
                    .name("radar filled scatter"),
                );
            });
        }
        GraphType::RadarFilledLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.radar(
                    Radar::new(vec![
                        vec![0.8, 0.6, 0.9, 0.4, 0.7, 0.5],
                        vec![0.4, 0.8, 0.5, 0.9, 0.3, 0.6],
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .filled(true)
                    .markers(false)
                    .name("radar filled line"),
                );
            });
        }
        GraphType::Polar => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..180)
                    .map(|index| {
                        let theta = index as f64 / 180.0 * std::f64::consts::TAU * 2.0;
                        PlotPoint::new(theta, 1.0 + (theta * 3.0).sin() * 0.25)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(PolarLine::new(points).name("polar"));
            });
        }
        GraphType::PolarScatter => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..36)
                    .map(|index| {
                        let theta = index as f64 / 36.0 * std::f64::consts::TAU;
                        PlotPoint::new(theta * 2.0, 0.8 + (theta * 2.7).sin() * 0.3)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .line(false)
                        .markers(true)
                        .name("polar scatter"),
                );
            });
        }
        GraphType::PolarSymbol => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..36)
                    .map(|index| {
                        let theta = index as f64 / 36.0 * std::f64::consts::TAU;
                        PlotPoint::new(theta * 2.0, 0.8 + (theta * 2.7).sin() * 0.3)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .markers(true)
                        .name("polar line + symbol"),
                );
            });
        }
        GraphType::PolarBar => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                ui.polar_bar(
                    PolarBar::new([0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6])
                        .gap(0.12)
                        .name("polar bars"),
                );
            });
        }
        GraphType::PolarBarLine => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(PolarLine::new(points).name("polar overlay"));
            });
        }
        GraphType::PolarBarScatter => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .line(false)
                        .markers(true)
                        .name("polar overlay"),
                );
            });
        }
        GraphType::PolarBarArea => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .filled(true)
                        .markers(true)
                        .name("polar overlay"),
                );
            });
        }
        GraphType::PolarBarLineScatter => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(PolarLine::new(points).markers(true).name("polar overlay"));
            });
        }
        GraphType::PolarBarAreaLine => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(PolarLine::new(points).filled(true).name("polar overlay"));
            });
        }
        GraphType::PolarBarAreaScatter => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .filled(true)
                        .line(false)
                        .markers(true)
                        .name("polar overlay"),
                );
            });
        }
        GraphType::PolarBarAreaLineScatter => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let values = [0.8, 0.5, 1.2, 0.7, 1.5, 0.4, 1.0, 0.6];
                ui.polar_bar(PolarBar::new(values).gap(0.12).name("polar bars"));
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        PlotPoint::new(
                            index as f64 / values.len() as f64 * std::f64::consts::TAU,
                            *value,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .filled(true)
                        .markers(true)
                        .name("polar overlay"),
                );
            });
        }
        GraphType::PolarArea => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..90)
                    .map(|index| {
                        let theta = index as f64 / 90.0 * std::f64::consts::TAU * 2.0;
                        PlotPoint::new(theta, 0.9 + (theta * 2.0).sin() * 0.35)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(PolarLine::new(points).filled(true).name("polar area"));
            });
        }
        GraphType::PolarAreaSymbol => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..90)
                    .map(|index| {
                        let theta = index as f64 / 90.0 * std::f64::consts::TAU * 2.0;
                        PlotPoint::new(theta, 0.9 + (theta * 2.0).sin() * 0.35)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .filled(true)
                        .markers(true)
                        .name("polar area + symbol"),
                );
            });
        }
        GraphType::PolarAreaLine => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..90)
                    .map(|index| {
                        let theta = index as f64 / 90.0 * std::f64::consts::TAU * 2.0;
                        PlotPoint::new(theta, 0.9 + (theta * 2.0).sin() * 0.35)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .filled(true)
                        .name("polar area + line"),
                );
            });
        }
        GraphType::PolarAreaLineSymbol => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..90)
                    .map(|index| {
                        let theta = index as f64 / 90.0 * std::f64::consts::TAU * 2.0;
                        PlotPoint::new(theta, 0.9 + (theta * 2.0).sin() * 0.35)
                    })
                    .collect::<Vec<_>>();
                ui.polar_line(
                    PolarLine::new(points)
                        .filled(true)
                        .markers(true)
                        .name("polar area + line + symbol"),
                );
            });
        }
        GraphType::PolarBubble => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.3, 0.0, 2.0));
                let points = (0..24)
                    .map(|index| {
                        let theta = index as f64 / 24.0 * std::f64::consts::TAU;
                        PlotPoint::new(theta, 0.8 + (theta * 2.0).sin() * 0.35)
                    })
                    .collect::<Vec<_>>();
                let sizes = (0..24)
                    .map(|index| 0.4 + (index as f64 * 0.8).sin().abs() * 1.2)
                    .collect::<Vec<_>>();
                ui.item(PolarBubble::new(points).sizes(sizes).name("polar bubbles"));
            });
        }
        GraphType::PolarQuiver => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(-3.0, 3.0, -3.0, 3.0));
                let arrows = (0..16).map(|index| {
                    let angle = index as f64 / 16.0 * std::f64::consts::TAU;
                    let radius = 1.2 + (angle * 3.0).sin() * 0.3;
                    let angle2 = angle + 0.3;
                    let radius2 = radius + 0.7;
                    Arrow::new(
                        PlotPoint::new(radius * angle.cos(), radius * angle.sin()),
                        PlotPoint::new(radius2 * angle2.cos(), radius2 * angle2.sin()),
                    )
                });
                ui.arrows(Arrows::new(arrows).name("polar quiver"));
            });
        }
        GraphType::Ternary => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.ternary(
                    Ternary::new([
                        [0.7, 0.2, 0.1],
                        [0.2, 0.6, 0.2],
                        [0.1, 0.2, 0.7],
                        [0.4, 0.4, 0.2],
                    ])
                    .name("ternary"),
                );
            });
        }
        GraphType::TernaryScatter => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.ternary(
                    Ternary::new([
                        [0.7, 0.2, 0.1],
                        [0.2, 0.6, 0.2],
                        [0.1, 0.2, 0.7],
                        [0.4, 0.4, 0.2],
                        [0.5, 0.3, 0.2],
                    ])
                    .line(false)
                    .markers(true)
                    .closed(false)
                    .name("ternary scatter"),
                );
            });
        }
        GraphType::Ternary3D
        | GraphType::Ternary3DLine
        | GraphType::Ternary3DError
        | GraphType::Ternary3DLineError
        | GraphType::Ternary3DDrop
        | GraphType::Ternary3DLineDrop
        | GraphType::Ternary3DLineErrorDrop
        | GraphType::Ternary3DErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let points = (0..80).map(|index| {
                    let a = (index as f64 * 0.173).sin().abs() * 0.4 + 0.1;
                    let b = (index as f64 * 0.111).cos().abs() * 0.4 + 0.1;
                    let c = (1.0 - a - b).max(0.05);
                    let total = a + b + c;
                    let a = a / total;
                    let b = b / total;
                    let c = c / total;
                    (a, b, c, (a * 3.0 + b * 2.0).sin() * 2.0 + c)
                });
                let mut ternary = Ternary3D::new(points).name("3D ternary scatter");
                if matches!(
                    graph_type,
                    GraphType::Ternary3DLine
                        | GraphType::Ternary3DLineError
                        | GraphType::Ternary3DLineDrop
                        | GraphType::Ternary3DLineErrorDrop
                ) {
                    ternary = ternary.line(true);
                }
                if matches!(
                    graph_type,
                    GraphType::Ternary3DError
                        | GraphType::Ternary3DErrorDrop
                        | GraphType::Ternary3DLineError
                        | GraphType::Ternary3DLineErrorDrop
                ) {
                    ternary = ternary.error_z(0.3);
                }
                if matches!(
                    graph_type,
                    GraphType::Ternary3DDrop
                        | GraphType::Ternary3DErrorDrop
                        | GraphType::Ternary3DLineDrop
                        | GraphType::Ternary3DLineErrorDrop
                ) {
                    ternary = ternary.drop_lines(true);
                }
                ui.ternary3d(ternary);
            });
        }
        GraphType::Candlestick => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -1.5, 1.5));
                let values = (0..12).map(|index| {
                    let x = index as f64 + 0.5;
                    let base = (x * 1.2).sin();
                    let open = base;
                    let close = base + (index % 3) as f64 * 0.15 - 0.15;
                    let high = open.max(close) + 0.3;
                    let low = open.min(close) - 0.3;
                    Ohlc::new(x, open, high, low, close)
                });
                ui.candlestick(Candlestick::new(values).name("candlestick"));
            });
        }
        GraphType::HighLowClose => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -1.5, 1.5));
                let values = (0..12).map(|index| {
                    let x = index as f64 + 0.5;
                    let close = (x * 1.2).sin();
                    Ohlc::new(x, close, close + 0.45, close - 0.45, close)
                });
                ui.candlestick(Candlestick::new(values).name("high-low-close"));
            });
        }
        GraphType::Bullet => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.7, 0.7, 0.0, 120.0));
                ui.bullet(
                    Bullet::new(78.0, 95.0)
                        .ranges([60.0, 85.0, 110.0])
                        .name("bullet"),
                );
            });
        }
        GraphType::Waterfall | GraphType::Bridge | GraphType::HorizontalBridge => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 10.5, -3.0, 12.0));
                ui.waterfall(
                    Waterfall::new([2.0, 3.0, -1.5, 2.5, -2.0, 4.0, 1.0, -1.0, 2.0])
                        .total(matches!(
                            graph_type,
                            GraphType::Bridge | GraphType::HorizontalBridge
                        ))
                        .horizontal(graph_type == GraphType::HorizontalBridge)
                        .name("waterfall"),
                );
            });
        }
        GraphType::StackedBridge
        | GraphType::StackedTotalBridge
        | GraphType::HorizontalStackedBridge
        | GraphType::HorizontalStackedTotalBridge => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 7.0, -2.0, 12.0));
                let series = vec![
                    vec![2.0, 1.0, -0.5, 1.5, 2.0, 1.0],
                    vec![1.0, 2.0, 1.0, 0.5, 1.0, 2.0],
                    vec![0.5, 1.0, 1.5, 1.0, 0.5, 1.0],
                ];
                ui.stacked_bridge(
                    StackedBridge::new(series)
                        .total(matches!(
                            graph_type,
                            GraphType::StackedTotalBridge | GraphType::HorizontalStackedTotalBridge
                        ))
                        .horizontal(matches!(
                            graph_type,
                            GraphType::HorizontalStackedBridge
                                | GraphType::HorizontalStackedTotalBridge
                        ))
                        .name("stacked bridge"),
                );
            });
        }
        GraphType::Gantt => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 6.0));
                let tasks = [
                    GanttTask::new(1.0, 1.0, 4.0),
                    GanttTask::new(2.0, 2.0, 6.0),
                    GanttTask::new(3.0, 4.0, 9.0),
                    GanttTask::new(4.0, 7.0, 11.0),
                    GanttTask::new(5.0, 8.0, 12.0),
                ];
                ui.gantt(Gantt::new(tasks).name("gantt"));
            });
        }
        GraphType::GanttProgress => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 6.0));
                let tasks = [
                    GanttTask::new(1.0, 1.0, 4.0).progress(0.65),
                    GanttTask::new(2.0, 2.0, 6.0).progress(0.35),
                    GanttTask::new(3.0, 4.0, 9.0).progress(0.8),
                    GanttTask::new(4.0, 7.0, 11.0).progress(0.2),
                    GanttTask::new(5.0, 8.0, 12.0).progress(1.0),
                ];
                ui.gantt(Gantt::new(tasks).name("gantt progress"));
            });
        }
        GraphType::FloatingColumn => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 12.0));
                let bars = (0..7).map(|index| {
                    let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                    RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.6)
                });
                ui.floating_column(FloatingColumn::new(bars).name("floating columns"));
            });
        }
        GraphType::FloatingColumnScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 12.0));
                let bars = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.6)
                    })
                    .collect::<Vec<_>>();
                ui.floating_column(
                    FloatingColumn::new(bars.iter().copied()).name("floating columns"),
                );
                let points = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        let high = low + 2.0 + index as f64 * 0.6;
                        PlotPoint::new(index as f64 + 0.5, (low + high) * 0.5)
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("points"));
            });
        }
        GraphType::FloatingColumnLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 12.0));
                let bars = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.6)
                    })
                    .collect::<Vec<_>>();
                ui.floating_column(
                    FloatingColumn::new(bars.iter().copied()).name("floating columns"),
                );
                let points = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        let high = low + 2.0 + index as f64 * 0.6;
                        PlotPoint::new(index as f64 + 0.5, (low + high) * 0.5)
                    })
                    .collect::<Vec<_>>();
                ui.line(Line::new(points).name("line"));
            });
        }
        GraphType::FloatingColumnScatterLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 12.0));
                let bars = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.6)
                    })
                    .collect::<Vec<_>>();
                ui.floating_column(
                    FloatingColumn::new(bars.iter().copied()).name("floating columns"),
                );
                let points = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        let high = low + 2.0 + index as f64 * 0.6;
                        PlotPoint::new(index as f64 + 0.5, (low + high) * 0.5)
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points.clone()).name("points"));
                ui.line(Line::new(points).name("line"));
            });
        }
        GraphType::FloatingColumnError => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 12.0));
                let bars = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.6)
                    })
                    .collect::<Vec<_>>();
                let errors = (0..7)
                    .map(|index| 0.25 + (index as f64 * 0.5).cos().abs() * 0.5)
                    .collect::<Vec<_>>();
                ui.floating_column(
                    FloatingColumn::new(bars)
                        .errors(errors)
                        .name("floating columns with error"),
                );
            });
        }
        GraphType::FloatingColumnLabel => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 12.0));
                let bars = (0..7)
                    .map(|index| {
                        let low = (index as f64 * 0.7).sin().abs() * 2.0 + 1.0;
                        RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.6)
                    })
                    .collect::<Vec<_>>();
                let labels = (0..7)
                    .map(|index| format!("{}", index + 1))
                    .collect::<Vec<_>>();
                ui.floating_column(
                    FloatingColumn::new(bars)
                        .labels(labels)
                        .name("floating columns with labels"),
                );
            });
        }
        GraphType::RangeBar => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 8.0));
                let bars = (0..7).map(|index| {
                    let low = (index as f64 * 0.5).sin().abs() * 2.0 + 1.0;
                    RangeBar::new(index as f64 + 0.5, low, low + 2.0 + index as f64 * 0.5)
                });
                ui.floating_column(
                    FloatingColumn::new(bars)
                        .horizontal(true)
                        .name("range bars"),
                );
            });
        }
        GraphType::Column => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let bars = (0..9).map(|index| {
                    let x = index as f64 + 1.0;
                    let y = (index as f64 * 1.3).sin() * 1.8;
                    Bar::new(x, y, 0.62)
                });
                ui.bar_chart(BarChart::new(bars).name("columns"));
            });
        }
        GraphType::ColumnLabel => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let bars = (0..7).map(|index| {
                    let x = index as f64 + 1.5;
                    let y = (index as f64 * 1.1).sin() * 1.5 + 0.2;
                    Bar::new(x, y, 0.62)
                });
                let labels = (0..7)
                    .map(|index| format!("{}", index + 1))
                    .collect::<Vec<_>>();
                ui.bar_chart(BarChart::new(bars).labels(labels).name("labeled columns"));
            });
        }
        GraphType::ColumnErrorY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let bars = (0..7).map(|index| {
                    let x = index as f64 + 1.5;
                    let y = (index as f64 * 1.1).sin() * 1.2;
                    Bar::new(x, y, 0.62)
                });
                let errors: Arc<[f64]> = (0..7)
                    .map(|index| 0.2 + (index % 3) as f64 * 0.15)
                    .collect();
                ui.bar_chart(
                    BarChart::new(bars)
                        .error_y(errors)
                        .name("columns with error"),
                );
            });
        }
        GraphType::ColumnLine | GraphType::ColumnLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 10.0));
                let bars = (0..7).map(|index| {
                    Bar::new(
                        index as f64 + 0.5,
                        3.0 + (index as f64 * 0.7).sin() * 2.0,
                        0.62,
                    )
                });
                ui.bar_chart(BarChart::new(bars).name("columns"));
                let line = (0..7)
                    .map(|index| {
                        PlotPoint::new(index as f64 + 0.5, 5.0 + (index as f64 * 0.9).cos() * 2.0)
                    })
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("line");
                if graph_type == GraphType::ColumnLineSymbol {
                    line = line.markers(3.0);
                }
                ui.line(line);
            });
        }
        GraphType::ColumnScatter
        | GraphType::ColumnScatterLine
        | GraphType::ColumnScatterLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 8.0));
                let bars = (0..7).map(|index| {
                    let x = index as f64 + 0.5;
                    Bar::new(x, 2.0 + (index as f64 * 0.7).sin().abs() * 3.0, 0.62)
                });
                ui.bar_chart(BarChart::new(bars).name("columns"));
                let points = (0..7)
                    .map(|index| {
                        PlotPoint::new(
                            index as f64 + 0.5,
                            2.0 + (index as f64 * 0.7).sin().abs() * 3.0,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("points"));
                if matches!(
                    graph_type,
                    GraphType::ColumnScatterLine | GraphType::ColumnScatterLineSymbol
                ) {
                    let line = (0..7)
                        .map(|index| {
                            PlotPoint::new(
                                index as f64 + 0.5,
                                2.0 + (index as f64 * 0.7).sin().abs() * 3.0,
                            )
                        })
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if graph_type == GraphType::ColumnScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::BarScatter | GraphType::BarScatterLine | GraphType::BarScatterLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 8.0));
                let bars = (0..7).map(|index| {
                    let y = index as f64 + 0.5;
                    Bar::new(y, 2.0 + (index as f64 * 0.7).sin().abs() * 3.0, 0.62)
                });
                ui.bar_chart(BarChart::new(bars).horizontal(true).name("bars"));
                let points = (0..7)
                    .map(|index| {
                        PlotPoint::new(
                            2.0 + (index as f64 * 0.7).sin().abs() * 3.0,
                            index as f64 + 0.5,
                        )
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("points"));
                if matches!(
                    graph_type,
                    GraphType::BarScatterLine | GraphType::BarScatterLineSymbol
                ) {
                    let line = (0..7)
                        .map(|index| {
                            PlotPoint::new(
                                2.0 + (index as f64 * 0.7).sin().abs() * 3.0,
                                index as f64 + 0.5,
                            )
                        })
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if graph_type == GraphType::BarScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::ColumnError => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 8.0));
                let bars = (0..7).map(|index| {
                    let x = index as f64 + 0.5;
                    Bar::new(x, 2.0 + (index as f64 * 0.7).sin().abs() * 3.0, 0.62)
                });
                let errors = (0..7)
                    .map(|index| 0.25 + (index as f64 * 0.5).cos().abs() * 0.5)
                    .collect::<Vec<_>>();
                ui.bar_chart(
                    BarChart::new(bars)
                        .horizontal(false)
                        .error_y(errors)
                        .name("columns"),
                );
            });
        }
        GraphType::BarLabel => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 8.0));
                let bars = (0..7).map(|index| {
                    let y = index as f64 + 0.5;
                    Bar::new(y, 2.0 + (index as f64 * 0.7).sin().abs() * 3.0, 0.62)
                });
                let labels = (0..7)
                    .map(|index| format!("{:.1}", 2.0 + (index as f64 * 0.7).sin().abs() * 3.0))
                    .collect::<Vec<_>>();
                ui.bar_chart(
                    BarChart::new(bars)
                        .horizontal(true)
                        .labels(labels)
                        .name("bars"),
                );
            });
        }
        GraphType::Interval => {
            plot = plot.build(|ui| {
                let bars = (0..8).map(|index| {
                    let x = index as f64 + 0.5;
                    let mean = 2.0 + (index as f64 * 0.7).sin() * 1.5;
                    RangeBar::new(x, mean - 0.8, mean + 0.9)
                });
                ui.floating_column(FloatingColumn::new(bars).name("intervals"));
                let points = (0..8)
                    .map(|index| {
                        let x = index as f64 + 0.5;
                        PlotPoint::new(x, 2.0 + (index as f64 * 0.7).sin() * 1.5)
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("mean"));
            });
        }
        GraphType::StackedColumnLine | GraphType::StackedColumnLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 12.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let totals = (0..7)
                    .map(|index| series.iter().map(|row| row[index]).sum::<f64>())
                    .collect::<Vec<_>>();
                ui.stacked_bar_chart(StackedBarChart::new(series).name("stacked columns"));
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64, value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if graph_type == GraphType::StackedColumnLineSymbol {
                    line = line.markers(3.0);
                }
                ui.line(line);
            });
        }
        GraphType::GroupedColumnLine
        | GraphType::GroupedColumnLineSymbol
        | GraphType::GroupedColumnErrorLine
        | GraphType::GroupedColumnErrorLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 12.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let totals = (0..7)
                    .map(|index| series.iter().map(|row| row[index]).sum::<f64>())
                    .collect::<Vec<_>>();
                let mut chart = GroupedBarChart::new(series).name("grouped columns");
                if matches!(
                    graph_type,
                    GraphType::GroupedColumnErrorLine | GraphType::GroupedColumnErrorLineSymbol
                ) {
                    chart = chart.errors(vec![vec![0.5, 0.4, 0.3, 0.4, 0.35, 0.3, 0.25]; 3]);
                }
                ui.grouped_bar_chart(chart);
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64, value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if matches!(
                    graph_type,
                    GraphType::GroupedColumnLineSymbol | GraphType::GroupedColumnErrorLineSymbol
                ) {
                    line = line.markers(3.0);
                }
                ui.line(line);
            });
        }
        GraphType::GroupedBarLine
        | GraphType::GroupedBarLineSymbol
        | GraphType::GroupedBarErrorLine
        | GraphType::GroupedBarErrorLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -0.5, 7.5));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let totals = (0..7)
                    .map(|index| series.iter().map(|row| row[index]).sum::<f64>())
                    .collect::<Vec<_>>();
                let mut chart = GroupedBarChart::new(series)
                    .horizontal(true)
                    .name("grouped bars");
                if matches!(
                    graph_type,
                    GraphType::GroupedBarErrorLine | GraphType::GroupedBarErrorLineSymbol
                ) {
                    chart = chart.errors(vec![vec![0.5, 0.4, 0.3, 0.4, 0.35, 0.3, 0.25]; 3]);
                }
                ui.grouped_bar_chart(chart);
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(value, index as f64 + 0.5))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if matches!(
                    graph_type,
                    GraphType::GroupedBarLineSymbol | GraphType::GroupedBarErrorLineSymbol
                ) {
                    line = line.markers(3.0);
                }
                ui.line(line);
            });
        }
        GraphType::GroupedLine
        | GraphType::GroupedLineSymbol
        | GraphType::GroupedHorizontalStep
        | GraphType::GroupedVerticalStep
        | GraphType::GroupedSpline
        | GraphType::GroupedHorizontalStepSymbol
        | GraphType::GroupedVerticalStepSymbol
        | GraphType::GroupedSplineSymbol
        | GraphType::GroupedLineErrorY
        | GraphType::GroupedLineErrorX
        | GraphType::GroupedLineErrorXY => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 8.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let errors = if matches!(
                    graph_type,
                    GraphType::GroupedLineErrorY | GraphType::GroupedLineErrorXY
                ) {
                    vec![vec![0.5, 0.4, 0.3, 0.4, 0.35, 0.3, 0.25]; 3]
                } else {
                    Vec::new()
                };
                let errors_x = if matches!(
                    graph_type,
                    GraphType::GroupedLineErrorX | GraphType::GroupedLineErrorXY
                ) {
                    vec![vec![0.25, 0.2, 0.15, 0.2, 0.15, 0.2, 0.1]; 3]
                } else {
                    Vec::new()
                };
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(points).name(format!("series {}", series_index + 1));
                    if matches!(
                        graph_type,
                        GraphType::GroupedLineSymbol
                            | GraphType::GroupedHorizontalStepSymbol
                            | GraphType::GroupedVerticalStepSymbol
                            | GraphType::GroupedSplineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    if matches!(
                        graph_type,
                        GraphType::GroupedHorizontalStep | GraphType::GroupedHorizontalStepSymbol
                    ) {
                        line = line.mode(LineMode::HorizontalStep);
                    }
                    if matches!(
                        graph_type,
                        GraphType::GroupedVerticalStep | GraphType::GroupedVerticalStepSymbol
                    ) {
                        line = line.mode(LineMode::VerticalStep);
                    }
                    if matches!(
                        graph_type,
                        GraphType::GroupedSpline | GraphType::GroupedSplineSymbol
                    ) {
                        line = line.mode(LineMode::Spline);
                    }
                    if let Some(error_values) = errors.get(series_index) {
                        line = line.error_y(error_values.clone());
                    }
                    if let Some(error_values) = errors_x.get(series_index) {
                        line = line.error_x(error_values.clone());
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::GroupedScatter
        | GraphType::GroupedScatterErrorY
        | GraphType::GroupedScatterErrorX
        | GraphType::GroupedScatterErrorXY
        | GraphType::GroupedScatterLine
        | GraphType::GroupedScatterErrorYLine
        | GraphType::GroupedScatterErrorXLine
        | GraphType::GroupedScatterErrorXYLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 8.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let errors_y = if matches!(
                    graph_type,
                    GraphType::GroupedScatterErrorY
                        | GraphType::GroupedScatterErrorXY
                        | GraphType::GroupedScatterErrorYLine
                        | GraphType::GroupedScatterErrorXYLine
                ) {
                    vec![vec![0.5, 0.4, 0.3, 0.4, 0.35, 0.3, 0.25]; 3]
                } else {
                    Vec::new()
                };
                let errors_x = if matches!(
                    graph_type,
                    GraphType::GroupedScatterErrorX
                        | GraphType::GroupedScatterErrorXY
                        | GraphType::GroupedScatterErrorXLine
                        | GraphType::GroupedScatterErrorXYLine
                ) {
                    vec![vec![0.25, 0.2, 0.15, 0.2, 0.15, 0.2, 0.1]; 3]
                } else {
                    Vec::new()
                };
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    let line_points = points.clone();
                    let mut points =
                        Points::new(points).name(format!("series {}", series_index + 1));
                    if let Some(error_values) = errors_y.get(series_index) {
                        points = points.error_y(error_values.clone());
                    }
                    if let Some(error_values) = errors_x.get(series_index) {
                        points = points.error_x(error_values.clone());
                    }
                    ui.points(points);
                    if matches!(
                        graph_type,
                        GraphType::GroupedScatterLine
                            | GraphType::GroupedScatterErrorYLine
                            | GraphType::GroupedScatterErrorXLine
                            | GraphType::GroupedScatterErrorXYLine
                    ) {
                        ui.line(
                            Line::new(line_points)
                                .name(format!("series {} line", series_index + 1)),
                        );
                    }
                }
            });
        }
        GraphType::FunnelChart => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 0.5, 0.0, 3.0));
                let widths = [0.9, 0.6, 0.3];
                for (position, width) in widths.into_iter().enumerate() {
                    let y_center = (3 - position) as f64 - 0.5;
                    let x0 = -width * 0.5;
                    let x1 = width * 0.5;
                    ui.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(x0, y_center - 0.4),
                            PlotPoint::new(x1, y_center - 0.4),
                            PlotPoint::new(x1, y_center + 0.4),
                            PlotPoint::new(x0, y_center + 0.4),
                        ])
                        .fill(Color32::from_rgb(79, 143, 247))
                        .stroke(None),
                    );
                }
            });
        }
        GraphType::PyramidChart => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-1.0, 1.0, 0.0, 3.0));
                let left = [0.2, 0.5, 0.8];
                let right = [0.25, 0.55, 0.9];
                for (index, (left, right)) in left.iter().zip(right.iter()).enumerate() {
                    let y_center = (3 - index) as f64 - 0.5;
                    ui.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(-*left, y_center - 0.4),
                            PlotPoint::new(0.0, y_center - 0.4),
                            PlotPoint::new(0.0, y_center + 0.4),
                            PlotPoint::new(-*left, y_center + 0.4),
                        ])
                        .fill(Color32::from_rgb(79, 143, 247))
                        .stroke(None),
                    );
                    ui.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(0.0, y_center - 0.4),
                            PlotPoint::new(*right, y_center - 0.4),
                            PlotPoint::new(*right, y_center + 0.4),
                            PlotPoint::new(0.0, y_center + 0.4),
                        ])
                        .fill(Color32::from_rgb(78, 201, 176))
                        .stroke(None),
                    );
                }
            });
        }
        GraphType::GaugeChart => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-1.1, 1.1, -0.1, 1.15));
                let arc = (0..=60)
                    .map(|index| {
                        let angle = std::f64::consts::PI * (1.0 - index as f64 / 60.0);
                        PlotPoint::new(angle.cos(), angle.sin())
                    })
                    .collect::<Vec<_>>();
                ui.line(
                    Line::new(arc)
                        .width(6.0)
                        .color(Color32::from_rgb(79, 143, 247))
                        .name("gauge arc"),
                );
                let angle = std::f64::consts::PI * 0.35;
                ui.line(
                    Line::new(vec![
                        PlotPoint::new(0.0, 0.0),
                        PlotPoint::new(angle.cos(), angle.sin()),
                    ])
                    .width(3.0)
                    .color(Color32::from_rgb(206, 145, 120))
                    .name("gauge needle"),
                );
                ui.text(Text::new(PlotPoint::new(0.0, 0.25), "0.65").size(16.0));
            });
        }
        GraphType::Streamgraph => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.0, -0.5, 4.5));
                let xs = [0.5, 1.5, 2.5, 3.5, 4.5, 5.5];
                let bands = [
                    (
                        [1.0, 2.0, 2.5, 2.0, 1.5, 1.0],
                        [0.0, 0.0, 0.5, 0.2, 0.0, 0.0],
                        Color32::from_rgb(79, 143, 247),
                    ),
                    (
                        [3.0, 3.5, 3.2, 3.8, 3.5, 3.0],
                        [1.0, 2.0, 2.5, 2.0, 1.5, 1.0],
                        Color32::from_rgb(78, 201, 176),
                    ),
                ];
                for (upper, lower, color) in bands {
                    let mut points = xs
                        .iter()
                        .zip(upper.iter())
                        .map(|(x, y)| PlotPoint::new(*x, *y))
                        .collect::<Vec<_>>();
                    points.extend(
                        xs.iter()
                            .rev()
                            .zip(lower.iter().rev())
                            .map(|(x, y)| PlotPoint::new(*x, *y)),
                    );
                    ui.polygon(Polygon::new(points).fill(color).stroke(None));
                }
            });
        }
        GraphType::MosaicPlot => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let cells = [
                    (0.0, 0.6, 0.45, 1.0, Color32::from_rgb(79, 143, 247)),
                    (0.0, 0.4, 0.0, 0.45, Color32::from_rgb(78, 201, 176)),
                    (0.6, 1.0, 0.7, 1.0, Color32::from_rgb(206, 145, 120)),
                    (0.4, 1.0, 0.0, 0.7, Color32::from_rgb(197, 134, 192)),
                ];
                for (x0, x1, y0, y1, color) in cells {
                    ui.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(x0, y0),
                            PlotPoint::new(x1, y0),
                            PlotPoint::new(x1, y1),
                            PlotPoint::new(x0, y1),
                        ])
                        .fill(color)
                        .stroke(None),
                    );
                }
            });
        }
        GraphType::GroupedRug => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
                let series = [
                    vec![1.0, 3.5, 6.0, 8.5],
                    vec![0.5, 2.0, 4.5, 7.0],
                    vec![1.5, 5.0, 7.5, 9.5],
                ];
                let colors = [
                    Color32::from_rgb(79, 143, 247),
                    Color32::from_rgb(78, 201, 176),
                    Color32::from_rgb(206, 145, 120),
                ];
                for (index, (values, color)) in series.into_iter().zip(colors).enumerate() {
                    ui.rug(
                        Rug::new(values)
                            .axis(RugAxis::Bottom)
                            .offset(index as f32 * 8.0)
                            .color(color)
                            .name(format!("series {}", index + 1)),
                    );
                }
            });
        }
        GraphType::BumpChart => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 6.0, 0.0, 4.0));
                let series = [
                    ("A", vec![1.0, 2.0, 3.0, 1.0, 2.0]),
                    ("B", vec![2.0, 1.0, 2.0, 3.0, 1.0]),
                    ("C", vec![3.0, 3.0, 1.0, 2.0, 3.0]),
                ];
                for (name, ranks) in series {
                    let points = ranks
                        .into_iter()
                        .enumerate()
                        .map(|(category, rank)| PlotPoint::new(category as f64 + 0.5, rank))
                        .collect::<Vec<_>>();
                    ui.line(Line::new(points).markers(3.0).name(name));
                }
            });
        }
        GraphType::GroupedArea
        | GraphType::GroupedAreaLine
        | GraphType::GroupedAreaLineSymbol
        | GraphType::GroupedAreaScatter
        | GraphType::GroupedAreaScatterLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 8.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    ui.area(Area::new(points.clone()).name(format!("series {}", series_index + 1)));
                    if matches!(
                        graph_type,
                        GraphType::GroupedAreaScatter | GraphType::GroupedAreaScatterLine
                    ) {
                        ui.points(
                            Points::new(points.clone())
                                .name(format!("series {} points", series_index + 1)),
                        );
                    }
                    if matches!(
                        graph_type,
                        GraphType::GroupedAreaLine
                            | GraphType::GroupedAreaLineSymbol
                            | GraphType::GroupedAreaScatterLine
                    ) {
                        let mut line =
                            Line::new(points).name(format!("series {} line", series_index + 1));
                        if graph_type == GraphType::GroupedAreaLineSymbol {
                            line = line.markers(3.0);
                        }
                        ui.line(line);
                    }
                }
            });
        }
        GraphType::StackedBarLine | GraphType::StackedBarLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -0.5, 7.5));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let totals = (0..7)
                    .map(|index| series.iter().map(|row| row[index]).sum::<f64>())
                    .collect::<Vec<_>>();
                ui.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .name("stacked bars"),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(value, index as f64))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if graph_type == GraphType::StackedBarLineSymbol {
                    line = line.markers(3.0);
                }
                ui.line(line);
            });
        }
        GraphType::GroupedBarScatter
        | GraphType::GroupedBarScatterLine
        | GraphType::GroupedBarScatterLineSymbol
        | GraphType::GroupedBarErrorScatter
        | GraphType::GroupedBarErrorScatterLine
        | GraphType::GroupedBarErrorScatterLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, -0.5, 7.5));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let width = 0.72;
                let bar_width = width / series.len() as f64;
                let points = series
                    .iter()
                    .enumerate()
                    .flat_map(|(series_index, values)| {
                        let offset = -width * 0.5 + bar_width * (series_index as f64 + 0.5);
                        values.iter().enumerate().map(move |(category, value)| {
                            PlotPoint::new(*value, category as f64 + 0.5 + offset)
                        })
                    })
                    .collect::<Vec<_>>();
                let totals = (0..7)
                    .map(|index| series.iter().map(|values| values[index]).sum::<f64>())
                    .collect::<Vec<_>>();
                let mut chart = GroupedBarChart::new(series)
                    .horizontal(true)
                    .name("grouped bars");
                if matches!(
                    graph_type,
                    GraphType::GroupedBarErrorScatter
                        | GraphType::GroupedBarErrorScatterLine
                        | GraphType::GroupedBarErrorScatterLineSymbol
                ) {
                    chart = chart.errors(vec![vec![0.5, 0.4, 0.3, 0.4, 0.35]; 3]);
                }
                ui.grouped_bar_chart(chart);
                ui.points(Points::new(points).name("points"));
                if matches!(
                    graph_type,
                    GraphType::GroupedBarScatterLine
                        | GraphType::GroupedBarScatterLineSymbol
                        | GraphType::GroupedBarErrorScatterLine
                        | GraphType::GroupedBarErrorScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(value, index as f64 + 0.5))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if matches!(
                        graph_type,
                        GraphType::GroupedBarScatterLineSymbol
                            | GraphType::GroupedBarErrorScatterLineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::StackedBarScatter
        | GraphType::StackedBarScatterLine
        | GraphType::StackedBarScatterLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -0.5, 7.5));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let mut points = Vec::new();
                let mut totals = vec![0.0_f64; 7];
                for category in 0..7 {
                    let mut total = 0.0;
                    for values in &series {
                        total += values[category];
                        points.push(PlotPoint::new(total, category as f64));
                    }
                    totals[category] = total;
                }
                ui.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .name("stacked bars"),
                );
                ui.points(Points::new(points).name("points"));
                if matches!(
                    graph_type,
                    GraphType::StackedBarScatterLine | GraphType::StackedBarScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(category, total)| PlotPoint::new(total, category as f64 + 0.5))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if graph_type == GraphType::StackedBarScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::GroupedColumnScatter
        | GraphType::GroupedColumnScatterLine
        | GraphType::GroupedColumnScatterLineSymbol
        | GraphType::GroupedColumnErrorScatter
        | GraphType::GroupedColumnErrorScatterLine
        | GraphType::GroupedColumnErrorScatterLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 8.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let width = 0.72;
                let bar_width = width / series.len() as f64;
                let points = series
                    .iter()
                    .enumerate()
                    .flat_map(|(series_index, values)| {
                        let offset = -width * 0.5 + bar_width * (series_index as f64 + 0.5);
                        values.iter().enumerate().map(move |(category, value)| {
                            PlotPoint::new(category as f64 + 0.5 + offset, *value)
                        })
                    })
                    .collect::<Vec<_>>();
                let totals = (0..7)
                    .map(|index| series.iter().map(|values| values[index]).sum::<f64>())
                    .collect::<Vec<_>>();
                let mut chart = GroupedBarChart::new(series).name("grouped columns");
                if matches!(
                    graph_type,
                    GraphType::GroupedColumnErrorScatter
                        | GraphType::GroupedColumnErrorScatterLine
                        | GraphType::GroupedColumnErrorScatterLineSymbol
                ) {
                    chart = chart.errors(vec![vec![0.5, 0.4, 0.3, 0.4, 0.35]; 3]);
                }
                ui.grouped_bar_chart(chart);
                ui.points(Points::new(points).name("points"));
                if matches!(
                    graph_type,
                    GraphType::GroupedColumnScatterLine
                        | GraphType::GroupedColumnScatterLineSymbol
                        | GraphType::GroupedColumnErrorScatterLine
                        | GraphType::GroupedColumnErrorScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(index as f64, value))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if matches!(
                        graph_type,
                        GraphType::GroupedColumnScatterLineSymbol
                            | GraphType::GroupedColumnErrorScatterLineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::StackedColumnScatter
        | GraphType::StackedColumnScatterLine
        | GraphType::StackedColumnScatterLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 12.0));
                let series = (0..3)
                    .map(|row| {
                        (0..7)
                            .map(|column| {
                                1.0 + ((column as f64 + row as f64) * 0.7).sin().abs() * 2.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let categories = 7;
                let mut points = Vec::new();
                let mut totals = vec![0.0_f64; categories];
                for category in 0..categories {
                    let mut top = 0.0;
                    for values in &series {
                        let value = values[category];
                        top += value;
                        points.push(PlotPoint::new(category as f64, top));
                    }
                    totals[category] = top;
                }
                ui.stacked_bar_chart(StackedBarChart::new(series).name("stacked columns"));
                ui.points(Points::new(points).name("points"));
                if matches!(
                    graph_type,
                    GraphType::StackedColumnScatterLine | GraphType::StackedColumnScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(category, total)| PlotPoint::new(category as f64, total))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if graph_type == GraphType::StackedColumnScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::DoubleY => {
            plot = plot.build(|ui| {
                let x = (0..30)
                    .map(|index| index as f64 / 30.0 * 8.0)
                    .collect::<Vec<_>>();
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 100.0));
                let primary = x
                    .iter()
                    .map(|x| PlotPoint::new(*x, 50.0 + (x * 1.1).sin() * 30.0))
                    .collect::<Vec<_>>();
                ui.line(Line::new(primary).name("left Y"));
                let secondary = x
                    .iter()
                    .map(|x| PlotPoint::new(*x, 40.0 + (x * 2.2).cos() * 25.0))
                    .collect::<Vec<_>>();
                ui.overlay(
                    Plot::new("double-y-overlay")
                        .axes(false)
                        .background(false)
                        .build(|ui| {
                            ui.line(Line::new(secondary).name("right Y"));
                            ui.item(RightAxis::new());
                        }),
                );
            });
        }
        GraphType::Bar | GraphType::BarError | GraphType::BarLine | GraphType::BarLineSymbol => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 8.0));
                let bars = (0..7).map(|index| {
                    Bar::new(
                        index as f64 + 0.5,
                        3.0 + (index as f64 * 0.8).sin() * 2.0,
                        0.62,
                    )
                });
                let mut chart = BarChart::new(bars).horizontal(true).name("horizontal bars");
                if graph_type == GraphType::BarError {
                    let errors: Arc<[f64]> =
                        (0..7).map(|index| 0.2 + (index % 3) as f64 * 0.1).collect();
                    chart = chart.error_y(errors);
                }
                ui.bar_chart(chart);
                if matches!(graph_type, GraphType::BarLine | GraphType::BarLineSymbol) {
                    let line = (0..7)
                        .map(|index| {
                            PlotPoint::new(
                                4.0 + (index as f64 * 0.7).cos() * 2.0,
                                index as f64 + 0.5,
                            )
                        })
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if graph_type == GraphType::BarLineSymbol {
                        line = line.markers(3.0);
                    }
                    ui.line(line);
                }
            });
        }
        GraphType::StackedColumn => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 12.0));
                let series = vec![
                    (0..8).map(|index| 1.0 + (index % 4) as f64 * 0.4).collect(),
                    (0..8).map(|index| 1.5 + (index % 3) as f64 * 0.5).collect(),
                    (0..8).map(|index| 0.8 + (index % 5) as f64 * 0.3).collect(),
                ];
                ui.stacked_bar_chart(StackedBarChart::new(series).width(0.62).name("stacked"));
            });
        }
        GraphType::StackedBar => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -0.5, 7.5));
                let series = vec![
                    (0..8).map(|index| 1.0 + (index % 4) as f64 * 0.4).collect(),
                    (0..8).map(|index| 1.5 + (index % 3) as f64 * 0.5).collect(),
                    (0..8).map(|index| 0.8 + (index % 5) as f64 * 0.3).collect(),
                ];
                ui.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .width(0.62)
                        .name("stacked bars"),
                );
            });
        }
        GraphType::StackedBar100 => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 100.0, -0.5, 7.5));
                let raw = [
                    (0..8)
                        .map(|index| 1.0 + (index % 4) as f64 * 0.4)
                        .collect::<Vec<_>>(),
                    (0..8)
                        .map(|index| 1.5 + (index % 3) as f64 * 0.5)
                        .collect::<Vec<_>>(),
                    (0..8)
                        .map(|index| 0.8 + (index % 5) as f64 * 0.3)
                        .collect::<Vec<_>>(),
                ];
                let series = (0..raw.len())
                    .map(|series_index| {
                        (0..8)
                            .map(|category| {
                                let total = raw
                                    .iter()
                                    .map(|series| series.get(category).copied().unwrap_or(0.0))
                                    .sum::<f64>();
                                let value = raw[series_index].get(category).copied().unwrap_or(0.0);
                                if total > 0.0 {
                                    value / total * 100.0
                                } else {
                                    0.0
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                ui.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .width(0.62)
                        .name("stacked bars 100%"),
                );
            });
        }
        GraphType::GroupedColumn | GraphType::GroupedColumnError => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 7.0, 0.0, 10.0));
                let series = vec![
                    vec![2.0, 4.0, 3.0, 5.0, 4.5],
                    vec![3.0, 2.5, 4.0, 3.5, 2.0],
                    vec![1.5, 3.5, 2.5, 2.0, 4.0],
                ];
                let mut chart = GroupedBarChart::new(series).name("grouped columns");
                if graph_type == GraphType::GroupedColumnError {
                    chart = chart.errors(vec![vec![0.5, 0.4, 0.3, 0.4, 0.35]; 3]);
                }
                ui.grouped_bar_chart(chart);
            });
        }
        GraphType::GroupedBar | GraphType::GroupedBarError => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 7.0));
                let series = vec![
                    vec![2.0, 4.0, 3.0, 5.0, 4.5],
                    vec![3.0, 2.5, 4.0, 3.5, 2.0],
                    vec![1.5, 3.5, 2.5, 2.0, 4.0],
                ];
                let mut chart = GroupedBarChart::new(series)
                    .horizontal(true)
                    .name("grouped bars");
                if graph_type == GraphType::GroupedBarError {
                    chart = chart.errors(vec![vec![0.5, 0.4, 0.3, 0.4, 0.35]; 3]);
                }
                ui.grouped_bar_chart(chart);
            });
        }
        GraphType::StackedColumn100 => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.5, 7.5, 0.0, 100.0));
                let first = (0..8)
                    .map(|index| 20.0 + (index % 4) as f64 * 5.0)
                    .collect::<Vec<_>>();
                let second = (0..8)
                    .map(|index| 30.0 + (index % 3) as f64 * 5.0)
                    .collect::<Vec<_>>();
                let third = (0..8)
                    .map(|index| 100.0 - first[index] - second[index])
                    .collect::<Vec<_>>();
                let series = vec![first, second, third];
                ui.stacked_bar_chart(StackedBarChart::new(series).width(0.62).name("100% stack"));
            });
        }
        GraphType::StackedArea => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 7.0, 0.0, 12.0));
                let series = vec![
                    (0..8).map(|index| 1.0 + (index % 4) as f64 * 0.4).collect(),
                    (0..8).map(|index| 1.5 + (index % 3) as f64 * 0.5).collect(),
                    (0..8).map(|index| 0.8 + (index % 5) as f64 * 0.3).collect(),
                ];
                ui.stacked_area(StackedArea::new(series).name("stacked area"));
            });
        }
        GraphType::StackedArea100 => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 7.0, 0.0, 100.0));
                let first = (0..8)
                    .map(|index| 20.0 + (index % 4) as f64 * 5.0)
                    .collect::<Vec<_>>();
                let second = (0..8)
                    .map(|index| 30.0 + (index % 3) as f64 * 5.0)
                    .collect::<Vec<_>>();
                let third = (0..8)
                    .map(|index| 100.0 - first[index] - second[index])
                    .collect::<Vec<_>>();
                let series = vec![first, second, third];
                ui.stacked_area(StackedArea::new(series).name("100% stacked area"));
            });
        }
        GraphType::Pie => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.pie(
                    Pie::new([18.0, 12.0, 25.0, 15.0, 30.0])
                        .labels(["18", "12", "25", "15", "30"].map(str::to_owned))
                        .name("pie"),
                );
            });
        }
        GraphType::Pie3D => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.pie3d(
                    Pie3D::new([18.0, 12.0, 25.0, 15.0, 30.0])
                        .depth(0.35)
                        .name("3D pie"),
                );
            });
        }
        GraphType::Donut3D => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.pie3d(
                    Pie3D::new([18.0, 12.0, 25.0, 15.0, 30.0])
                        .inner_radius(0.5)
                        .depth(0.35)
                        .name("3D doughnut"),
                );
            });
        }
        GraphType::Doughnut => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.pie(
                    Pie::new([18.0, 12.0, 25.0, 15.0, 30.0])
                        .labels(["18", "12", "25", "15", "30"].map(str::to_owned))
                        .inner_radius(0.55)
                        .name("doughnut"),
                );
            });
        }
        GraphType::Histogram
        | GraphType::HistogramBox
        | GraphType::HistogramBoxMean
        | GraphType::HistogramBoxOutliers
        | GraphType::HistogramBoxMeanOutliers
        | GraphType::HistogramBoxViolin
        | GraphType::HistogramBoxMeanViolin
        | GraphType::HistogramBoxViolinOutliers
        | GraphType::HistogramBoxMeanViolinOutliers
        | GraphType::HistogramBoxScatter
        | GraphType::HistogramBoxMeanScatter
        | GraphType::HistogramBoxScatterOutliers
        | GraphType::HistogramBoxMeanScatterOutliers
        | GraphType::HistogramBoxViolinScatter
        | GraphType::HistogramBoxMeanViolinScatter
        | GraphType::HistogramBoxViolinScatterOutliers
        | GraphType::HistogramBoxMeanViolinScatterOutliers => {
            plot = plot.build(|ui| {
                let values = histogram_values();
                ui.histogram(Histogram::new(values.clone()).bins(16).name("histogram"));
                ui.set_bounds(PlotBounds::new(-2.5, 2.5, 0.0, 50.0));
                if matches!(
                    graph_type,
                    GraphType::HistogramBox
                        | GraphType::HistogramBoxMean
                        | GraphType::HistogramBoxOutliers
                        | GraphType::HistogramBoxMeanOutliers
                        | GraphType::HistogramBoxViolin
                        | GraphType::HistogramBoxMeanViolin
                        | GraphType::HistogramBoxViolinOutliers
                        | GraphType::HistogramBoxMeanViolinOutliers
                        | GraphType::HistogramBoxScatter
                        | GraphType::HistogramBoxMeanScatter
                        | GraphType::HistogramBoxScatterOutliers
                        | GraphType::HistogramBoxMeanScatterOutliers
                        | GraphType::HistogramBoxViolinScatter
                        | GraphType::HistogramBoxMeanViolinScatter
                        | GraphType::HistogramBoxViolinScatterOutliers
                        | GraphType::HistogramBoxMeanViolinScatterOutliers
                ) {
                    let mut sorted = values.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let len = sorted.len();
                    let mut box_plot = BoxPlot::new([BoxElem::new(
                        0.0,
                        sorted[0],
                        sorted[len / 4],
                        sorted[len / 2],
                        sorted[len * 3 / 4],
                        sorted[len - 1],
                        0.6,
                    )])
                    .name("box");
                    if matches!(
                        graph_type,
                        GraphType::HistogramBoxMean
                            | GraphType::HistogramBoxMeanOutliers
                            | GraphType::HistogramBoxMeanViolin
                            | GraphType::HistogramBoxMeanViolinOutliers
                            | GraphType::HistogramBoxMeanScatter
                            | GraphType::HistogramBoxMeanScatterOutliers
                            | GraphType::HistogramBoxMeanViolinScatter
                            | GraphType::HistogramBoxMeanViolinScatterOutliers
                    ) {
                        box_plot =
                            box_plot.means([values.iter().sum::<f64>() / values.len() as f64]);
                    }
                    if matches!(
                        graph_type,
                        GraphType::HistogramBoxOutliers
                            | GraphType::HistogramBoxMeanOutliers
                            | GraphType::HistogramBoxViolinOutliers
                            | GraphType::HistogramBoxMeanViolinOutliers
                            | GraphType::HistogramBoxScatterOutliers
                            | GraphType::HistogramBoxMeanScatterOutliers
                            | GraphType::HistogramBoxViolinScatterOutliers
                            | GraphType::HistogramBoxMeanViolinScatterOutliers
                    ) {
                        let q1 = sorted[len / 4];
                        let q3 = sorted[len * 3 / 4];
                        let iqr = q3 - q1;
                        let outliers = values
                            .iter()
                            .copied()
                            .filter(|value| *value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            .collect::<Vec<_>>();
                        box_plot = box_plot.outliers([outliers]);
                    }
                    ui.item_on_right(box_plot);
                    if matches!(
                        graph_type,
                        GraphType::HistogramBoxViolin
                            | GraphType::HistogramBoxMeanViolin
                            | GraphType::HistogramBoxViolinOutliers
                            | GraphType::HistogramBoxMeanViolinOutliers
                            | GraphType::HistogramBoxViolinScatter
                            | GraphType::HistogramBoxMeanViolinScatter
                            | GraphType::HistogramBoxViolinScatterOutliers
                            | GraphType::HistogramBoxMeanViolinScatterOutliers
                    ) {
                        ui.item_on_right(
                            Violin::new(values.to_vec())
                                .at(0.0)
                                .width(0.5)
                                .name("violin"),
                        );
                    }
                    if matches!(
                        graph_type,
                        GraphType::HistogramBoxScatter
                            | GraphType::HistogramBoxMeanScatter
                            | GraphType::HistogramBoxScatterOutliers
                            | GraphType::HistogramBoxMeanScatterOutliers
                            | GraphType::HistogramBoxViolinScatter
                            | GraphType::HistogramBoxMeanViolinScatter
                            | GraphType::HistogramBoxViolinScatterOutliers
                            | GraphType::HistogramBoxMeanViolinScatterOutliers
                    ) {
                        let points = values
                            .iter()
                            .map(|value| PlotPoint::new(0.0, *value))
                            .collect::<Vec<_>>();
                        ui.item_on_right(Points::new(points).name("scatter"));
                    }
                }
            });
        }
        GraphType::GroupedHistogram => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 20.0, 0.0, 18.0));
                let groups = (0..3)
                    .map(|group| {
                        (0..80)
                            .map(|index| {
                                let x = index as f64 * 0.37 + group as f64 * 0.9;
                                x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let min = groups
                    .iter()
                    .flatten()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                let max = groups
                    .iter()
                    .flatten()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max);
                let bins = 20;
                let range = (max - min).max(1e-12);
                let bin_width = range / bins as f64;
                let bar_width = 0.8 / groups.len() as f64;
                let mut bars = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let mut counts = vec![0_usize; bins];
                    for value in values {
                        let index = (((value - min) / bin_width).floor() as isize)
                            .clamp(0, bins as isize - 1)
                            as usize;
                        counts[index] += 1;
                    }
                    let offset =
                        (group_index as f64 - (groups.len() as f64 - 1.0) / 2.0) * bar_width;
                    for (bin, count) in counts.into_iter().enumerate() {
                        if count > 0 {
                            bars.push(Bar::new(bin as f64 + 0.5 + offset, count as f64, bar_width));
                        }
                    }
                }
                ui.bar_chart(BarChart::new(bars).name("grouped histogram"));
            });
        }
        GraphType::HistogramDistribution => {
            plot = plot.build(|ui| {
                let values = histogram_values();
                ui.set_bounds(PlotBounds::new(-2.5, 2.5, 0.0, 50.0));
                ui.histogram_distribution(
                    HistogramDistribution::new(values)
                        .bins(16)
                        .name("histogram + distribution"),
                );
            });
        }
        GraphType::StackedHistogram | GraphType::StackedHistogram100 => {
            plot = plot.build(|ui| {
                let max_y = if graph_type == GraphType::StackedHistogram100 {
                    100.0
                } else {
                    40.0
                };
                ui.set_bounds(PlotBounds::new(-2.5, 2.5, 0.0, max_y));
                let series = (0..3)
                    .map(|offset| {
                        (0..120)
                            .map(|index| {
                                ((index as f64 + offset as f64 * 37.0) * 0.173).sin()
                                    + offset as f64 * 0.25
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let histogram = StackedHistogram::new(series)
                    .bins(18)
                    .mode(if graph_type == GraphType::StackedHistogram100 {
                        StackedHistogramMode::Percent
                    } else {
                        StackedHistogramMode::Count
                    })
                    .name("stacked histogram");
                ui.stacked_histogram(histogram);
            });
        }
        GraphType::StackedHeatmap3D | GraphType::StackedSurface3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let layers = (0..3)
                    .map(|layer| {
                        Matrix::new(
                            (0..10)
                                .map(|row| {
                                    (0..10)
                                        .map(|column| {
                                            ((row as f64 * 0.5).sin()
                                                + (column as f64 * 0.4).cos()
                                                + layer as f64 * 0.5)
                                                * 1.5
                                        })
                                        .collect()
                                })
                                .collect(),
                        )
                    })
                    .collect::<Vec<_>>();
                let mut heatmap = StackedHeatmap3D::new(layers).name("3D stacked heatmap");
                if graph_type == GraphType::StackedSurface3D {
                    heatmap = heatmap.surface(true);
                }
                ui.stacked_heatmap3d(heatmap);
            });
        }
        GraphType::Function3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.function3d(
                    Function3D::new(|x, y| x.sin() * y.cos())
                        .ranges(-3.0, 3.0, -3.0, 3.0)
                        .resolution(40)
                        .name("3D function"),
                );
            });
        }
        GraphType::Parametric3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.parametric3d(
                    Parametric3D::new(|u, v| {
                        let radius = 1.0 + 0.35 * (3.0 * v).cos();
                        (radius * u.cos(), radius * u.sin(), 0.35 * (3.0 * v).sin())
                    })
                    .resolution(40)
                    .name("3D parametric function"),
                );
            });
        }
        GraphType::Histogram3D => {
            plot = plot.axes(false).build(|ui| {
                let bins = 8usize;
                let z = (0..bins)
                    .map(|row| {
                        (0..bins)
                            .map(|column| {
                                (((row as f64 - 3.5).powi(2) + (column as f64 - 3.5).powi(2))
                                    .sqrt())
                                .sin()
                                .abs()
                                    * 4.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                ui.bars3d(Bars3D::new(Matrix::new(z)).name("3D histogram"));
            });
        }
        GraphType::ErrorBand => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let upper = line_points(0.0, 10.0, 140, 1.2, 0.2);
                let lower = line_points(0.0, 10.0, 140, 0.8, 0.2);
                ui.filled_area(
                    FilledArea::new(upper, lower)
                        .fill(Color32::from_rgba_unmultiplied(79, 143, 247, 80))
                        .name("error band"),
                );
            });
        }
        GraphType::Violin => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-0.8, 0.8, -2.5, 2.5));
                let values = (0..300)
                    .map(|index| {
                        let t = index as f64 / 300.0;
                        (t * std::f64::consts::TAU * 3.0).sin() * 1.5
                    })
                    .collect::<Vec<_>>();
                ui.violin(Violin::new(values).at(0.0).width(0.6).name("violin"));
            });
        }
        GraphType::GroupedViolin | GraphType::GroupedViolinScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-1.0, 3.0, -2.5, 2.5));
                let groups = (0..3)
                    .map(|group| {
                        (0..80)
                            .map(|index| {
                                let x = index as f64 * 0.37 + group as f64 * 0.9;
                                x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let mut all_points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    ui.violin(
                        Violin::new(values.clone())
                            .at(x)
                            .width(0.6)
                            .name(format!("violin {group_index}")),
                    );
                    if graph_type == GraphType::GroupedViolinScatter {
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                            all_points.push(PlotPoint::new(x + jitter, value));
                        }
                    }
                }
                if graph_type == GraphType::GroupedViolinScatter {
                    ui.points(Points::new(all_points).name("points"));
                }
            });
        }
        GraphType::Beeswarm => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 7.0, -2.5, 2.5));
                let mut points = Vec::new();
                for group in 1..=6 {
                    for sample in 0..25 {
                        let y = ((group * 7 + sample) as f64 * 0.37).sin() * 1.4;
                        let jitter = ((sample as f64 * 1.7).sin()) * 0.22;
                        points.push(PlotPoint::new(group as f64 + jitter, y));
                    }
                }
                ui.points(Points::new(points).name("beeswarm"));
            });
        }
        GraphType::GroupedBeeswarm => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-1.0, 3.0, -2.5, 2.5));
                let mut points = Vec::new();
                for group in 0..3 {
                    for sample in 0..80 {
                        let x = sample as f64 * 0.37 + group as f64 * 0.9;
                        let y = x.sin() * 1.1 + ((sample % 7) as f64 - 3.0) * 0.12;
                        let jitter = ((sample * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        points.push(PlotPoint::new(group as f64 + jitter, y));
                    }
                }
                ui.points(Points::new(points).name("grouped beeswarm"));
            });
        }
        GraphType::Cdf => {
            plot = plot.build(|ui| {
                let mut values = vec![
                    -2.1, -1.4, -0.8, -0.5, -0.2, 0.0, 0.1, 0.3, 0.5, 0.8, 1.2, 1.7, 2.4,
                ];
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let count = values.len() as f64;
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(*value, (index + 1) as f64 / count))
                    .collect::<Vec<_>>();
                ui.set_bounds(PlotBounds::new(-2.5, 2.5, 0.0, 1.0));
                ui.line(Line::new(points).name("CDF"));
            });
        }
        GraphType::GroupedCdf => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-2.5, 2.5, 0.0, 1.0));
                for group in 0..3 {
                    let mut values = (0..60)
                        .map(|index| {
                            let x = index as f64 * 0.37 + group as f64 * 0.9;
                            x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                        })
                        .collect::<Vec<_>>();
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let count = values.len() as f64;
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(*value, (index + 1) as f64 / count))
                        .collect::<Vec<_>>();
                    ui.line(Line::new(points).name(format!("cdf {group}")));
                }
            });
        }
        GraphType::SymmetryPlot => {
            plot = plot.build(|ui| {
                let mut values = vec![
                    -3.0, -2.5, -1.8, -1.2, -0.9, -0.5, -0.2, 0.1, 0.4, 0.8, 1.1, 1.6, 2.2, 2.9,
                    3.5,
                ];
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let median = values[values.len() / 2];
                let half = values.len() / 2;
                let points = (0..half)
                    .map(|index| {
                        let lower = median - values[index];
                        let upper = values[values.len() - 1 - index] - median;
                        PlotPoint::new(upper, lower)
                    })
                    .collect::<Vec<_>>();
                let max = points
                    .iter()
                    .map(|point| point.x.max(point.y))
                    .fold(0.0_f64, f64::max)
                    .max(1e-12);
                ui.set_bounds(PlotBounds::new(0.0, max * 1.05, 0.0, max * 1.05));
                ui.line(
                    Line::new(vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(max, max)])
                        .name("symmetry reference"),
                );
                ui.points(Points::new(points).name("symmetry"));
            });
        }
        GraphType::GroupedSymmetryPlot => {
            plot = plot.build(|ui| {
                let groups = (0..3)
                    .map(|group| {
                        let mut values = (0..80)
                            .map(|index| {
                                let x = index as f64 * 0.37 + group as f64 * 0.9;
                                x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                            })
                            .collect::<Vec<_>>();
                        values
                            .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                        values
                    })
                    .collect::<Vec<_>>();
                let mut max = 0.0_f64;
                let mut series = Vec::new();
                for values in &groups {
                    let median = if values.len() % 2 == 0 {
                        (values[values.len() / 2 - 1] + values[values.len() / 2]) / 2.0
                    } else {
                        values[values.len() / 2]
                    };
                    let half = values.len() / 2;
                    let points = (0..half)
                        .map(|index| {
                            let lower = median - values[index];
                            let upper = values[values.len() - 1 - index] - median;
                            PlotPoint::new(upper, lower)
                        })
                        .collect::<Vec<_>>();
                    max = points
                        .iter()
                        .map(|point| point.x.max(point.y))
                        .fold(max, f64::max);
                    series.push(points);
                }
                let max = max.max(1e-12);
                ui.set_bounds(PlotBounds::new(0.0, max * 1.05, 0.0, max * 1.05));
                ui.line(
                    Line::new(vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(max, max)])
                        .name("symmetry reference"),
                );
                for (group_index, points) in series.into_iter().enumerate() {
                    ui.points(Points::new(points).name(format!("symmetry {group_index}")));
                }
            });
        }
        GraphType::Treemap => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.treemap(
                    Treemap::new([40.0, 30.0, 20.0, 10.0, 6.0, 4.0])
                        .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                        .name("treemap"),
                );
            });
        }
        GraphType::Sunburst => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.sunburst(
                    Sunburst::new([40.0, 30.0, 20.0, 10.0, 6.0, 4.0])
                        .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                        .name("sunburst"),
                );
            });
        }
        GraphType::Sankey => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.sankey(
                    Sankey::new([
                        (0, 3, 4.0),
                        (0, 4, 3.0),
                        (1, 4, 5.0),
                        (2, 5, 2.0),
                        (2, 3, 2.0),
                    ])
                    .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                    .name("sankey"),
                );
            });
        }
        GraphType::KiteDiagram => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 6.0));
                let x = (0..10).map(|index| index as f64 + 0.5).collect::<Vec<_>>();
                let series = (0..6)
                    .map(|row| {
                        (0..10)
                            .map(|column| {
                                ((column as f64 * 0.6 + row as f64).sin()).abs() * 0.8 + 0.1
                            })
                            .collect()
                    })
                    .collect::<Vec<_>>();
                ui.kite_diagram(
                    KiteDiagram::new(series)
                        .x(x)
                        .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                        .name("kite diagram"),
                );
            });
        }
        GraphType::Network => {
            plot = plot.axes(false).build(|ui| {
                let nodes = ["A", "B", "C", "D", "E", "F"].map(|label| NetworkNode {
                    label: label.to_owned(),
                });
                let edges = [
                    NetworkEdge {
                        from: 0,
                        to: 1,
                        weight: 2.0,
                    },
                    NetworkEdge {
                        from: 0,
                        to: 2,
                        weight: 1.0,
                    },
                    NetworkEdge {
                        from: 1,
                        to: 3,
                        weight: 3.0,
                    },
                    NetworkEdge {
                        from: 2,
                        to: 4,
                        weight: 2.0,
                    },
                    NetworkEdge {
                        from: 3,
                        to: 5,
                        weight: 1.0,
                    },
                    NetworkEdge {
                        from: 4,
                        to: 5,
                        weight: 2.0,
                    },
                ];
                ui.network(Network::new(nodes, edges).name("network"));
            });
        }
        GraphType::Chord => {
            plot = plot.axes(false).build(|ui| {
                ui.chord(
                    Chord::new(
                        ["A", "B", "C", "D", "E", "F"].map(str::to_owned),
                        [
                            (0, 1, 2.0),
                            (0, 2, 1.0),
                            (1, 3, 3.0),
                            (2, 4, 2.0),
                            (3, 5, 1.0),
                            (4, 5, 2.0),
                        ],
                    )
                    .name("chord"),
                );
            });
        }
        GraphType::Stiff => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(-4.0, 4.0, 0.0, 5.0));
                ui.stiff(
                    Stiff::new(vec![
                        vec![2.0, 1.0, 3.0, 2.0, 1.0, 2.0, 3.0, 1.0],
                        vec![1.0, 2.0, 2.0, 1.0, 3.0, 1.0, 2.0, 2.0],
                        vec![3.0, 1.0, 1.0, 3.0, 2.0, 2.0, 1.0, 1.0],
                        vec![1.0, 3.0, 2.0, 2.0, 1.0, 3.0, 2.0, 3.0],
                        vec![2.0, 2.0, 3.0, 1.0, 2.0, 1.0, 1.0, 2.0],
                    ])
                    .labels(["S1", "S2", "S3", "S4", "S5"].map(str::to_owned))
                    .name("stiff"),
                );
            });
        }
        GraphType::ClusterPlot => {
            plot = plot.build(|ui| {
                let mut points = Vec::new();
                let mut groups = Vec::new();
                for group in 0..3 {
                    for index in 0..18 {
                        let angle = index as f64 / 18.0 * std::f64::consts::TAU;
                        let radius = 0.5 + (index as f64 * 1.7).sin().abs() * 0.7;
                        points.push(PlotPoint::new(
                            group as f64 * 3.0 + radius * angle.cos(),
                            group as f64 + radius * angle.sin(),
                        ));
                        groups.push(group);
                    }
                }
                ui.cluster_plot(
                    ClusterPlot::new(points, groups)
                        .labels(["A", "B", "C"].map(str::to_owned))
                        .name("clusters"),
                );
            });
        }
        GraphType::Piper => {
            plot = plot.axes(false).build(|ui| {
                ui.piper(
                    Piper::new(vec![
                        vec![4.0, 2.0, 1.0, 5.0, 2.0, 1.0],
                        vec![2.0, 3.0, 2.0, 3.0, 3.0, 2.0],
                        vec![1.0, 2.0, 4.0, 1.0, 2.0, 5.0],
                    ])
                    .name("piper"),
                );
            });
        }
        GraphType::SmithChart => {
            plot = plot.axes(false).build(|ui| {
                let points = (0..30).map(|index| {
                    let resistance = 0.2 + index as f64 * 0.15;
                    let reactance = (index as f64 * 0.5).sin() * 2.0;
                    (resistance, reactance)
                });
                ui.smith_chart(SmithChart::new(points).name("smith chart"));
            });
        }
        GraphType::Durov => {
            plot = plot.axes(false).build(|ui| {
                ui.durov(
                    Durov::new(vec![
                        vec![4.0, 2.0, 1.0, 5.0, 2.0, 1.0],
                        vec![2.0, 3.0, 2.0, 3.0, 3.0, 2.0],
                        vec![1.0, 2.0, 4.0, 1.0, 2.0, 5.0],
                    ])
                    .name("durov"),
                );
            });
        }
        GraphType::Dendrogram => {
            plot = plot.axes(false).build(|ui| {
                ui.dendrogram(
                    Dendrogram::new([(0, 1, 0.4), (2, 3, 0.7), (4, 5, 1.2), (6, 7, 1.8)])
                        .labels(["A", "B", "C", "D", "E"].map(str::to_owned))
                        .name("dendrogram"),
                );
            });
        }
        GraphType::Alluvial | GraphType::ParallelSets => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let first = ["A", "A", "B", "B", "C", "C"].map(str::to_owned);
                let second = ["X", "Y", "X", "Y", "X", "Y"].map(str::to_owned);
                let third = ["P", "P", "Q", "Q", "P", "Q"].map(str::to_owned);
                ui.alluvial(
                    Alluvial::new(
                        vec![first.to_vec(), second.to_vec(), third.to_vec()],
                        [2.0, 3.0, 1.0, 4.0, 2.0, 3.0],
                    )
                    .name("alluvial"),
                );
            });
        }
        GraphType::Pareto => {
            plot = plot.build(|ui| {
                let mut values = [42.0, 31.0, 19.0, 13.0, 9.0, 7.0, 5.0, 3.0];
                values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                let max = values[0];
                let total = values.iter().sum::<f64>();
                let bars = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| Bar::new(index as f64 + 0.5, *value, 0.62));
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, max * 1.05));
                ui.bar_chart(BarChart::new(bars).name("pareto"));
                let mut cumulative = 0.0;
                let line = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        cumulative += value;
                        PlotPoint::new(index as f64 + 0.5, cumulative / total * max)
                    })
                    .collect::<Vec<_>>();
                ui.line(Line::new(line).name("cumulative"));
            });
        }
        GraphType::GroupedPareto => {
            plot = plot.build(|ui| {
                let series = (0..3)
                    .map(|group| {
                        let mut values = (0..8)
                            .map(|index| {
                                let x = index as f64 * 0.37 + group as f64 * 0.9;
                                (x.sin().abs() + 0.2) * 20.0
                            })
                            .collect::<Vec<_>>();
                        values
                            .sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                        values
                    })
                    .collect::<Vec<_>>();
                let max = series
                    .iter()
                    .flatten()
                    .copied()
                    .fold(0.0_f64, f64::max)
                    .max(1e-12);
                let max_len = series.iter().map(Vec::len).max().unwrap_or(1);
                let bar_width = 0.8 / series.len() as f64;
                let mut bars = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let total = values.iter().sum::<f64>().max(1e-12);
                    let offset =
                        (series_index as f64 - (series.len() as f64 - 1.0) / 2.0) * bar_width;
                    let mut cumulative = 0.0;
                    let mut line = Vec::new();
                    for (index, value) in values.iter().copied().enumerate() {
                        let x = index as f64 + 0.5 + offset;
                        bars.push(Bar::new(x, value, bar_width));
                        cumulative += value;
                        line.push(PlotPoint::new(x, cumulative / total * max));
                    }
                    ui.line(Line::new(line).name(format!("cumulative {series_index}")));
                }
                ui.set_bounds(PlotBounds::new(0.0, max_len as f64, 0.0, max * 1.05));
                ui.bar_chart(BarChart::new(bars).name("grouped pareto"));
            });
        }
        GraphType::QQPlot => {
            plot = plot.build(|ui| {
                let values = (0..120)
                    .map(|index| {
                        let t = (index as f64 + 0.5) / 120.0;
                        let a = (t * std::f64::consts::TAU).sin();
                        let b = (t * 12.56 + 1.0).cos();
                        a * 1.4 + b * 0.7
                    })
                    .collect::<Vec<_>>();
                ui.qq_plot(QQPlot::new(values).name("normal Q-Q"));
            });
        }
        GraphType::KaplanMeier
        | GraphType::KaplanMeierCensored
        | GraphType::KaplanMeierConfidence
        | GraphType::KaplanMeierConfidenceCensored => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 1.05));
                let points = vec![
                    PlotPoint::new(0.0, 1.0),
                    PlotPoint::new(1.0, 0.875),
                    PlotPoint::new(2.0, 0.75),
                    PlotPoint::new(4.0, 0.6),
                    PlotPoint::new(5.0, 0.45),
                    PlotPoint::new(7.0, 0.225),
                ];
                ui.line(
                    Line::new(points)
                        .mode(LineMode::HorizontalStep)
                        .name("survival"),
                );
                if matches!(
                    graph_type,
                    GraphType::KaplanMeierCensored | GraphType::KaplanMeierConfidenceCensored
                ) {
                    ui.points(
                        Points::new(vec![
                            PlotPoint::new(3.0, 0.75),
                            PlotPoint::new(6.0, 0.45),
                            PlotPoint::new(8.0, 0.225),
                        ])
                        .name("censored"),
                    );
                }
                if matches!(
                    graph_type,
                    GraphType::KaplanMeierConfidence | GraphType::KaplanMeierConfidenceCensored
                ) {
                    ui.line(
                        Line::new(vec![
                            PlotPoint::new(0.0, 1.0),
                            PlotPoint::new(1.0, 0.7),
                            PlotPoint::new(2.0, 0.5),
                            PlotPoint::new(4.0, 0.3),
                            PlotPoint::new(5.0, 0.1),
                            PlotPoint::new(7.0, 0.0),
                        ])
                        .mode(LineMode::HorizontalStep)
                        .name("lower"),
                    );
                    ui.line(
                        Line::new(vec![
                            PlotPoint::new(0.0, 1.0),
                            PlotPoint::new(1.0, 1.0),
                            PlotPoint::new(2.0, 1.0),
                            PlotPoint::new(4.0, 0.95),
                            PlotPoint::new(5.0, 0.8),
                            PlotPoint::new(7.0, 0.55),
                        ])
                        .mode(LineMode::HorizontalStep)
                        .name("upper"),
                    );
                }
            });
        }
        GraphType::KaplanMeierGrouped
        | GraphType::KaplanMeierGroupedCensored
        | GraphType::KaplanMeierGroupedConfidence
        | GraphType::KaplanMeierGroupedConfidenceCensored => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 1.05));
                ui.line(
                    Line::new(vec![
                        PlotPoint::new(0.0, 1.0),
                        PlotPoint::new(1.0, 0.875),
                        PlotPoint::new(2.0, 0.75),
                        PlotPoint::new(4.0, 0.6),
                        PlotPoint::new(5.0, 0.45),
                        PlotPoint::new(7.0, 0.225),
                    ])
                    .mode(LineMode::HorizontalStep)
                    .name("A"),
                );
                ui.line(
                    Line::new(vec![
                        PlotPoint::new(0.0, 1.0),
                        PlotPoint::new(1.0, 0.9),
                        PlotPoint::new(3.0, 0.8),
                        PlotPoint::new(6.0, 0.6),
                    ])
                    .mode(LineMode::HorizontalStep)
                    .name("B"),
                );
                if matches!(
                    graph_type,
                    GraphType::KaplanMeierGroupedCensored
                        | GraphType::KaplanMeierGroupedConfidenceCensored
                ) {
                    ui.points(
                        Points::new(vec![
                            PlotPoint::new(3.0, 0.75),
                            PlotPoint::new(6.0, 0.45),
                            PlotPoint::new(8.0, 0.225),
                        ])
                        .name("censored A"),
                    );
                    ui.points(
                        Points::new(vec![
                            PlotPoint::new(2.0, 0.9),
                            PlotPoint::new(4.0, 0.8),
                            PlotPoint::new(7.0, 0.6),
                        ])
                        .name("censored B"),
                    );
                }
                if matches!(
                    graph_type,
                    GraphType::KaplanMeierGroupedConfidence
                        | GraphType::KaplanMeierGroupedConfidenceCensored
                ) {
                    ui.line(
                        Line::new(vec![
                            PlotPoint::new(0.0, 1.0),
                            PlotPoint::new(1.0, 0.7),
                            PlotPoint::new(2.0, 0.5),
                            PlotPoint::new(4.0, 0.3),
                            PlotPoint::new(5.0, 0.1),
                            PlotPoint::new(7.0, 0.0),
                        ])
                        .mode(LineMode::HorizontalStep)
                        .name("lower A"),
                    );
                    ui.line(
                        Line::new(vec![
                            PlotPoint::new(0.0, 1.0),
                            PlotPoint::new(1.0, 1.0),
                            PlotPoint::new(2.0, 1.0),
                            PlotPoint::new(4.0, 0.95),
                            PlotPoint::new(5.0, 0.8),
                            PlotPoint::new(7.0, 0.55),
                        ])
                        .mode(LineMode::HorizontalStep)
                        .name("upper A"),
                    );
                    ui.line(
                        Line::new(vec![
                            PlotPoint::new(0.0, 1.0),
                            PlotPoint::new(1.0, 0.75),
                            PlotPoint::new(3.0, 0.6),
                            PlotPoint::new(6.0, 0.35),
                        ])
                        .mode(LineMode::HorizontalStep)
                        .name("lower B"),
                    );
                    ui.line(
                        Line::new(vec![
                            PlotPoint::new(0.0, 1.0),
                            PlotPoint::new(1.0, 1.0),
                            PlotPoint::new(3.0, 0.95),
                            PlotPoint::new(6.0, 0.8),
                        ])
                        .mode(LineMode::HorizontalStep)
                        .name("upper B"),
                    );
                }
            });
        }
        GraphType::GroupedQQPlot => {
            plot = plot.build(|ui| {
                for group in 0..3 {
                    let values = (0..80)
                        .map(|index| {
                            let x = index as f64 * 0.37 + group as f64 * 0.9;
                            x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                        })
                        .collect::<Vec<_>>();
                    ui.qq_plot(QQPlot::new(values).name(format!("qq {group}")));
                }
            });
        }
        GraphType::ProbabilityPlot => {
            plot = plot.build(|ui| {
                let values = (0..120)
                    .map(|index| {
                        let t = (index as f64 + 0.5) / 120.0;
                        (t * std::f64::consts::TAU).sin() * 1.4 + (t * 12.56 + 1.0).cos() * 0.7
                    })
                    .collect::<Vec<_>>();
                ui.qq_plot(QQPlot::new(values).name("probability"));
            });
        }
        GraphType::GroupedProbabilityPlot => {
            plot = plot.build(|ui| {
                for group in 0..3 {
                    let values = (0..80)
                        .map(|index| {
                            let x = index as f64 * 0.37 + group as f64 * 0.9;
                            x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                        })
                        .collect::<Vec<_>>();
                    ui.qq_plot(QQPlot::new(values).name(format!("probability {group}")));
                }
            });
        }
        GraphType::Ridgeline => {
            plot = plot.build(|ui| {
                let series = (0..4)
                    .map(|series_index| {
                        (0..80)
                            .map(|index| {
                                let t = (index as f64 + 0.5) / 80.0;
                                let center = series_index as f64 * 0.6;
                                center
                                    + (t * std::f64::consts::TAU + series_index as f64).sin() * 0.8
                                    + (t * 12.0).cos() * 0.4
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                ui.ridgeline(Ridgeline::new(series).name("ridgeline"));
            });
        }
        GraphType::Parallel => {
            plot = plot.build(|ui| {
                let series = (0..24)
                    .map(|row| {
                        (0..6)
                            .map(|axis| {
                                let t = row as f64 * 0.37 + axis as f64 * 1.17;
                                t.sin() * 1.3 + (t * 0.5).cos() * 0.7
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                ui.parallel(
                    Parallel::new(series)
                        .labels(["A", "B", "C", "D", "E", "F"].map(str::to_owned))
                        .name("parallel"),
                );
            });
        }
        GraphType::RowLine => {
            plot = plot.build(|ui| {
                let rows = (0..18)
                    .map(|row| {
                        (0..12)
                            .map(|column| {
                                let t = row as f64 * 0.31 + column as f64 * 0.27;
                                t.sin() * 1.5 + (t * 0.5).cos() * 0.6
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                ui.row_line(RowLine::new(rows).name("row lines"));
            });
        }
        GraphType::Andrews => {
            plot = plot.build(|ui| {
                let series = (0..18)
                    .map(|row| {
                        (0..7)
                            .map(|coefficient| {
                                let t = row as f64 * 0.41 + coefficient as f64 * 1.31;
                                t.sin() * 0.9 + (t * 0.53).cos() * 0.5
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                ui.andrews(Andrews::new(series).samples(240).name("andrews"));
            });
        }
        GraphType::DensityDots => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let points = (0..100)
                    .map(|index| {
                        let x = index as f64 * 0.1;
                        PlotPoint::new(x, (x * 1.3).sin() * 1.5)
                    })
                    .collect::<Vec<_>>();
                ui.density_dots(DensityDots::new(points).name("density dots"));
            });
        }
        GraphType::GroupedDensityDots => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-1.0, 3.0, -2.5, 2.5));
                let mut points = Vec::new();
                for group in 0..3 {
                    for sample in 0..80 {
                        let x = sample as f64 * 0.37 + group as f64 * 0.9;
                        let y = x.sin() * 1.1 + ((sample % 7) as f64 - 3.0) * 0.12;
                        points.push(PlotPoint::new(group as f64, y));
                    }
                }
                ui.density_dots(DensityDots::new(points).name("grouped density dots"));
            });
        }
        GraphType::Rug => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let values = (0..24).map(|index| index as f64 * 0.4 + 0.2);
                ui.rug(Rug::new(values).name("rug"));
            });
        }
        GraphType::BoxChart => {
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
        GraphType::BoxScatter
        | GraphType::BoxOutliersScatter
        | GraphType::BoxMeanOutliersScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let boxes = (0..6).map(|index| {
                    let x = index as f64 * 1.4 + 1.0;
                    let base = (index as f64 * 1.1).sin() * 0.8;
                    BoxElem::new(x, base - 1.2, base - 0.5, base, base + 0.6, base + 1.3, 0.6)
                });
                let mut box_plot = BoxPlot::new(boxes).name("boxes");
                if matches!(
                    graph_type,
                    GraphType::BoxOutliersScatter | GraphType::BoxMeanOutliersScatter
                ) {
                    let outliers = (0..6).map(|index| {
                        let base = (index as f64 * 1.1).sin() * 0.8;
                        vec![base + 1.8, base - 1.7]
                    });
                    box_plot = box_plot.outliers(outliers);
                }
                if graph_type == GraphType::BoxMeanOutliersScatter {
                    let means = (0..6).map(|index| {
                        let base = (index as f64 * 1.1).sin() * 0.8;
                        base + 0.15
                    });
                    box_plot = box_plot.means(means);
                }
                ui.box_plot(box_plot);
                let points = (0..6)
                    .flat_map(|index| {
                        let x = index as f64 * 1.4 + 1.0;
                        let base = (index as f64 * 1.1).sin() * 0.8;
                        (0..20).map(move |sample| {
                            let jitter = ((sample * 7 % 11) as f64 / 11.0 - 0.5) * 0.35;
                            let y = base + (sample as f64 * 0.31).sin() * 1.2;
                            PlotPoint::new(x + jitter, y)
                        })
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("scatter"));
            });
        }
        GraphType::Raincloud
        | GraphType::RaincloudMean
        | GraphType::RaincloudOutliers
        | GraphType::RaincloudMeanOutliers => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-2.0, 2.0, -2.5, 2.5));
                let values = (0..120)
                    .map(|index| {
                        (index as f64 * 0.37).sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                    })
                    .collect::<Vec<_>>();
                let mut sorted = values.clone();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let len = sorted.len();
                let median = sorted[len / 2];
                let q1 = sorted[len / 4];
                let q3 = sorted[len * 3 / 4];
                ui.violin(
                    Violin::new(values.clone())
                        .at(0.0)
                        .width(0.6)
                        .name("violin"),
                );
                let mut box_plot = BoxPlot::new([BoxElem::new(
                    0.0,
                    sorted[0],
                    q1,
                    median,
                    q3,
                    sorted[len - 1],
                    0.32,
                )])
                .name("box");
                if matches!(
                    graph_type,
                    GraphType::RaincloudMean | GraphType::RaincloudMeanOutliers
                ) {
                    box_plot = box_plot.means([values.iter().sum::<f64>() / values.len() as f64]);
                }
                if matches!(
                    graph_type,
                    GraphType::RaincloudOutliers | GraphType::RaincloudMeanOutliers
                ) {
                    let iqr = q3 - q1;
                    let outliers = values
                        .iter()
                        .copied()
                        .filter(|value| *value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                ui.box_plot(box_plot);
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        PlotPoint::new(jitter, *value)
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("points"));
            });
        }
        GraphType::GroupedRaincloud
        | GraphType::GroupedRaincloudMean
        | GraphType::GroupedRaincloudOutliers
        | GraphType::GroupedRaincloudMeanOutliers => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(-1.0, 3.0, -2.5, 2.5));
                let groups = (0..3)
                    .map(|group| {
                        (0..80)
                            .map(|index| {
                                let x = index as f64 * 0.37 + group as f64 * 0.9;
                                x.sin() * 1.1 + ((index % 7) as f64 - 3.0) * 0.12
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let mut all_points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    let mut sorted = values.clone();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let len = sorted.len();
                    ui.violin(
                        Violin::new(values.clone())
                            .at(x)
                            .width(0.6)
                            .name(format!("violin {group_index}")),
                    );
                    let q1 = sorted[len / 4];
                    let q3 = sorted[len * 3 / 4];
                    let mut box_plot = BoxPlot::new([BoxElem::new(
                        x,
                        sorted[0],
                        q1,
                        sorted[len / 2],
                        q3,
                        sorted[len - 1],
                        0.32,
                    )])
                    .name(format!("box {group_index}"));
                    if matches!(
                        graph_type,
                        GraphType::GroupedRaincloudMean | GraphType::GroupedRaincloudMeanOutliers
                    ) {
                        box_plot =
                            box_plot.means([values.iter().sum::<f64>() / values.len() as f64]);
                    }
                    if matches!(
                        graph_type,
                        GraphType::GroupedRaincloudOutliers
                            | GraphType::GroupedRaincloudMeanOutliers
                    ) {
                        let iqr = q3 - q1;
                        let outliers = values
                            .iter()
                            .copied()
                            .filter(|value| *value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            .collect::<Vec<_>>();
                        box_plot = box_plot.outliers([outliers]);
                    }
                    ui.box_plot(box_plot);
                    for (sample_index, value) in values.iter().copied().enumerate() {
                        let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        all_points.push(PlotPoint::new(x + jitter, value));
                    }
                }
                ui.points(Points::new(all_points).name("points"));
            });
        }
        GraphType::BoxMean => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, -2.5, 2.5));
                let boxes = (0..6).map(|index| {
                    let x = index as f64 * 1.1 + 1.0;
                    let base = (index as f64 * 1.2).sin() * 0.6;
                    BoxElem::new(x, base - 1.2, base - 0.5, base, base + 0.6, base + 1.3, 0.6)
                });
                let means = (0..6).map(|index| {
                    let base = (index as f64 * 1.2).sin() * 0.6;
                    base + 0.15
                });
                ui.box_plot(BoxPlot::new(boxes).means(means).name("boxes with mean"));
            });
        }
        GraphType::GroupedBox
        | GraphType::GroupedBoxMean
        | GraphType::GroupedBoxOutliers
        | GraphType::GroupedBoxMeanOutliers
        | GraphType::GroupedBoxScatter
        | GraphType::GroupedBoxMeanScatter
        | GraphType::GroupedBoxOutliersScatter
        | GraphType::GroupedBoxMeanOutliersScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, -2.5, 2.5));
                let boxes = (0..6).map(|index| {
                    let x = index as f64 * 1.1 + 1.0;
                    let base = (index as f64 * 1.2).sin() * 0.6;
                    BoxElem::new(x, base - 1.2, base - 0.5, base, base + 0.6, base + 1.3, 0.6)
                });
                let mut box_plot = BoxPlot::new(boxes).name("grouped boxes");
                if matches!(
                    graph_type,
                    GraphType::GroupedBoxMean
                        | GraphType::GroupedBoxMeanOutliers
                        | GraphType::GroupedBoxMeanScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    let means = (0..6).map(|index| {
                        let base = (index as f64 * 1.2).sin() * 0.6;
                        base + 0.15
                    });
                    box_plot = box_plot.means(means);
                }
                if matches!(
                    graph_type,
                    GraphType::GroupedBoxOutliers
                        | GraphType::GroupedBoxMeanOutliers
                        | GraphType::GroupedBoxOutliersScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    let outliers = (0..6).map(|index| {
                        let base = (index as f64 * 1.2).sin() * 0.6;
                        vec![base + 1.8, base - 1.7]
                    });
                    box_plot = box_plot.outliers(outliers);
                }
                ui.box_plot(box_plot);
                if matches!(
                    graph_type,
                    GraphType::GroupedBoxScatter
                        | GraphType::GroupedBoxMeanScatter
                        | GraphType::GroupedBoxOutliersScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    let points = (0..6)
                        .flat_map(|index| {
                            let x = index as f64 * 1.1 + 1.0;
                            let base = (index as f64 * 1.2).sin() * 0.6;
                            (0..20).map(move |sample| {
                                let jitter = ((sample * 7 % 11) as f64 / 11.0 - 0.5) * 0.35;
                                let y = base + (sample as f64 * 0.31).sin() * 1.2;
                                PlotPoint::new(x + jitter, y)
                            })
                        })
                        .collect::<Vec<_>>();
                    ui.points(Points::new(points).name("scatter"));
                }
            });
        }
        GraphType::BoxViolin
        | GraphType::GroupedBoxViolin
        | GraphType::BoxMeanViolin
        | GraphType::BoxViolinScatter
        | GraphType::GroupedBoxViolinScatter
        | GraphType::BoxMeanViolinScatter
        | GraphType::GroupedBoxMeanViolin
        | GraphType::GroupedBoxMeanViolinScatter
        | GraphType::GroupedBoxOutliersViolin
        | GraphType::GroupedBoxMeanOutliersViolin
        | GraphType::GroupedBoxOutliersViolinScatter
        | GraphType::GroupedBoxMeanOutliersViolinScatter
        | GraphType::BoxOutliersViolin
        | GraphType::BoxMeanOutliersViolin
        | GraphType::BoxOutliersViolinScatter
        | GraphType::BoxMeanOutliersViolinScatter => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, -2.5, 2.5));
                for group in 0..5 {
                    let x = group as f64 * 1.4 + 1.0;
                    let values = (0..120)
                        .map(|index| {
                            let t = index as f64 / 120.0;
                            (t * std::f64::consts::TAU + group as f64).sin() * 1.2
                                + (t * 11.0).cos() * 0.3
                        })
                        .collect::<Vec<_>>();
                    let mut sorted = values.clone();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let len = sorted.len();
                    let mut box_plot = BoxPlot::new([BoxElem::new(
                        x,
                        sorted[0],
                        sorted[len / 4],
                        sorted[len / 2],
                        sorted[len * 3 / 4],
                        sorted[len - 1],
                        0.6,
                    )])
                    .name("boxes");
                    if matches!(
                        graph_type,
                        GraphType::BoxMeanViolin
                            | GraphType::BoxMeanViolinScatter
                            | GraphType::GroupedBoxMeanViolin
                            | GraphType::GroupedBoxMeanViolinScatter
                            | GraphType::GroupedBoxMeanOutliersViolin
                            | GraphType::GroupedBoxMeanOutliersViolinScatter
                            | GraphType::BoxMeanOutliersViolin
                            | GraphType::BoxMeanOutliersViolinScatter
                    ) {
                        box_plot =
                            box_plot.means([values.iter().sum::<f64>() / values.len() as f64]);
                    }
                    if matches!(
                        graph_type,
                        GraphType::GroupedBoxOutliersViolin
                            | GraphType::GroupedBoxMeanOutliersViolin
                            | GraphType::GroupedBoxOutliersViolinScatter
                            | GraphType::GroupedBoxMeanOutliersViolinScatter
                            | GraphType::BoxOutliersViolin
                            | GraphType::BoxMeanOutliersViolin
                            | GraphType::BoxOutliersViolinScatter
                            | GraphType::BoxMeanOutliersViolinScatter
                    ) {
                        box_plot =
                            box_plot.outliers([vec![sorted[len - 1] + 1.2, sorted[0] - 1.2]]);
                    }
                    ui.box_plot(box_plot);
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.4;
                            PlotPoint::new(x + jitter, *value)
                        })
                        .collect::<Vec<_>>();
                    ui.violin(Violin::new(values).at(x).width(0.5).name("violins"));
                    if matches!(
                        graph_type,
                        GraphType::BoxViolinScatter
                            | GraphType::GroupedBoxViolinScatter
                            | GraphType::BoxMeanViolinScatter
                            | GraphType::GroupedBoxMeanViolinScatter
                            | GraphType::GroupedBoxOutliersViolinScatter
                            | GraphType::GroupedBoxMeanOutliersViolinScatter
                            | GraphType::BoxOutliersViolinScatter
                            | GraphType::BoxMeanOutliersViolinScatter
                    ) {
                        ui.points(Points::new(points).name("points"));
                    }
                }
            });
        }
        GraphType::Heatmap => {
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
        GraphType::BoxOutliers | GraphType::BoxMeanOutliers => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, -2.5, 2.5));
                let boxes = (0..6).map(|index| {
                    let x = index as f64 * 1.1 + 1.0;
                    let base = (index as f64 * 1.2).sin() * 0.6;
                    BoxElem::new(x, base - 1.2, base - 0.5, base, base + 0.6, base + 1.3, 0.6)
                });
                let outliers = (0..6).map(|index| {
                    let base = (index as f64 * 1.2).sin() * 0.6;
                    vec![base + 1.8, base - 1.7]
                });
                let mut box_plot = BoxPlot::new(boxes)
                    .outliers(outliers)
                    .name("boxes with outliers");
                if graph_type == GraphType::BoxMeanOutliers {
                    let means = (0..6).map(|index| {
                        let base = (index as f64 * 1.2).sin() * 0.6;
                        base + 0.15
                    });
                    box_plot = box_plot.means(means);
                }
                ui.box_plot(box_plot);
            });
        }
        GraphType::HeatmapLabels => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 8.0, 0.0, 6.0));
                let values = (0..6)
                    .map(|row| {
                        (0..8)
                            .map(|col| ((row as f64 * 0.8).sin() + (col as f64 * 0.5).cos()) * 2.0)
                            .collect()
                    })
                    .collect();
                ui.heatmap(Heatmap::new(values).labels(true).name("heatmap labels"));
            });
        }
        GraphType::PolarHeatmap => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    ((row as f64 * 0.7).sin() + (column as f64 * 0.4).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.polar_heatmap(PolarHeatmap::new(matrix).name("polar heatmap"));
            });
        }
        GraphType::PolarHeatmapContour => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    ((row as f64 * 0.7).sin() + (column as f64 * 0.4).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.polar_heatmap(PolarHeatmap::new(matrix.clone()).name("polar heatmap"));
                ui.polar_contour(PolarContour::new(matrix).name("polar contour"));
            });
        }
        GraphType::PolarHeatmapScatter => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    ((row as f64 * 0.7).sin() + (column as f64 * 0.4).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                let z = &matrix.z;
                let points = (0..8)
                    .flat_map(|row| {
                        (0..16).map(move |column| {
                            let angle = column as f64 / 15.0 * std::f64::consts::TAU;
                            let value = z[row][column].abs();
                            PlotPoint::new(angle, value)
                        })
                    })
                    .collect::<Vec<_>>();
                ui.polar_heatmap(PolarHeatmap::new(matrix).name("polar heatmap"));
                ui.polar_line(
                    PolarLine::new(points)
                        .line(false)
                        .markers(true)
                        .name("scatter"),
                );
            });
        }
        GraphType::PolarContour => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..20)
                                .map(|column| {
                                    ((row as f64 * 0.55).sin() + (column as f64 * 0.35).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.polar_contour(PolarContour::new(matrix).name("polar contour"));
            });
        }
        GraphType::PolarContourScatter => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..20)
                                .map(|column| {
                                    ((row as f64 * 0.7).sin() + (column as f64 * 0.4).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                let z = &matrix.z;
                let points = (0..10)
                    .flat_map(|row| {
                        (0..20).map(move |column| {
                            let angle = column as f64 / 19.0 * std::f64::consts::TAU;
                            let value = z[row][column].abs();
                            PlotPoint::new(angle, value)
                        })
                    })
                    .collect::<Vec<_>>();
                ui.polar_contour(PolarContour::new(matrix).name("polar contour"));
                ui.polar_line(
                    PolarLine::new(points)
                        .line(false)
                        .markers(true)
                        .name("scatter"),
                );
            });
        }
        GraphType::Windrose => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..5)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    let angle = column as f64 / 16.0 * std::f64::consts::TAU;
                                    ((angle * 3.0 + row as f64 * 0.5).sin().abs() + 0.2)
                                        * (1.0 + row as f64 * 0.3)
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.windrose(Windrose::new(matrix).name("windrose"));
            });
        }
        GraphType::BubbleMatrix => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 8.0));
                let matrix = Matrix::new(
                    (0..9)
                        .map(|row| {
                            (0..11)
                                .map(|column| {
                                    ((row as f64 * 0.7).sin() + (column as f64 * 0.5).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bubble_matrix(BubbleMatrix::new(matrix).name("bubble matrix"));
            });
        }
        GraphType::ContourColorFill => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 8.0));
                let values = (0..8)
                    .map(|row| {
                        (0..12)
                            .map(|col| ((row as f64 * 0.8).sin() + (col as f64 * 0.5).cos()) * 2.0)
                            .collect()
                    })
                    .collect();
                ui.contour(Contour::new(Matrix::new(values)).levels(8).name("contour"));
            });
        }
        GraphType::ContourLabels => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 8.0));
                let values = (0..8)
                    .map(|row| {
                        (0..12)
                            .map(|col| ((row as f64 * 0.8).sin() + (col as f64 * 0.5).cos()) * 2.0)
                            .collect()
                    })
                    .collect();
                ui.contour(
                    Contour::new(Matrix::new(values))
                        .levels(8)
                        .labels(true)
                        .label_step(2)
                        .name("contour labels"),
                );
            });
        }
        GraphType::ContourLines => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, 0.0, 8.0));
                let values = (0..8)
                    .map(|row| {
                        (0..12)
                            .map(|col| ((row as f64 * 0.8).sin() + (col as f64 * 0.5).cos()) * 2.0)
                            .collect()
                    })
                    .collect();
                ui.contour(
                    Contour::new(Matrix::new(values))
                        .levels(10)
                        .fill(false)
                        .name("contour lines"),
                );
            });
        }
        GraphType::ContourProfile => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 12.0, -2.5, 2.5));
                let values = (0..8)
                    .map(|row| {
                        (0..12)
                            .map(|col| ((row as f64 * 0.8).sin() + (col as f64 * 0.5).cos()) * 2.0)
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let points = (0..12)
                    .map(|col| PlotPoint::new(col as f64 + 0.5, values[4][col]))
                    .collect::<Vec<_>>();
                ui.line(Line::new(points).name("contour profile"));
            });
        }
        GraphType::ColorMapSurface3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.surface3d(
                    Surface3D::new(matrix)
                        .shaded(true)
                        .opacity(0.9)
                        .name("3D surface"),
                );
            });
        }
        GraphType::ColorMapSurfaceContour => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.surface3d(
                    Surface3D::new(matrix)
                        .projection(true)
                        .shaded(true)
                        .opacity(0.9)
                        .name("3D surface projection"),
                );
            });
        }
        GraphType::Wireframe3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.surface3d(
                    Surface3D::new(matrix)
                        .filled(false)
                        .wireframe(true)
                        .name("3D wireframe"),
                );
            });
        }
        GraphType::Scatter3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(Scatter3D::new(matrix).name("3D scatter"));
            });
        }
        GraphType::Bubble3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(Scatter3D::new(matrix).bubble(true).name("3D bubbles"));
            });
        }
        GraphType::Bubble3DDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(
                    Scatter3D::new(matrix)
                        .bubble(true)
                        .drop_lines(true)
                        .name("3D bubbles drop"),
                );
            });
        }
        GraphType::Bubble3DError => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(
                    Scatter3D::new(matrix)
                        .bubble(true)
                        .error_z(0.3)
                        .name("3D bubbles error"),
                );
            });
        }
        GraphType::Bubble3DErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(
                    Scatter3D::new(matrix)
                        .bubble(true)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name("3D bubbles error drop"),
                );
            });
        }
        GraphType::Line3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(Line3D::new(matrix).name("3D line"));
            });
        }
        GraphType::Line3DSymbol => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(Line3D::new(matrix).markers(3.0).name("3D line + symbol"));
            });
        }
        GraphType::Line3DError => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(Line3D::new(matrix).error_z(0.3).name("3D line + error"));
            });
        }
        GraphType::Line3DErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(
                    Line3D::new(matrix)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name("3D line + error + drop"),
                );
            });
        }
        GraphType::Line3DDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(Line3D::new(matrix).drop_lines(true).name("3D line + drop"));
            });
        }
        GraphType::Line3DSymbolError => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(
                    Line3D::new(matrix)
                        .markers(3.0)
                        .error_z(0.3)
                        .name("3D line + symbol + error"),
                );
            });
        }
        GraphType::Line3DSymbolDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(
                    Line3D::new(matrix)
                        .markers(3.0)
                        .drop_lines(true)
                        .name("3D line + symbol + drop"),
                );
            });
        }
        GraphType::Line3DSymbolErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.line3d(
                    Line3D::new(matrix)
                        .markers(3.0)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name("3D line + symbol + error + drop"),
                );
            });
        }
        GraphType::Bars3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(Bars3D::new(matrix).name("3D bars"));
            });
        }
        GraphType::Bars3DError => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(Bars3D::new(matrix).error_z(0.3).name("3D bars error"));
            });
        }
        GraphType::Bars3DDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(Bars3D::new(matrix).drop_lines(true).name("3D bars drop"));
            });
        }
        GraphType::Bars3DErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(
                    Bars3D::new(matrix)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name("3D bars error drop"),
                );
            });
        }
        GraphType::Column3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(Bars3D::new(matrix.transposed()).name("3D columns"));
            });
        }
        GraphType::Waterfall3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.6).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.waterfall3d(Waterfall3D::new(matrix).name("3D waterfall"));
            });
        }
        GraphType::Area3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.5).cos() + (column as f64 * 0.4).sin() + 1.5)
                                        * 0.7
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.waterfall3d(Waterfall3D::new(matrix).name("3D area"));
            });
        }
        GraphType::StackedArea3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let base = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.5).cos() + (column as f64 * 0.4).sin() + 1.5)
                                        * 0.7
                                })
                                .collect()
                        })
                        .collect(),
                );
                let columns = base.columns();
                let rows = base.rows();
                let mut cumulative = vec![0.0_f64; columns];
                let stacked = (0..rows)
                    .map(|row| {
                        (0..columns)
                            .map(|column| {
                                cumulative[column] += base.z[row][column];
                                cumulative[column]
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let stacked = Matrix::with_xy(stacked, base.x.clone(), base.y);
                ui.waterfall3d(Waterfall3D::new(stacked).name("3D stacked area"));
            });
        }
        GraphType::StackedArea3D100 => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let base = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.5).cos() + (column as f64 * 0.4).sin() + 1.5)
                                        * 0.7
                                })
                                .collect()
                        })
                        .collect(),
                );
                let columns = base.columns();
                let rows = base.rows();
                let mut totals = vec![0.0_f64; columns];
                for column in 0..columns {
                    for row in 0..rows {
                        totals[column] += base.z[row][column];
                    }
                }
                let mut cumulative = vec![0.0_f64; columns];
                let stacked = (0..rows)
                    .map(|row| {
                        (0..columns)
                            .map(|column| {
                                if totals[column] != 0.0 {
                                    cumulative[column] +=
                                        base.z[row][column] / totals[column] * 100.0;
                                }
                                cumulative[column]
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let stacked = Matrix::with_xy(stacked, base.x.clone(), base.y);
                ui.waterfall3d(Waterfall3D::new(stacked).name("100% 3D stacked area"));
            });
        }
        GraphType::FloatingBars3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let bars = (0..7).flat_map(|row| {
                    (0..7).map(move |column| {
                        let base = ((row as f64 * 0.6).sin() + 2.0) * 0.6;
                        let height = ((column as f64 * 0.7).cos().abs() + 0.5) * 1.2;
                        (column as f64, row as f64, base, base + height)
                    })
                });
                ui.floating_bars3d(FloatingBars3D::new(bars).name("3D floating bars"));
            });
        }
        GraphType::Vector3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let vectors = (0..25).map(|index| {
                    let row = (index / 5) as f64;
                    let column = (index % 5) as f64;
                    Vector3::new(
                        column - 2.0,
                        row - 2.0,
                        0.0,
                        (column * 0.8).sin() * 0.8,
                        (row * 0.8).cos() * 0.8,
                        (row + column) * 0.25,
                    )
                });
                ui.vector3d(Vector3D::new(vectors).name("3D vectors"));
            });
        }
        GraphType::Ribbon3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.6).sin() + 1.2) * 0.7
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.ribbon3d(Ribbon3D::new(matrix).name("3D ribbons"));
            });
        }
        GraphType::Walls3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.5).sin() + 1.2) * 0.7
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.waterfall3d(Waterfall3D::new(matrix.transposed()).name("3D walls"));
            });
        }
        GraphType::PlotImage => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 6.0));
                let pixels = (0..16)
                    .flat_map(|row| {
                        (0..16).map(move |col| {
                            Color32::from_rgb((col * 15) as u8, (row * 15) as u8, 180)
                        })
                    })
                    .collect::<Vec<_>>();
                ui.image(
                    PlotImage::new(PlotPoint::new(1.0, 1.0), 8.0, 4.0)
                        .image(ImageData::new(16, 16, pixels))
                        .name("image"),
                );
            });
        }
        GraphType::SurfaceXYZ => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..12)
                        .map(|row| {
                            (0..12)
                                .map(|column| {
                                    ((row as f64 * 0.5).sin() + (column as f64 * 0.4).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.surface3d(Surface3D::new(matrix).name("3D surface from XYZ"));
            });
        }
        GraphType::Ternary3DSurface | GraphType::Ternary3DSurfaceContour => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..12)
                        .map(|row| {
                            (0..12)
                                .map(|column| {
                                    ((row as f64 * 0.5).sin() + (column as f64 * 0.4).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                let mut surface = Surface3D::new(matrix).name("3D ternary surface");
                if graph_type == GraphType::Ternary3DSurfaceContour {
                    surface = surface.projection(true);
                }
                ui.surface3d(surface);
            });
        }
        GraphType::ContourXYZ => {
            plot = plot.build(|ui| {
                let matrix = Matrix::new(
                    (0..16)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    ((row as f64 * 0.5).sin() + (column as f64 * 0.4).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.contour(Contour::new(matrix).levels(10).name("contour from XYZ"));
            });
        }
        GraphType::Column3DError => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(
                    Bars3D::new(matrix.transposed())
                        .error_z(0.3)
                        .name("3D columns error"),
                );
            });
        }
        GraphType::Column3DDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(
                    Bars3D::new(matrix.transposed())
                        .drop_lines(true)
                        .name("3D columns drop"),
                );
            });
        }
        GraphType::Column3DErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..8)
                                .map(|column| {
                                    (((row as f64 + column as f64) * 0.7).sin() + 1.5) * 0.8
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bars3d(
                    Bars3D::new(matrix.transposed())
                        .error_z(0.3)
                        .drop_lines(true)
                        .name("3D columns error drop"),
                );
            });
        }
        GraphType::HeatmapXYZ => {
            plot = plot.build(|ui| {
                let values = (0..16)
                    .map(|row| {
                        (0..16)
                            .map(|column| {
                                ((row as f64 * 0.5).sin() + (column as f64 * 0.4).cos()) * 2.0
                            })
                            .collect()
                    })
                    .collect();
                ui.heatmap(Heatmap::new(values).name("heatmap from XYZ"));
            });
        }
        GraphType::BubbleMatrixXYZ => {
            plot = plot.build(|ui| {
                let matrix = Matrix::new(
                    (0..12)
                        .map(|row| {
                            (0..12)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.bubble_matrix(BubbleMatrix::new(matrix).name("bubble matrix from XYZ"));
            });
        }
        GraphType::StackedBars3D => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..4)
                        .map(|row| {
                            (0..7)
                                .map(|column| {
                                    ((row as f64 * 0.8).sin() + (column as f64 * 0.6).cos() + 1.4)
                                        * 1.2
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.stacked_bars3d(StackedBars3D::new(matrix).name("3D stacked columns"));
            });
        }
        GraphType::StackedBars3D100 => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..4)
                        .map(|row| {
                            (0..7)
                                .map(|column| {
                                    ((row as f64 * 0.8).sin() + (column as f64 * 0.6).cos() + 1.4)
                                        * 1.2
                                })
                                .collect()
                        })
                        .collect(),
                );
                let columns = matrix.columns();
                let rows = matrix.rows();
                let mut totals = vec![0.0_f64; columns];
                for column in 0..columns {
                    for row in 0..rows {
                        totals[column] += matrix.z[row][column];
                    }
                }
                let normalized = (0..rows)
                    .map(|row| {
                        (0..columns)
                            .map(|column| {
                                if totals[column] != 0.0 {
                                    matrix.z[row][column] / totals[column] * 100.0
                                } else {
                                    0.0
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let normalized = Matrix::with_xy(normalized, matrix.x.clone(), matrix.y);
                ui.stacked_bars3d(StackedBars3D::new(normalized).name("100% 3D stacked columns"));
            });
        }
        GraphType::Scatter3DDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(
                    Scatter3D::new(matrix)
                        .drop_lines(true)
                        .name("3D scatter drop"),
                );
            });
        }
        GraphType::PolarHeatmapXYZ => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..8)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    ((row as f64 * 0.7).sin() + (column as f64 * 0.4).cos() + 1.5)
                                        * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.polar_heatmap(PolarHeatmap::new(matrix).name("polar heatmap from XYZ"));
            });
        }
        GraphType::Scatter3DError => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(Scatter3D::new(matrix).error_z(0.3).name("3D scatter error"));
            });
        }
        GraphType::Scatter3DErrorDrop => {
            plot = plot.axes(false).build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                let matrix = Matrix::new(
                    (0..10)
                        .map(|row| {
                            (0..10)
                                .map(|column| {
                                    ((row as f64 * 0.6).sin() + (column as f64 * 0.5).cos()) * 2.0
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.scatter3d(
                    Scatter3D::new(matrix)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name("3D scatter error drop"),
                );
            });
        }
        GraphType::Text => {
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
        GraphType::Polygon => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 10.0));
                let polygon = [(2.0, 2.0), (8.0, 2.5), (9.0, 7.0), (5.0, 8.5), (1.5, 6.0)]
                    .into_iter()
                    .map(|(x, y)| PlotPoint::new(x, y));
                ui.polygon(Polygon::new(polygon).name("polygon"));
            });
        }
        GraphType::Area => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.area(
                    Area::new(line_points(0.0, 10.0, 140, 1.0, 0.0))
                        .baseline(0.0)
                        .name("area"),
                );
            });
        }
        GraphType::WindroseXYZ => {
            plot = plot.axes(false).build(|ui| {
                let matrix = Matrix::new(
                    (0..5)
                        .map(|row| {
                            (0..16)
                                .map(|column| {
                                    let angle = column as f64 / 16.0 * std::f64::consts::TAU;
                                    ((angle * 3.0 + row as f64 * 0.5).sin().abs() + 0.2)
                                        * (1.0 + row as f64 * 0.3)
                                })
                                .collect()
                        })
                        .collect(),
                );
                ui.windrose(Windrose::new(matrix).name("windrose from XYZ"));
            });
        }
        GraphType::FilledArea => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                let upper = line_points(0.0, 10.0, 140, 1.0, 0.5);
                let lower = line_points(0.0, 10.0, 140, 0.5, -1.2);
                ui.filled_area(
                    FilledArea::new(upper, lower)
                        .fill(Color32::from_rgba_unmultiplied(78, 201, 176, 80))
                        .name("area"),
                );
            });
        }
        GraphType::HLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(line_points(0.0, 10.0, 120, 1.0, 0.0)).name("sine"));
                ui.hline(HLine::new(1.2).name("alarm"));
                ui.hline(
                    HLine::new(-0.8)
                        .color(Color32::from_rgb(78, 201, 176))
                        .name("lower"),
                );
            });
        }
        GraphType::VLine => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(line_points(0.0, 10.0, 120, 1.0, 0.0)).name("sine"));
                ui.vline(VLine::new(3.0).name("marker"));
                ui.vline(
                    VLine::new(7.0)
                        .color(Color32::from_rgb(197, 134, 192))
                        .name("marker 2"),
                );
            });
        }
        GraphType::Span => {
            plot = plot.build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
                ui.line(Line::new(line_points(0.0, 10.0, 120, 1.0, 0.0)).name("sine"));
                ui.span(Span::new().x_range(3.0, 6.0).name("selection"));
            });
        }
    }

    // 3D 图使用投影坐标轴；分支里遗留的 axes(false) 只用于关闭旧 2D 轴。
    if is_3d_graph_type(graph_type) {
        plot = plot.axes(true);
    } else if matches!(graph_type, GraphType::Pie3D | GraphType::Donut3D) {
        plot = plot.axes(false);
    }

    if std::env::var("ZED_GPUI_PLOT_TEST_TOP_AXIS").is_ok_and(|value| value != "0") {
        plot = plot.top_axis(TopAxis::new().label("Top X"));
    }
    if std::env::var("ZED_GPUI_PLOT_TEST_LEGEND_STRESS").as_deref() == Ok("1") {
        plot = plot.build(|ui| {
            for index in 0..40 {
                let color = Color32::from_rgb(
                    60 + (index * 37 % 180) as u8,
                    80 + (index * 53 % 150) as u8,
                    90 + (index * 71 % 140) as u8,
                );
                ui.line(
                    Line::new(line_points(0.0, 10.0, 12, 0.3, (index as f64 * 0.2).sin()))
                        .color(color)
                        .name(format!("stress series {index}")),
                );
            }
        });
    }
    plot
}

fn line_points(min_x: f64, max_x: f64, count: usize, amplitude: f64, offset: f64) -> PlotPoints {
    let points = (0..count)
        .map(|index| {
            let t = index as f64 / (count.saturating_sub(1).max(1)) as f64;
            let x = min_x + (max_x - min_x) * t;
            PlotPoint::new(x, (x * 1.5 + offset).sin() * amplitude + offset)
        })
        .collect::<Vec<_>>();
    PlotPoints::from(points)
}

fn scatter_points() -> PlotPoints {
    PlotPoints::from(
        (0..80)
            .map(|index| {
                let x = index as f64 / 8.0;
                PlotPoint::new(x, (x * 1.7).sin() * 1.4 + (index % 7) as f64 * 0.08 - 0.2)
            })
            .collect::<Vec<_>>(),
    )
}

fn error_scatter_points() -> PlotPoints {
    PlotPoints::from(
        (0..40)
            .map(|index| {
                let x = index as f64 / 4.0;
                PlotPoint::new(x, (x * 1.3).cos() * 1.3)
            })
            .collect::<Vec<_>>(),
    )
}

fn bubble_points() -> PlotPoints {
    PlotPoints::from(
        (0..30)
            .map(|index| {
                let x = index as f64 / 3.0;
                PlotPoint::new(x, (x * 1.1).sin() * 1.5)
            })
            .collect::<Vec<_>>(),
    )
}

fn histogram_values() -> Arc<[f64]> {
    (0..240)
        .map(|index| {
            let t = index as f64 / 240.0;
            (t * std::f64::consts::TAU * 2.0).sin() * 1.5
        })
        .collect::<Vec<_>>()
        .into()
}

struct GpuiPlotPageView {
    shared_x: SharedXAxis,
    shared_y: SharedYAxis,
}

struct GpuiPlotDoubleYView;

struct GpuiPlotZoomView;
struct GpuiPlotTrellisView;

impl Render for GpuiPlotPageView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        GraphPage::new()
            .size(px(600.), px(400.))
            .template(Template::FourPanel)
            .add_layer(Layer::new(
                build_plot(GraphType::Line).top_axis(TopAxis::new()),
            ))
            .add_layer(Layer::new(build_plot(GraphType::Scatter)))
            .add_layer(Layer::new(build_plot(GraphType::Column)))
            .add_layer(Layer::new(build_plot(GraphType::Pie)))
            .align_plot_areas()
            .link_x_with(self.shared_x.clone())
            .link_y_with(self.shared_y.clone())
    }
}

impl Render for GpuiPlotDoubleYView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let primary = Plot::new("double-primary-plot")
            .axes(true)
            .legend(Legend::right())
            .build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 100.0));
                let points = (0..40)
                    .map(|index| {
                        let x = index as f64 / 4.0;
                        PlotPoint::new(x, 50.0 + (x * 0.8).sin() * 25.0)
                    })
                    .collect::<Vec<_>>();
                ui.line(Line::new(points).name("primary"));
            });
        let secondary = Plot::new("double-secondary-plot")
            .axes(false)
            .background(false)
            .legend(Legend::hidden())
            .interactions(PlotInteractions {
                pan: false,
                scroll_zoom: false,
                box_zoom: false,
                reset: false,
                rotate_3d: false,
                selection: false,
            })
            .build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
                let points = (0..40)
                    .map(|index| {
                        let x = index as f64 / 4.0;
                        PlotPoint::new(x, 0.5 + (x * 1.6).cos() * 0.3)
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("secondary"));
                ui.right_axis(RightAxis::new().ticks(5));
            });
        GraphPage::new()
            .size(px(600.), px(400.))
            .add_layer(Layer::new(primary))
            .add_layer(Layer::new(secondary))
    }
}

impl Render for GpuiPlotZoomView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let base = Plot::new("zoom-base").legend(Legend::right()).build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 10.0, -2.5, 2.5));
            let points = (0..100)
                .map(|index| {
                    let x = index as f64 * 0.1;
                    PlotPoint::new(x, (x * 1.3).sin() * 1.5)
                })
                .collect::<Vec<_>>();
            ui.line(Line::new(points).name("main"));
        });
        let inset = Plot::new("zoom-inset")
            .legend(Legend::hidden())
            .build(|ui| {
                ui.set_bounds(PlotBounds::new(3.0, 6.0, -2.5, 2.5));
                let points = (0..40)
                    .map(|index| {
                        let x = 3.0 + index as f64 * 0.075;
                        PlotPoint::new(x, (x * 1.3).sin() * 1.5)
                    })
                    .collect::<Vec<_>>();
                ui.points(Points::new(points).name("zoom"));
            });
        GraphPage::new()
            .size(px(600.), px(400.))
            .template(Template::ZoomInset)
            .add_layer(Layer::new(base))
            .add_layer(Layer::new(inset))
    }
}

impl Render for GpuiPlotTrellisView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let table = DataTable::new("Trellis")
            .add_f64(
                "X",
                (0..16).map(|index| index as f64).collect::<Vec<_>>(),
                ColumnRole::X,
            )
            .add_f64(
                "Y",
                (0..16)
                    .map(|index| (index as f64 * 0.7).sin() * 2.0)
                    .collect::<Vec<_>>(),
                ColumnRole::Y,
            )
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                    "C".into(),
                    "C".into(),
                    "C".into(),
                    "C".into(),
                    "D".into(),
                    "D".into(),
                    "D".into(),
                    "D".into(),
                ],
                ColumnRole::Group,
            );
        GraphPage::trellis(GraphType::Scatter, Arc::new(table), "Group", 2, 2)
            .size(px(600.), px(400.))
    }
}

pub fn open_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(16))
            .await;
        cx.update(open);
    })
    .detach();
}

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
        window_bounds: Some(WindowBounds::centered(None, size(px(1400.), px(900.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        is_resizable: true,
        ..Default::default()
    };
    match cx.open_window(options, |_, cx| cx.new(|_| GpuiPlotTestView::new())) {
        Ok(_) => log::info!("[gpui-plot-test] window opened"),
        Err(error) => log::error!("[gpui-plot-test] could not open the window: {error}"),
    }
}

/// 打开 GraphPage 多图层测试窗口。
pub fn open_page(cx: &mut App) {
    if cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<GpuiPlotPageView>())
        .is_some()
    {
        return;
    }
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("GPUI Plot Page Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |_, cx| {
        cx.new(|_| GpuiPlotPageView {
            shared_x: Plot::shared_x_handle(PlotBounds::new(0.0, 10.0, 0.0, 1.0)),
            shared_y: Plot::shared_y_handle(PlotBounds::new(0.0, 1.0, 0.0, 2.5)),
        })
    }) {
        log::error!("[gpui-plot-test] could not open page window: {error}");
    }
}

pub fn init(cx: &mut App) {
    if std::env::var("ZED_GPUI_PLOT_TEST_TRELLIS").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open_trellis);
        })
        .detach();
    }

    if std::env::var("ZED_GPUI_PLOT_TEST_ZOOM").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open_zoom);
        })
        .detach();
    }

    if std::env::var("ZED_GPUI_PLOT_TEST_DOUBLE_Y").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open_double_y);
        })
        .detach();
    }

    if std::env::var("ZED_GPUI_PLOT_TEST_PAGE").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open_page);
        })
        .detach();
    }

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

/// 打开 Double-Y 测试窗口。
pub fn open_double_y(cx: &mut App) {
    if cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<GpuiPlotDoubleYView>())
        .is_some()
    {
        return;
    }
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("GPUI Plot Double Y Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |_, cx| cx.new(|_| GpuiPlotDoubleYView)) {
        log::error!("[gpui-plot-test] could not open double-y window: {error}");
    }
}

/// 打开 Zoom Inset 测试窗口。
pub fn open_zoom(cx: &mut App) {
    if cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<GpuiPlotZoomView>())
        .is_some()
    {
        return;
    }
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("GPUI Plot Zoom Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |_, cx| cx.new(|_| GpuiPlotZoomView)) {
        log::error!("[gpui-plot-test] could not open zoom window: {error}");
    }
}

/// 打开 Trellis 测试窗口。
pub fn open_trellis(cx: &mut App) {
    if cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<GpuiPlotTrellisView>())
        .is_some()
    {
        return;
    }
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("GPUI Plot Trellis Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |_, cx| cx.new(|_| GpuiPlotTrellisView)) {
        log::error!("[gpui-plot-test] could not open trellis window: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_graph_type_builds_plot_window_preview() {
        for graph_type in GraphType::ALL {
            let plot = build_plot(graph_type);
            let svg = plot.to_svg(320.0, 240.0);
            assert!(
                svg.starts_with("<svg") && svg.ends_with("</svg>"),
                "{graph_type:?} produced invalid preview SVG"
            );
            if is_3d_graph_type(graph_type) {
                for axis in ["X", "Y", "Z"] {
                    assert!(
                        svg.contains(&format!(">{axis}</text>")),
                        "{graph_type:?} missing {axis} axis in preview SVG"
                    );
                }
            } else if matches!(graph_type, GraphType::Pie3D | GraphType::Donut3D) {
                assert!(
                    !svg.contains(">X</text>"),
                    "{graph_type:?} should not draw axes"
                );
            }
        }
    }
}
