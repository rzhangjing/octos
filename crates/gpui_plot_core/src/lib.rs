#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! GPUI 原生绘图的纯数据、坐标变换和图元协议。
//!
//! 这里不依赖 GPUI；`gpui_plot` 负责把这些 Shape IR 转成 GPUI 的
//! Path / PaintQuad / 文本元素。纯核心可以独立测试，也便于以后移植
//! egui_plot 的算法。

pub mod bounds;
pub mod data;
pub mod data_table;
mod error;
pub mod graph;
pub mod image;
pub mod io;
pub mod item;
pub mod matrix;
pub mod page_layout;
pub mod project;
pub mod selection;
pub mod shape;
pub mod transform;

pub use error::PlotError;

/// 内置图元类型。
pub mod items {
    pub mod alluvial;
    pub mod andrews;
    pub mod area;
    pub mod arrows;
    pub(crate) mod axes3d;
    pub mod bar_chart;
    pub mod bars3d;
    pub mod box_plot;
    pub mod bubble_matrix;
    pub mod bullet;
    pub mod candlestick;
    pub mod chord;
    pub mod cluster;
    pub mod contour;
    pub mod dendrogram;
    pub mod density_dots;
    pub mod durov;
    pub mod filled_area;
    pub mod floating_bars3d;
    pub mod floating_column;
    pub mod function3d;
    pub mod gantt;
    pub mod grouped_bar;
    pub mod heatmap;
    pub mod histogram;
    pub mod histogram_distribution;
    pub mod kite;
    pub mod line;
    pub mod line3d;
    pub mod lollipop;
    pub mod network;
    pub mod parallel;
    pub mod parametric3d;
    pub mod pie;
    pub mod pie3d;
    pub mod piper;
    pub mod plot_image;
    pub mod points;
    pub mod polar;
    pub mod polar_bar;
    pub mod polar_bubble;
    pub mod polar_contour;
    pub mod polar_heatmap;
    pub mod polygon;
    pub mod qq_plot;
    pub mod radar;
    pub mod reference;
    pub mod ribbon3d;
    pub mod ridgeline;
    pub mod right_axis;
    pub mod row_line;
    pub mod rug;
    pub mod sankey;
    pub mod scatter3d;
    pub mod selection_highlight;
    pub mod smith;
    pub mod stacked_area;
    pub mod stacked_bar;
    pub mod stacked_bars3d;
    pub mod stacked_bridge;
    pub mod stacked_heatmap3d;
    pub mod stacked_histogram;
    pub mod stiff;
    pub mod sunburst;
    pub mod surface3d;
    pub mod ternary;
    pub mod ternary3d;
    pub mod text;
    pub mod top_axis;
    pub mod treemap;
    pub mod vector3d;
    pub mod violin;
    pub mod waterfall;
    pub mod waterfall3d;
    pub mod windrose;
}

pub use bounds::PlotBounds;
pub use data::{PlotPoint, PlotPoints};
pub use data_table::{ColumnRef, ColumnRole, ColumnValues, DataColumn, DataTable, Mapping};
pub use graph::{GraphCategory, GraphType};
pub use image::ImageData;
pub use item::{Axes3DStyle, AxisSide, PlotHit, PlotItem};
pub use matrix::Matrix;
pub use page_layout::{NormalizedRect, PageLayout, Template};
pub use project::{MatrixBook, MatrixSheet, Project, Workbook, Worksheet};
pub use selection::Selection;
pub use shape::{PlotShape, PlotStroke, TextAlign};
pub use transform::PlotTransform;
