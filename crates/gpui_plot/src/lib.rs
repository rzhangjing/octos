#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! 一个独立的 GPUI 原生绘图库。
//!
//! 数据模型、坐标变换和 Shape IR 位于 `gpui_plot_core`；本 crate 只负责
//! 把 Shape IR 绘制到 GPUI，以及处理 GPUI 输入和 Plot 生命周期。

mod axis;
mod data_plot;
mod element;
mod export;
mod graph_page;
mod legend;
mod legend_layout;
mod paint;
mod pdf;
mod plot;
mod plot_layout;
mod theme;

pub use axis::{Axis, AxisFormatter};
pub use data_plot::DataPlot;
pub use ecolor::Color32;
pub use element::PlotElement;
pub use export::svg;
pub use graph_page::{GraphPage, Layer, NormalizedRect, PageLayout, Template};
pub use legend::{Legend, LegendPosition};
pub use plot::{Plot, PlotAreaAlignment, PlotInteractions, PlotUi, SharedXAxis, SharedYAxis};
pub use theme::PlotTheme;

pub use gpui_plot_core::{
    Axes3DStyle, AxisSide, ColumnRef, ColumnRole, ColumnValues, DataColumn, DataTable,
    GraphCategory, GraphType, ImageData, Mapping, Matrix, MatrixBook, MatrixSheet, PlotBounds,
    PlotError, PlotHit, PlotItem, PlotPoint, PlotPoints, PlotShape, PlotStroke, PlotTransform,
    Project, Selection, TextAlign, Workbook, Worksheet,
    items::{
        alluvial::Alluvial,
        andrews::Andrews,
        area::Area,
        arrows::{Arrow, Arrows},
        bar_chart::{Bar, BarChart},
        bars3d::Bars3D,
        box_plot::{BoxElem, BoxPlot},
        bubble_matrix::BubbleMatrix,
        bullet::Bullet,
        candlestick::{Candlestick, Ohlc},
        chord::Chord,
        cluster::ClusterPlot,
        contour::Contour,
        dendrogram::Dendrogram,
        density_dots::DensityDots,
        durov::Durov,
        filled_area::FilledArea,
        floating_bars3d::FloatingBars3D,
        floating_column::{FloatingColumn, RangeBar},
        function3d::Function3D,
        gantt::{Gantt, GanttTask},
        grouped_bar::GroupedBarChart,
        heatmap::Heatmap,
        histogram::Histogram,
        histogram_distribution::HistogramDistribution,
        kite::KiteDiagram,
        line::{Line, LineMode},
        line3d::Line3D,
        lollipop::Lollipop,
        network::{Network, NetworkEdge, NetworkNode},
        parallel::Parallel,
        parametric3d::Parametric3D,
        pie::Pie,
        pie3d::Pie3D,
        piper::Piper,
        plot_image::PlotImage,
        points::Points,
        polar::PolarLine,
        polar_bar::PolarBar,
        polar_bubble::PolarBubble,
        polar_contour::PolarContour,
        polar_heatmap::PolarHeatmap,
        polygon::Polygon,
        qq_plot::QQPlot,
        radar::Radar,
        reference::{HLine, Span, VLine},
        ribbon3d::Ribbon3D,
        ridgeline::Ridgeline,
        right_axis::RightAxis,
        row_line::RowLine,
        rug::{Rug, RugAxis},
        sankey::Sankey,
        scatter3d::Scatter3D,
        selection_highlight::SelectionHighlight,
        smith::SmithChart,
        stacked_area::StackedArea,
        stacked_bar::StackedBarChart,
        stacked_bars3d::StackedBars3D,
        stacked_bridge::StackedBridge,
        stacked_heatmap3d::StackedHeatmap3D,
        stacked_histogram::{StackedHistogram, StackedHistogramMode},
        stiff::Stiff,
        sunburst::Sunburst,
        surface3d::Surface3D,
        ternary::Ternary,
        ternary3d::Ternary3D,
        text::Text,
        top_axis::TopAxis,
        treemap::Treemap,
        vector3d::{Vector3, Vector3D},
        violin::Violin,
        waterfall::Waterfall,
        waterfall3d::Waterfall3D,
        windrose::Windrose,
    },
};
