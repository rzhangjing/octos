//! 一个独立的 GPUI 原生绘图库。
//!
//! 数据模型、坐标变换和 Shape IR 位于 `gpui_plot_core`；本 crate 只负责
//! 把 Shape IR 绘制到 GPUI，以及处理 GPUI 输入和 Plot 生命周期。

mod axis;
mod element;
mod paint;
mod plot;
mod theme;

pub use axis::{Axis, AxisFormatter};
pub use ecolor::Color32;
pub use element::PlotElement;
pub use plot::{Plot, PlotInteractions, PlotUi};
pub use theme::PlotTheme;

pub use gpui_plot_core::{
    PlotBounds, PlotItem, PlotPoint, PlotPoints, PlotShape, PlotStroke, PlotTransform, TextAlign,
    items::{
        arrows::{Arrow, Arrows},
        bar_chart::{Bar, BarChart},
        box_plot::{BoxElem, BoxPlot},
        filled_area::FilledArea,
        heatmap::Heatmap,
        line::Line,
        plot_image::PlotImage,
        points::Points,
        polygon::Polygon,
        reference::{HLine, Span, VLine},
        text::Text,
    },
};
