//! 最小 GPUI 原生绘图示例。
//!
//! 运行：
//! `cargo run -p gpui_plot --example basic`

use std::sync::Arc;

use gpui::{
    App, Bounds, Context, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;
use gpui_plot::{Axis, Line, Plot, PlotPoint, PlotPoints, PlotTheme, Points};

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let line_data: Arc<[PlotPoint]> = (0..200)
            .map(|index| {
                let x = index as f64 / 20.0;
                PlotPoint::new(x, x.sin() * 2.0 + x * 0.3)
            })
            .collect::<Vec<_>>()
            .into();
        let points: Arc<[PlotPoint]> = (0..20)
            .map(|index| {
                let x = index as f64 / 3.0;
                PlotPoint::new(x, (x * 1.7).cos() * 1.5)
            })
            .collect::<Vec<_>>()
            .into();

        div().size_full().bg(gpui::rgb(0x1e1e1e)).child(
            Plot::new("basic-plot")
                .theme(PlotTheme::dark())
                .x_axis(Axis::linear().label("X").ticks(6))
                .y_axis(Axis::linear().label("Y").ticks(6))
                .build(|plot| {
                    plot.line(Line::new(PlotPoints::shared(line_data)).name("sin"));
                    plot.points(Points::new(PlotPoints::shared(points)).name("samples"));
                }),
        )
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(960.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Demo),
        )
        .unwrap();
        cx.activate(true);
    });
}
