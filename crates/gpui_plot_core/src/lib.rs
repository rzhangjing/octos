//! GPUI 原生绘图的纯数据、坐标变换和图元协议。
//!
//! 这里不依赖 GPUI；`gpui_plot` 负责把这些 Shape IR 转成 GPUI 的
//! Path / PaintQuad / 文本元素。纯核心可以独立测试，也便于以后移植
//! egui_plot 的算法。

pub mod bounds;
pub mod data;
pub mod item;
pub mod shape;
pub mod transform;

pub mod items {
    pub mod arrows;
    pub mod bar_chart;
    pub mod box_plot;
    pub mod filled_area;
    pub mod heatmap;
    pub mod line;
    pub mod plot_image;
    pub mod points;
    pub mod polygon;
    pub mod reference;
    pub mod text;
}

pub use bounds::PlotBounds;
pub use data::{PlotPoint, PlotPoints};
pub use item::PlotItem;
pub use shape::{PlotShape, PlotStroke, TextAlign};
pub use transform::PlotTransform;
