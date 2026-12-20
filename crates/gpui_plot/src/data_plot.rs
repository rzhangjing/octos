//! 高层 DataPlot：从 DataTable + Mapping 生成 Plot。

use std::sync::Arc;

use ecolor::Color32;
use gpui_plot_core::{
    ColumnRef, ColumnRole, DataTable, GraphType, ImageData, Mapping, Matrix, PlotBounds, PlotPoint,
    PlotPoints, TextAlign,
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
        treemap::Treemap,
        vector3d::{Vector3, Vector3D},
        violin::Violin,
        waterfall::Waterfall,
        waterfall3d::Waterfall3D,
        windrose::Windrose,
    },
};

use crate::{Plot, PlotElement, PlotTheme, PlotUi};

/// 从表格构建数据图。
pub struct DataPlot {
    id: String,
    graph_type: GraphType,
    table: Option<Arc<DataTable>>,
    matrix: Option<Arc<Matrix>>,
    image: Option<Arc<ImageData>>,
    mapping: Mapping,
    lower: Option<ColumnRef>,
    upper: Option<ColumnRef>,
    ohlc: Option<[ColumnRef; 4]>,
    ternary: Option<[ColumnRef; 3]>,
    bounds: Option<PlotBounds>,
}

impl DataPlot {
    /// 创建数据图。
    pub fn new(graph_type: GraphType) -> Self {
        Self {
            id: format!("data-{}", graph_type.element_id()),
            graph_type,
            table: None,
            matrix: None,
            image: None,
            mapping: Mapping::new(),
            lower: None,
            upper: None,
            ohlc: None,
            ternary: None,
            bounds: None,
        }
    }

    /// 设置 GPUI ElementId。
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// 设置数据表。
    pub fn from_table(mut self, table: impl Into<Arc<DataTable>>) -> Self {
        self.table = Some(table.into());
        self
    }

    /// 设置矩阵数据。
    pub fn from_matrix(mut self, matrix: impl Into<Arc<Matrix>>) -> Self {
        self.matrix = Some(matrix.into());
        self
    }

    /// 设置图像数据。
    pub fn from_image(mut self, image: impl Into<Arc<ImageData>>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// 设置字段映射。
    pub fn mapping(mut self, mapping: Mapping) -> Self {
        self.mapping = mapping;
        self
    }

    /// 设置 X 列。
    pub fn x(mut self, name: impl Into<String>) -> Self {
        self.mapping.x = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y 列。
    pub fn y(mut self, name: impl Into<String>) -> Self {
        self.mapping.y = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y 误差列。
    pub fn error_y(mut self, name: impl Into<String>) -> Self {
        self.mapping.error_y = Some(ColumnRef::new(name));
        self
    }

    /// 设置标签列。
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.mapping.label = Some(ColumnRef::new(name));
        self
    }

    /// 设置分组列。
    pub fn group(mut self, name: impl Into<String>) -> Self {
        self.mapping.group = Some(ColumnRef::new(name));
        self
    }

    /// 设置颜色映射列。
    pub fn color(mut self, name: impl Into<String>) -> Self {
        self.mapping.color = Some(ColumnRef::new(name));
        self
    }

    /// 设置尺寸映射列。
    pub fn size(mut self, name: impl Into<String>) -> Self {
        self.mapping.size = Some(ColumnRef::new(name));
        self
    }

    /// 设置填充区域的下边界列。
    pub fn lower(mut self, name: impl Into<String>) -> Self {
        self.lower = Some(ColumnRef::new(name));
        self
    }

    /// 设置区间上界列。
    pub fn upper(mut self, name: impl Into<String>) -> Self {
        self.upper = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Z 列。
    pub fn z(mut self, name: impl Into<String>) -> Self {
        self.mapping.z = Some(ColumnRef::new(name));
        self
    }

    /// 设置 OHLC 四列。
    pub fn ohlc(
        mut self,
        open: impl Into<String>,
        high: impl Into<String>,
        low: impl Into<String>,
        close: impl Into<String>,
    ) -> Self {
        self.ohlc = Some([
            ColumnRef::new(open),
            ColumnRef::new(high),
            ColumnRef::new(low),
            ColumnRef::new(close),
        ]);
        self
    }

    /// 设置三元图三列 A/B/C。
    pub fn ternary(
        mut self,
        a: impl Into<String>,
        b: impl Into<String>,
        c: impl Into<String>,
    ) -> Self {
        self.ternary = Some([ColumnRef::new(a), ColumnRef::new(b), ColumnRef::new(c)]);
        self
    }

    /// 设置显式范围。
    pub fn bounds(mut self, bounds: PlotBounds) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// 图型。
    pub fn graph_type(&self) -> GraphType {
        self.graph_type
    }

    fn y_column<'a>(&self, table: &'a DataTable) -> Option<&'a [f64]> {
        if let Some(y) = &self.mapping.y {
            table.f64(&y.0)
        } else {
            table
                .column_by_role(ColumnRole::Y)
                .and_then(|column| column.values.as_f64())
        }
    }

    fn x_column(&self, table: &DataTable, len: usize) -> Vec<f64> {
        if let Some(x) = &self.mapping.x {
            if let Some(values) = table.f64(&x.0) {
                return values.to_vec();
            }
        }
        (0..len).map(|index| index as f64).collect()
    }

    fn grouped_error_columns(
        &self,
        table: &DataTable,
        series_count: usize,
    ) -> Result<Vec<Vec<f64>>, String> {
        let error_columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::ErrorY && !column.values.is_empty())
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        if error_columns.is_empty() {
            return Err("grouped error bars require an ErrorY column".into());
        }
        if error_columns.len() == series_count {
            Ok(error_columns)
        } else if error_columns.len() == 1 {
            Ok(vec![error_columns[0].clone(); series_count])
        } else {
            Err("grouped error bars require one ErrorY column or one per Y series".into())
        }
    }

    fn grouped_error_x_columns(
        &self,
        table: &DataTable,
        series_count: usize,
    ) -> Result<Vec<Vec<f64>>, String> {
        let error_columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::ErrorX && !column.values.is_empty())
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        if error_columns.is_empty() {
            return Err("grouped error bars require an ErrorX column".into());
        }
        if error_columns.len() == series_count {
            Ok(error_columns)
        } else if error_columns.len() == 1 {
            Ok(vec![error_columns[0].clone(); series_count])
        } else {
            Err("grouped error bars require one ErrorX column or one per Y series".into())
        }
    }

    fn points(&self, table: &DataTable) -> Option<PlotPoints> {
        let y = self.y_column(table)?;
        let x = self.x_column(table, y.len());
        let points = x
            .into_iter()
            .zip(y.iter().copied())
            .map(|(x, y)| PlotPoint::new(x, y))
            .collect::<Vec<_>>();
        Some(PlotPoints::from(points))
    }

    fn colors(&self, table: &DataTable, len: usize) -> Option<Arc<[Color32]>> {
        let values = self
            .mapping
            .color
            .as_ref()
            .and_then(|column| table.f64(&column.0))?;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for value in values.iter().copied().filter(|value| value.is_finite()) {
            min = min.min(value);
            max = max.max(value);
        }
        if !min.is_finite() || !max.is_finite() {
            return None;
        }
        let colors = (0..len)
            .map(|index| {
                let value = values.get(index).copied().unwrap_or(min);
                let t = if max > min {
                    ((value - min) / (max - min)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                lerp_color(
                    Color32::from_rgb(48, 72, 112),
                    Color32::from_rgb(100, 190, 255),
                    t as f32,
                )
            })
            .collect::<Vec<_>>();
        Some(colors.into())
    }

    fn sizes(&self, table: &DataTable, len: usize) -> Option<Arc<[f32]>> {
        let values = self
            .mapping
            .size
            .as_ref()
            .and_then(|column| table.f64(&column.0))?;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for value in values.iter().copied().filter(|value| value.is_finite()) {
            min = min.min(value);
            max = max.max(value);
        }
        if !min.is_finite() || !max.is_finite() {
            return None;
        }
        let sizes = (0..len)
            .map(|index| {
                let value = values.get(index).copied().unwrap_or(min);
                let t = if max > min {
                    ((value - min) / (max - min)).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                (3.0 + 7.0 * t) as f32
            })
            .collect::<Vec<_>>();
        Some(sizes.into())
    }

    fn labels(&self, table: &DataTable, len: usize) -> Option<Vec<String>> {
        let column = self.mapping.label.as_ref()?;
        let values = table.column(&column.0)?;
        let labels = (0..len)
            .map(|index| {
                values
                    .values
                    .as_strings()
                    .and_then(|strings| strings.get(index).cloned())
                    .or_else(|| {
                        values
                            .values
                            .as_f64()
                            .and_then(|numbers| numbers.get(index))
                            .map(|value| format!("{value:.2}"))
                    })
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();
        Some(labels)
    }

    fn build_items(
        &self,
        table: Option<&DataTable>,
        matrix: Option<&Matrix>,
        plot: &mut PlotUi,
    ) -> Result<(), String> {
        if self.graph_type == GraphType::Function3D {
            plot.function3d(Function3D::new(|x, y| x.sin() * y.cos()).name(self.graph_type.name()));
            return Ok(());
        }
        if self.graph_type == GraphType::Parametric3D {
            plot.parametric3d(
                Parametric3D::new(|u, v| {
                    let radius = 1.0 + 0.35 * (3.0 * v).cos();
                    (radius * u.cos(), radius * u.sin(), 0.35 * (3.0 * v).sin())
                })
                .resolution(40)
                .name(self.graph_type.name()),
            );
            return Ok(());
        }
        if self.graph_type == GraphType::PlotImage {
            let image = self
                .image
                .clone()
                .map(|image| (*image).clone())
                .or_else(|| matrix.map(Matrix::to_image))
                .ok_or("PlotImage requires image or matrix data")?;
            plot.image(
                PlotImage::new(
                    PlotPoint::new(0.0, 0.0),
                    image.width as f64,
                    image.height as f64,
                )
                .image(image),
            );
            return Ok(());
        }
        if matches!(
            self.graph_type,
            GraphType::Heatmap
                | GraphType::HeatmapLabels
                | GraphType::BubbleMatrix
                | GraphType::PolarHeatmap
                | GraphType::PolarHeatmapContour
                | GraphType::PolarHeatmapScatter
                | GraphType::PolarContour
                | GraphType::PolarContourScatter
                | GraphType::Windrose
                | GraphType::ContourColorFill
                | GraphType::ContourLabels
                | GraphType::ContourLines
                | GraphType::ContourProfile
                | GraphType::ColorMapSurface3D
                | GraphType::ColorMapSurfaceContour
                | GraphType::Wireframe3D
                | GraphType::Scatter3D
                | GraphType::Bubble3D
                | GraphType::Bubble3DDrop
                | GraphType::Bubble3DError
                | GraphType::Bubble3DErrorDrop
                | GraphType::Scatter3DDrop
                | GraphType::Scatter3DError
                | GraphType::Scatter3DErrorDrop
                | GraphType::Line3D
                | GraphType::Line3DSymbol
                | GraphType::Line3DError
                | GraphType::Line3DErrorDrop
                | GraphType::Line3DDrop
                | GraphType::Line3DSymbolError
                | GraphType::Line3DSymbolDrop
                | GraphType::Line3DSymbolErrorDrop
                | GraphType::Bars3D
                | GraphType::Bars3DError
                | GraphType::Bars3DDrop
                | GraphType::Bars3DErrorDrop
                | GraphType::Column3D
                | GraphType::Column3DError
                | GraphType::Column3DDrop
                | GraphType::Column3DErrorDrop
                | GraphType::StackedBars3D
                | GraphType::StackedBars3D100
                | GraphType::Waterfall3D
                | GraphType::Area3D
                | GraphType::StackedArea3D
                | GraphType::StackedArea3D100
                | GraphType::Ribbon3D
                | GraphType::Walls3D
        ) {
            let matrix = matrix.ok_or("matrix graph requires Matrix data")?;
            if self.graph_type == GraphType::Heatmap {
                plot.heatmap(
                    Heatmap::new(matrix.z.clone())
                        .colors(
                            Color32::from_rgb(24, 38, 64),
                            Color32::from_rgb(100, 190, 255),
                        )
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::HeatmapLabels {
                plot.heatmap(
                    Heatmap::new(matrix.z.clone())
                        .labels(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::BubbleMatrix {
                plot.bubble_matrix(BubbleMatrix::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::PolarHeatmap {
                plot.polar_heatmap(PolarHeatmap::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::PolarHeatmapContour {
                plot.polar_heatmap(PolarHeatmap::new(matrix.clone()).name("polar heatmap"));
                plot.polar_contour(PolarContour::new(matrix.clone()).name("polar contour"));
            } else if self.graph_type == GraphType::PolarHeatmapScatter {
                plot.polar_heatmap(PolarHeatmap::new(matrix.clone()).name("polar heatmap"));
                let points = polar_matrix_points(&matrix);
                plot.polar_line(
                    PolarLine::new(points)
                        .line(false)
                        .markers(true)
                        .name("scatter"),
                );
            } else if self.graph_type == GraphType::PolarContour {
                plot.polar_contour(PolarContour::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::PolarContourScatter {
                plot.polar_contour(PolarContour::new(matrix.clone()).name("polar contour"));
                let points = polar_matrix_points(&matrix);
                plot.polar_line(
                    PolarLine::new(points)
                        .line(false)
                        .markers(true)
                        .name("scatter"),
                );
            } else if self.graph_type == GraphType::ContourColorFill
                || self.graph_type == GraphType::ContourLabels
                || self.graph_type == GraphType::ContourLines
            {
                let mut contour = Contour::new(matrix.clone()).levels(8);
                if self.graph_type == GraphType::ContourLabels {
                    contour = contour.labels(true);
                }
                if self.graph_type == GraphType::ContourLines {
                    contour = contour.fill(false);
                }
                plot.contour(contour.name(self.graph_type.name()));
            } else if self.graph_type == GraphType::ContourProfile {
                let row = matrix.rows() / 2;
                let points = (0..matrix.columns())
                    .filter_map(|column| {
                        let z = matrix.z.get(row)?.get(column).copied()?;
                        let x = matrix.x.get(column).copied().unwrap_or(column as f64);
                        Some(PlotPoint::new(x, z))
                    })
                    .collect::<Vec<_>>();
                plot.line(Line::new(points).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::ColorMapSurface3D {
                plot.surface3d(Surface3D::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::ColorMapSurfaceContour {
                plot.surface3d(
                    Surface3D::new(matrix.clone())
                        .projection(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Windrose {
                plot.windrose(Windrose::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Wireframe3D {
                plot.surface3d(
                    Surface3D::new(matrix.clone())
                        .filled(false)
                        .wireframe(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Scatter3D {
                plot.scatter3d(Scatter3D::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Bubble3D {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .bubble(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Bubble3DDrop {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .bubble(true)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Bubble3DError {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .bubble(true)
                        .error_z(0.3)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Bubble3DErrorDrop {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .bubble(true)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Scatter3DDrop {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Scatter3DError {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .error_z(0.3)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Scatter3DErrorDrop {
                plot.scatter3d(
                    Scatter3D::new(matrix.clone())
                        .error_z(0.3)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Bars3D {
                plot.bars3d(Bars3D::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Bars3DError {
                plot.bars3d(
                    Bars3D::new(matrix.clone())
                        .error_z(0.3)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Bars3DDrop {
                plot.bars3d(
                    Bars3D::new(matrix.clone())
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Bars3DErrorDrop {
                plot.bars3d(
                    Bars3D::new(matrix.clone())
                        .error_z(0.3)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Column3D {
                plot.bars3d(Bars3D::new(matrix.transposed()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Column3DError {
                plot.bars3d(
                    Bars3D::new(matrix.transposed())
                        .error_z(0.3)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Column3DDrop {
                plot.bars3d(
                    Bars3D::new(matrix.transposed())
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Column3DErrorDrop {
                plot.bars3d(
                    Bars3D::new(matrix.transposed())
                        .error_z(0.3)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::StackedBars3D {
                plot.stacked_bars3d(
                    StackedBars3D::new(matrix.clone()).name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::StackedBars3D100 {
                let columns = matrix.columns();
                let rows = matrix.rows();
                let mut totals = vec![0.0_f64; columns];
                for column in 0..columns {
                    for row in 0..rows {
                        totals[column] += matrix
                            .z
                            .get(row)
                            .and_then(|values| values.get(column))
                            .copied()
                            .unwrap_or(0.0);
                    }
                }
                let normalized = (0..rows)
                    .map(|row| {
                        (0..columns)
                            .map(|column| {
                                let value = matrix
                                    .z
                                    .get(row)
                                    .and_then(|values| values.get(column))
                                    .copied()
                                    .unwrap_or(0.0);
                                if totals[column] != 0.0 {
                                    value / totals[column] * 100.0
                                } else {
                                    0.0
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let normalized = Matrix::with_xy(normalized, matrix.x.clone(), matrix.y.clone());
                plot.stacked_bars3d(StackedBars3D::new(normalized).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Waterfall3D {
                plot.waterfall3d(Waterfall3D::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Area3D {
                plot.waterfall3d(Waterfall3D::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::StackedArea3D {
                let columns = matrix.columns();
                let rows = matrix.rows();
                let mut cumulative = vec![0.0_f64; columns];
                let stacked = (0..rows)
                    .map(|row| {
                        (0..columns)
                            .map(|column| {
                                let value = matrix
                                    .z
                                    .get(row)
                                    .and_then(|values| values.get(column))
                                    .copied()
                                    .unwrap_or(0.0);
                                cumulative[column] += value;
                                cumulative[column]
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let stacked = Matrix::with_xy(stacked, matrix.x.clone(), matrix.y.clone());
                plot.waterfall3d(Waterfall3D::new(stacked).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::StackedArea3D100 {
                let columns = matrix.columns();
                let rows = matrix.rows();
                let mut totals = vec![0.0_f64; columns];
                for column in 0..columns {
                    for row in 0..rows {
                        totals[column] += matrix
                            .z
                            .get(row)
                            .and_then(|values| values.get(column))
                            .copied()
                            .unwrap_or(0.0);
                    }
                }
                let mut cumulative = vec![0.0_f64; columns];
                let stacked = (0..rows)
                    .map(|row| {
                        (0..columns)
                            .map(|column| {
                                let value = matrix
                                    .z
                                    .get(row)
                                    .and_then(|values| values.get(column))
                                    .copied()
                                    .unwrap_or(0.0);
                                if totals[column] != 0.0 {
                                    cumulative[column] += value / totals[column] * 100.0;
                                }
                                cumulative[column]
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let stacked = Matrix::with_xy(stacked, matrix.x.clone(), matrix.y.clone());
                plot.waterfall3d(Waterfall3D::new(stacked).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Ribbon3D {
                plot.ribbon3d(Ribbon3D::new(matrix.clone()).name(self.graph_type.name()));
            } else if self.graph_type == GraphType::Walls3D {
                plot.waterfall3d(
                    Waterfall3D::new(matrix.transposed()).name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DSymbol {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .markers(3.0)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DError {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .error_z(0.3)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DErrorDrop {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .error_z(0.3)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DDrop {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DSymbolError {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .markers(3.0)
                        .error_z(0.3)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DSymbolDrop {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .markers(3.0)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else if self.graph_type == GraphType::Line3DSymbolErrorDrop {
                plot.line3d(
                    Line3D::new(matrix.clone())
                        .markers(3.0)
                        .error_z(0.3)
                        .drop_lines(true)
                        .name(self.graph_type.name()),
                );
            } else {
                plot.line3d(Line3D::new(matrix.clone()).name(self.graph_type.name()));
            }
            return Ok(());
        }
        let table = table.ok_or("DataPlot requires a table")?;
        match self.graph_type {
            GraphType::Line
            | GraphType::LineSymbol
            | GraphType::LineErrorY
            | GraphType::LineErrorX
            | GraphType::LineErrorXY
            | GraphType::HorizontalStep
            | GraphType::VerticalStep
            | GraphType::Spline => {
                let points = self.points(table).ok_or("Line requires an X/Y column")?;
                let mut line = Line::new(points).name(self.graph_type.name());
                if self.graph_type == GraphType::LineSymbol {
                    line = line.markers(3.0);
                }
                if self.graph_type == GraphType::HorizontalStep {
                    line = line.mode(LineMode::HorizontalStep);
                }
                if self.graph_type == GraphType::VerticalStep {
                    line = line.mode(LineMode::VerticalStep);
                }
                if self.graph_type == GraphType::Spline {
                    line = line.mode(LineMode::Spline);
                }
                if let Some(error) = &self.mapping.error_y {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    line = line.error_y(values.to_vec());
                }
                if let Some(error) = &self.mapping.error_x {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    line = line.error_x(values.to_vec());
                }
                plot.line(line);
            }
            GraphType::BinnedScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("BinnedScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let count = x.len().min(y.len());
                let mut pairs = (0..count)
                    .filter_map(|index| {
                        let (x, y) = (x[index], y[index]);
                        (x.is_finite() && y.is_finite()).then_some((x, y))
                    })
                    .collect::<Vec<_>>();
                if pairs.is_empty() {
                    return Err("BinnedScatter requires finite data".into());
                }
                pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let min_x = pairs.first().map(|pair| pair.0).unwrap_or(0.0);
                let max_x = pairs.last().map(|pair| pair.0).unwrap_or(1.0);
                let bins = 20usize;
                let span = if max_x > min_x { max_x - min_x } else { 1.0 };
                let mut sum = vec![0.0; bins];
                let mut counts = vec![0usize; bins];
                for (x, y) in pairs {
                    let bin = ((x - min_x) / span * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[bin] += y;
                    counts[bin] += 1;
                }
                let points = (0..bins)
                    .filter_map(|bin| {
                        (counts[bin] > 0).then_some(PlotPoint::new(
                            min_x + span * (bin as f64 + 0.5) / bins as f64,
                            sum[bin] / counts[bin] as f64,
                        ))
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name(self.graph_type.name()));
            }
            GraphType::Scatter
            | GraphType::ScatterErrorY
            | GraphType::ScatterErrorX
            | GraphType::ScatterErrorXY
            | GraphType::Bubble
            | GraphType::BubbleErrorY
            | GraphType::BubbleErrorX
            | GraphType::BubbleErrorXY
            | GraphType::ColorMappedScatter
            | GraphType::ColorMappedBubble => {
                let points = self.points(table).ok_or("Scatter requires an X/Y column")?;
                let mut points = Points::new(points).name(self.graph_type.name());
                let len = table.len();
                if let Some(error) = &self.mapping.error_y {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    points = points.error_y(values.to_vec());
                }
                if let Some(error) = &self.mapping.error_x {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    points = points.error_x(values.to_vec());
                }
                if matches!(
                    self.graph_type,
                    GraphType::Bubble
                        | GraphType::BubbleErrorY
                        | GraphType::BubbleErrorX
                        | GraphType::BubbleErrorXY
                        | GraphType::ColorMappedBubble
                ) {
                    if let Some(sizes) = self.sizes(table, len) {
                        points = points.sizes(sizes);
                    }
                }
                if matches!(
                    self.graph_type,
                    GraphType::ColorMappedScatter | GraphType::ColorMappedBubble
                ) {
                    if let Some(colors) = self.colors(table, len) {
                        points = points.colors(colors);
                    }
                }
                plot.points(points);
            }
            GraphType::Column | GraphType::ColumnLabel | GraphType::ColumnErrorY => {
                let y = self.y_column(table).ok_or("Column requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62))
                    .collect::<Vec<_>>();
                let mut chart = BarChart::new(bars).name(self.graph_type.name());
                if self.graph_type == GraphType::ColumnLabel {
                    let labels = self.labels(table, y.len()).unwrap_or_else(|| {
                        y.iter()
                            .map(|value| format!("{value:.2}"))
                            .collect::<Vec<_>>()
                    });
                    chart = chart.labels(labels);
                }
                if self.graph_type == GraphType::ColumnErrorY {
                    let error = self
                        .mapping
                        .error_y
                        .as_ref()
                        .ok_or("ColumnErrorY requires .error_y()")?;
                    let error = table.f64(&error.0).ok_or("missing error column")?;
                    chart = chart.error_y(error.to_vec());
                }
                plot.bar_chart(chart);
            }
            GraphType::ColumnLine | GraphType::ColumnLineSymbol => {
                let y_columns = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                let first = y_columns.first().ok_or("ColumnLine requires Y columns")?;
                let second = y_columns.get(1).unwrap_or(first);
                let bars = first
                    .iter()
                    .enumerate()
                    .map(|(index, value)| Bar::new(index as f64 + 0.5, *value, 0.62));
                plot.bar_chart(BarChart::new(bars).name("columns"));
                let line = second
                    .iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64 + 0.5, *value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("line");
                if self.graph_type == GraphType::ColumnLineSymbol {
                    line = line.markers(3.0);
                }
                plot.line(line);
            }
            GraphType::ColumnScatter
            | GraphType::ColumnScatterLine
            | GraphType::ColumnScatterLineSymbol => {
                let y = self
                    .y_column(table)
                    .ok_or("ColumnScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                plot.bar_chart(BarChart::new(bars).name("columns"));
                let points = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| PlotPoint::new(x, y))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::ColumnScatterLine | GraphType::ColumnScatterLineSymbol
                ) {
                    let line = x
                        .iter()
                        .copied()
                        .zip(y.iter().copied())
                        .map(|(x, y)| PlotPoint::new(x, y))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if self.graph_type == GraphType::ColumnScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::BarScatter | GraphType::BarScatterLine | GraphType::BarScatterLineSymbol => {
                let y = self
                    .y_column(table)
                    .ok_or("BarScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                plot.bar_chart(BarChart::new(bars).horizontal(true).name("bars"));
                let points = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| PlotPoint::new(y, x))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::BarScatterLine | GraphType::BarScatterLineSymbol
                ) {
                    let line = x
                        .iter()
                        .copied()
                        .zip(y.iter().copied())
                        .map(|(x, y)| PlotPoint::new(y, x))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if self.graph_type == GraphType::BarScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::ColumnError => {
                let y = self
                    .y_column(table)
                    .ok_or("ColumnError requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                let error = self
                    .mapping
                    .error_y
                    .as_ref()
                    .and_then(|error| table.f64(&error.0))
                    .ok_or("ColumnError requires .error_y()")?;
                plot.bar_chart(
                    BarChart::new(bars)
                        .horizontal(false)
                        .error_y(error.to_vec())
                        .name(self.graph_type.name()),
                );
            }
            GraphType::BarLabel => {
                let y = self.y_column(table).ok_or("BarLabel requires a Y column")?;
                let x = self.x_column(table, y.len());
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next()
                    .map(|values| values.iter().cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                plot.bar_chart(
                    BarChart::new(bars)
                        .horizontal(true)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::DoubleY => {
                let y_columns = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                let first = y_columns.first().ok_or("DoubleY requires Y columns")?;
                let second = y_columns.get(1).ok_or("DoubleY requires two Y columns")?;
                let count = first.len().min(second.len());
                let x = self.x_column(table, count);
                let primary = (0..count)
                    .map(|index| PlotPoint::new(x[index], first[index]))
                    .collect::<Vec<_>>();
                let secondary = (0..count)
                    .map(|index| PlotPoint::new(x[index], second[index]))
                    .collect::<Vec<_>>();
                plot.line(Line::new(primary).name("Y1"));
                let overlay = Plot::new("double-y-secondary")
                    .axes(false)
                    .background(false)
                    .build(|ui| {
                        ui.line(Line::new(secondary).name("Y2"));
                        ui.item(RightAxis::new());
                    });
                plot.overlay(overlay);
            }
            GraphType::StackedColumnLine | GraphType::StackedColumnLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedColumnLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.stacked_bar_chart(StackedBarChart::new(series).name(self.graph_type.name()));
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64, value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if self.graph_type == GraphType::StackedColumnLineSymbol {
                    line = line.markers(3.0);
                }
                plot.line(line);
            }
            GraphType::GroupedColumnLine
            | GraphType::GroupedColumnLineSymbol
            | GraphType::GroupedColumnErrorLine
            | GraphType::GroupedColumnErrorLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedColumnLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnErrorLine | GraphType::GroupedColumnErrorLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64, value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnLineSymbol | GraphType::GroupedColumnErrorLineSymbol
                ) {
                    line = line.markers(3.0);
                }
                plot.line(line);
            }
            GraphType::GroupedBarLine
            | GraphType::GroupedBarLineSymbol
            | GraphType::GroupedBarErrorLine
            | GraphType::GroupedBarErrorLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedBarLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedBarErrorLine | GraphType::GroupedBarErrorLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .horizontal(true)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(value, index as f64 + 0.5))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBarLineSymbol | GraphType::GroupedBarErrorLineSymbol
                ) {
                    line = line.markers(3.0);
                }
                plot.line(line);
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
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedLine requires Y columns".into());
                }
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedLineErrorY | GraphType::GroupedLineErrorXY
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let errors_x = if matches!(
                    self.graph_type,
                    GraphType::GroupedLineErrorX | GraphType::GroupedLineErrorXY
                ) {
                    self.grouped_error_x_columns(table, series.len())?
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
                        self.graph_type,
                        GraphType::GroupedLineSymbol
                            | GraphType::GroupedHorizontalStepSymbol
                            | GraphType::GroupedVerticalStepSymbol
                            | GraphType::GroupedSplineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedHorizontalStep | GraphType::GroupedHorizontalStepSymbol
                    ) {
                        line = line.mode(LineMode::HorizontalStep);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedVerticalStep | GraphType::GroupedVerticalStepSymbol
                    ) {
                        line = line.mode(LineMode::VerticalStep);
                    }
                    if matches!(
                        self.graph_type,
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
                    plot.line(line);
                }
            }
            GraphType::GroupedScatter
            | GraphType::GroupedScatterErrorY
            | GraphType::GroupedScatterErrorX
            | GraphType::GroupedScatterErrorXY
            | GraphType::GroupedScatterLine
            | GraphType::GroupedScatterErrorYLine
            | GraphType::GroupedScatterErrorXLine
            | GraphType::GroupedScatterErrorXYLine => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedScatter requires Y columns".into());
                }
                let errors_y = if matches!(
                    self.graph_type,
                    GraphType::GroupedScatterErrorY
                        | GraphType::GroupedScatterErrorXY
                        | GraphType::GroupedScatterErrorYLine
                        | GraphType::GroupedScatterErrorXYLine
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let errors_x = if matches!(
                    self.graph_type,
                    GraphType::GroupedScatterErrorX
                        | GraphType::GroupedScatterErrorXY
                        | GraphType::GroupedScatterErrorXLine
                        | GraphType::GroupedScatterErrorXYLine
                ) {
                    self.grouped_error_x_columns(table, series.len())?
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
                    plot.points(points);
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedScatterLine
                            | GraphType::GroupedScatterErrorYLine
                            | GraphType::GroupedScatterErrorXLine
                            | GraphType::GroupedScatterErrorXYLine
                    ) {
                        plot.line(
                            Line::new(line_points)
                                .name(format!("series {} line", series_index + 1)),
                        );
                    }
                }
            }
            GraphType::FunnelChart => {
                let values = self
                    .y_column(table)
                    .ok_or("FunnelChart requires a Y column")?;
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next()
                    .ok_or("FunnelChart requires a text/category column")?;
                let count = values.len().min(labels.len());
                let mut items = (0..count)
                    .filter_map(|index| {
                        let value = values[index];
                        value.is_finite().then_some((index, value))
                    })
                    .collect::<Vec<_>>();
                if items.is_empty() {
                    return Err("FunnelChart requires values".into());
                }
                items.sort_by(|left, right| {
                    right
                        .1
                        .partial_cmp(&left.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let maximum = items[0].1;
                if maximum <= 0.0 {
                    return Err("FunnelChart requires positive values".into());
                }
                for (position, (index, value)) in items.iter().enumerate() {
                    let y_center = (items.len() - position) as f64 - 0.5;
                    let width = value / maximum * 0.9;
                    let x0 = -width * 0.5;
                    let x1 = width * 0.5;
                    let y0 = y_center - 0.4;
                    let y1 = y_center + 0.4;
                    let color = PlotTheme::default().series_color(position);
                    plot.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(x0, y0),
                            PlotPoint::new(x1, y0),
                            PlotPoint::new(x1, y1),
                            PlotPoint::new(x0, y1),
                        ])
                        .fill(color)
                        .stroke(None),
                    );
                    plot.text(
                        Text::new(
                            PlotPoint::new(0.0, y_center),
                            format!("{}: {:.2}", labels[*index], value),
                        )
                        .size(10.0)
                        .align(TextAlign::Center),
                    );
                }
                plot.set_bounds(PlotBounds::new(-0.5, 0.5, 0.0, items.len() as f64));
            }
            GraphType::PyramidChart => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(2)
                    .collect::<Vec<_>>();
                if series.len() < 2 {
                    return Err("PyramidChart requires two Y columns".into());
                }
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next();
                let mut count = series[0].len().min(series[1].len());
                if let Some(labels) = labels {
                    count = count.min(labels.len());
                }
                if count == 0 {
                    return Err("PyramidChart requires values".into());
                }
                let maximum = (0..count)
                    .flat_map(|index| {
                        [
                            series[0].get(index).copied().unwrap_or(0.0),
                            series[1].get(index).copied().unwrap_or(0.0),
                        ]
                    })
                    .filter(|value| value.is_finite())
                    .fold(f64::NEG_INFINITY, f64::max);
                if maximum <= 0.0 {
                    return Err("PyramidChart requires positive values".into());
                }
                for index in 0..count {
                    let y_center = (count - index) as f64 - 0.5;
                    let y0 = y_center - 0.4;
                    let y1 = y_center + 0.4;
                    let left =
                        series[0].get(index).copied().unwrap_or(0.0).max(0.0) / maximum * 0.9;
                    let right =
                        series[1].get(index).copied().unwrap_or(0.0).max(0.0) / maximum * 0.9;
                    let left_color = PlotTheme::default().series_color(0);
                    let right_color = PlotTheme::default().series_color(1);
                    plot.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(-left, y0),
                            PlotPoint::new(0.0, y0),
                            PlotPoint::new(0.0, y1),
                            PlotPoint::new(-left, y1),
                        ])
                        .fill(left_color)
                        .stroke(None),
                    );
                    plot.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(0.0, y0),
                            PlotPoint::new(right, y0),
                            PlotPoint::new(right, y1),
                            PlotPoint::new(0.0, y1),
                        ])
                        .fill(right_color)
                        .stroke(None),
                    );
                    if let Some(label) = labels.and_then(|labels| labels.get(index)) {
                        plot.text(
                            Text::new(PlotPoint::new(0.0, y_center), label.clone())
                                .size(10.0)
                                .align(TextAlign::Center),
                        );
                    }
                }
                plot.set_bounds(PlotBounds::new(-1.0, 1.0, 0.0, count as f64));
            }
            GraphType::GaugeChart => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                let Some(first) = series.first() else {
                    return Err("GaugeChart requires a Y column".into());
                };
                let value = first
                    .iter()
                    .copied()
                    .find(|value| value.is_finite())
                    .ok_or("GaugeChart requires a finite value")?;
                let maximum = series
                    .get(1)
                    .and_then(|values| values.first().copied())
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .unwrap_or(1.0);
                let ratio = (value / maximum).clamp(0.0, 1.0);
                let arc = (0..=60)
                    .map(|index| {
                        let angle = std::f64::consts::PI * (1.0 - index as f64 / 60.0);
                        PlotPoint::new(angle.cos(), angle.sin())
                    })
                    .collect::<Vec<_>>();
                let arc_color = PlotTheme::default().series_color(0);
                plot.line(Line::new(arc).width(6.0).color(arc_color).name("gauge arc"));
                let angle = std::f64::consts::PI * (1.0 - ratio);
                let needle = vec![
                    PlotPoint::new(0.0, 0.0),
                    PlotPoint::new(angle.cos(), angle.sin()),
                ];
                plot.line(
                    Line::new(needle)
                        .width(3.0)
                        .color(PlotTheme::default().series_color(2))
                        .name("gauge needle"),
                );
                plot.text(
                    Text::new(PlotPoint::new(0.0, 0.25), format!("{value:.2}"))
                        .size(16.0)
                        .align(TextAlign::Center),
                );
                plot.set_bounds(PlotBounds::new(-1.1, 1.1, -0.1, 1.15));
            }
            GraphType::Streamgraph => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("Streamgraph requires Y columns".into());
                }
                let count = series.iter().map(Vec::len).max().unwrap_or(0);
                if count == 0 {
                    return Err("Streamgraph requires values".into());
                }
                let mut lower = vec![vec![0.0_f64; count]; series.len()];
                let mut upper = vec![vec![0.0_f64; count]; series.len()];
                let mut minimum = f64::INFINITY;
                let mut maximum = f64::NEG_INFINITY;
                for category in 0..count {
                    let total = series
                        .iter()
                        .map(|values| values.get(category).copied().unwrap_or(0.0))
                        .sum::<f64>();
                    let mut baseline = -total * 0.5;
                    for (index, values) in series.iter().enumerate() {
                        let value = values.get(category).copied().unwrap_or(0.0);
                        let start = baseline;
                        baseline += value;
                        lower[index][category] = start;
                        upper[index][category] = baseline;
                        minimum = minimum.min(start).min(baseline);
                        maximum = maximum.max(start).max(baseline);
                    }
                }
                for (index, _) in series.iter().enumerate() {
                    let mut points = Vec::with_capacity(count * 2);
                    for category in 0..count {
                        points.push(PlotPoint::new(
                            category as f64 + 0.5,
                            upper[index][category],
                        ));
                    }
                    for category in (0..count).rev() {
                        points.push(PlotPoint::new(
                            category as f64 + 0.5,
                            lower[index][category],
                        ));
                    }
                    let color = PlotTheme::default().series_color(index);
                    plot.polygon(
                        Polygon::new(points)
                            .fill(color)
                            .stroke(None)
                            .name(format!("series {}", index + 1)),
                    );
                }
                plot.set_bounds(PlotBounds::new(0.0, count as f64, minimum, maximum));
            }
            GraphType::MosaicPlot => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_strings().map(|values| values.to_vec()))
                    .take(2)
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("MosaicPlot requires two text/category columns".into());
                }
                let count = columns[0].len().min(columns[1].len());
                let mut first_labels = Vec::new();
                let mut second_labels = Vec::new();
                for index in 0..count {
                    if columns[0][index].is_empty() || columns[1][index].is_empty() {
                        continue;
                    }
                    if !first_labels.contains(&columns[0][index]) {
                        first_labels.push(columns[0][index].clone());
                    }
                    if !second_labels.contains(&columns[1][index]) {
                        second_labels.push(columns[1][index].clone());
                    }
                }
                if first_labels.is_empty() || second_labels.is_empty() {
                    return Err("MosaicPlot requires non-empty categories".into());
                }
                let mut counts = vec![vec![0usize; second_labels.len()]; first_labels.len()];
                for index in 0..count {
                    let Some(row) = first_labels
                        .iter()
                        .position(|label| *label == columns[0][index])
                    else {
                        continue;
                    };
                    let Some(column) = second_labels
                        .iter()
                        .position(|label| *label == columns[1][index])
                    else {
                        continue;
                    };
                    counts[row][column] += 1;
                }
                let total = counts.iter().flat_map(|row| row.iter()).sum::<usize>();
                if total == 0 {
                    return Err("MosaicPlot requires observations".into());
                }
                let mut y = 1.0_f64;
                for (row_index, row) in counts.iter().enumerate() {
                    let row_total = row.iter().sum::<usize>();
                    if row_total == 0 {
                        continue;
                    }
                    let height = row_total as f64 / total as f64;
                    let mut x = 0.0_f64;
                    for (column, value) in row.iter().enumerate() {
                        if *value == 0 {
                            continue;
                        }
                        let width = *value as f64 / row_total as f64;
                        let x_end = x + width;
                        let y_end = y - height;
                        let color = PlotTheme::default().series_color(column);
                        plot.polygon(
                            Polygon::new(vec![
                                PlotPoint::new(x, y),
                                PlotPoint::new(x_end, y),
                                PlotPoint::new(x_end, y_end),
                                PlotPoint::new(x, y_end),
                            ])
                            .fill(color)
                            .stroke(None)
                            .name(format!(
                                "{} / {}",
                                second_labels[column], first_labels[row_index]
                            )),
                        );
                        x = x_end;
                    }
                    y -= height;
                }
                plot.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
            }
            GraphType::GroupedRug => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedRug requires Y columns".into());
                }
                let mut minimum = f64::INFINITY;
                let mut maximum = f64::NEG_INFINITY;
                for values in &series {
                    for value in values.iter().copied().filter(|value| value.is_finite()) {
                        minimum = minimum.min(value);
                        maximum = maximum.max(value);
                    }
                }
                if !minimum.is_finite() || !maximum.is_finite() {
                    return Err("GroupedRug requires finite values".into());
                }
                for (index, values) in series.iter().enumerate() {
                    let color = PlotTheme::default().series_color(index);
                    plot.rug(
                        Rug::new(values.iter().copied())
                            .axis(RugAxis::Bottom)
                            .offset(index as f32 * 8.0)
                            .color(color)
                            .name(format!("series {}", index + 1)),
                    );
                }
                plot.set_bounds(PlotBounds::new(minimum, maximum, 0.0, 1.0));
            }
            GraphType::BumpChart => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.len() < 2 {
                    return Err("BumpChart requires at least two Y columns".into());
                }
                let count = series.iter().map(Vec::len).max().unwrap_or(0);
                if count == 0 {
                    return Err("BumpChart requires values".into());
                }
                let mut ranks = vec![vec![0.0_f64; count]; series.len()];
                for category in 0..count {
                    let mut order = series
                        .iter()
                        .enumerate()
                        .map(|(index, values)| {
                            (
                                index,
                                values.get(category).copied().unwrap_or(f64::NEG_INFINITY),
                            )
                        })
                        .collect::<Vec<_>>();
                    order.sort_by(|left, right| {
                        right
                            .1
                            .partial_cmp(&left.1)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    for (rank, (index, _)) in order.iter().enumerate() {
                        ranks[*index][category] = (rank + 1) as f64;
                    }
                }
                for (index, values) in ranks.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, rank)| PlotPoint::new(category as f64 + 0.5, *rank))
                        .collect::<Vec<_>>();
                    plot.line(
                        Line::new(points)
                            .markers(3.0)
                            .name(format!("series {}", index + 1)),
                    );
                }
                plot.set_bounds(PlotBounds::new(
                    0.0,
                    count as f64,
                    0.0,
                    series.len() as f64 + 1.0,
                ));
            }
            GraphType::GroupedArea
            | GraphType::GroupedAreaLine
            | GraphType::GroupedAreaLineSymbol
            | GraphType::GroupedAreaScatter
            | GraphType::GroupedAreaScatterLine => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedArea requires Y columns".into());
                }
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    plot.area(
                        Area::new(points.clone()).name(format!("series {}", series_index + 1)),
                    );
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedAreaScatter | GraphType::GroupedAreaScatterLine
                    ) {
                        plot.points(
                            Points::new(points.clone())
                                .name(format!("series {} points", series_index + 1)),
                        );
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedAreaLine
                            | GraphType::GroupedAreaLineSymbol
                            | GraphType::GroupedAreaScatterLine
                    ) {
                        let mut line =
                            Line::new(points).name(format!("series {} line", series_index + 1));
                        if self.graph_type == GraphType::GroupedAreaLineSymbol {
                            line = line.markers(3.0);
                        }
                        plot.line(line);
                    }
                }
            }
            GraphType::StackedBarLine | GraphType::StackedBarLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedBarLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .name(self.graph_type.name()),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(value, index as f64))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if self.graph_type == GraphType::StackedBarLineSymbol {
                    line = line.markers(3.0);
                }
                plot.line(line);
            }
            GraphType::GroupedBarScatter
            | GraphType::GroupedBarScatterLine
            | GraphType::GroupedBarScatterLineSymbol
            | GraphType::GroupedBarErrorScatter
            | GraphType::GroupedBarErrorScatterLine
            | GraphType::GroupedBarErrorScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedBarScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let width = 0.72;
                let bar_width = width / series.len() as f64;
                let mut points = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let offset = -width * 0.5 + bar_width * (series_index as f64 + 0.5);
                    for (category, value) in values.iter().copied().take(categories).enumerate() {
                        points.push(PlotPoint::new(value, category as f64 + 0.5 + offset));
                    }
                }
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedBarErrorScatter
                        | GraphType::GroupedBarErrorScatterLine
                        | GraphType::GroupedBarErrorScatterLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .horizontal(true)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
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
                        self.graph_type,
                        GraphType::GroupedBarScatterLineSymbol
                            | GraphType::GroupedBarErrorScatterLineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::StackedBarScatter
            | GraphType::StackedBarScatterLine
            | GraphType::StackedBarScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedBarScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let mut points = Vec::new();
                let mut totals = vec![0.0_f64; categories];
                for category in 0..categories {
                    let mut total = 0.0;
                    for values in &series {
                        total += values.get(category).copied().unwrap_or(0.0);
                        points.push(PlotPoint::new(total, category as f64));
                    }
                    totals[category] = total;
                }
                plot.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .name(self.graph_type.name()),
                );
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::StackedBarScatterLine | GraphType::StackedBarScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(category, total)| PlotPoint::new(total, category as f64 + 0.5))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if self.graph_type == GraphType::StackedBarScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::GroupedColumnScatter
            | GraphType::GroupedColumnScatterLine
            | GraphType::GroupedColumnScatterLineSymbol
            | GraphType::GroupedColumnErrorScatter
            | GraphType::GroupedColumnErrorScatterLine
            | GraphType::GroupedColumnErrorScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedColumnScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let width = 0.72;
                let bar_width = width / series.len() as f64;
                let mut points = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let offset = -width * 0.5 + bar_width * (series_index as f64 + 0.5);
                    for (category, value) in values.iter().copied().take(categories).enumerate() {
                        points.push(PlotPoint::new(category as f64 + 0.5 + offset, value));
                    }
                }
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnErrorScatter
                        | GraphType::GroupedColumnErrorScatterLine
                        | GraphType::GroupedColumnErrorScatterLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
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
                        self.graph_type,
                        GraphType::GroupedColumnScatterLineSymbol
                            | GraphType::GroupedColumnErrorScatterLineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::StackedColumnScatter
            | GraphType::StackedColumnScatterLine
            | GraphType::StackedColumnScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedColumnScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let mut points = Vec::new();
                let mut totals = vec![0.0_f64; categories];
                for category in 0..categories {
                    let mut top = 0.0;
                    for values in &series {
                        let value = values.get(category).copied().unwrap_or(0.0);
                        if !value.is_finite() {
                            continue;
                        }
                        if value >= 0.0 {
                            top += value;
                        }
                        points.push(PlotPoint::new(category as f64, top));
                    }
                    totals[category] = top;
                }
                plot.stacked_bar_chart(StackedBarChart::new(series).name(self.graph_type.name()));
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::StackedColumnScatterLine | GraphType::StackedColumnScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(category, total)| PlotPoint::new(category as f64, total))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if self.graph_type == GraphType::StackedColumnScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::Bar
            | GraphType::BarError
            | GraphType::BarLine
            | GraphType::BarLineSymbol => {
                let y = self.y_column(table).ok_or("Bar requires a Y column")?;
                let x = self.x_column(table, y.len());
                let centers = x.clone();
                let bars = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62))
                    .collect::<Vec<_>>();
                let mut chart = BarChart::new(bars)
                    .horizontal(true)
                    .name(self.graph_type.name());
                if self.graph_type == GraphType::BarError {
                    let error = self
                        .mapping
                        .error_y
                        .as_ref()
                        .ok_or("BarError requires .error_y()")?;
                    let error = table.f64(&error.0).ok_or("missing error column")?;
                    chart = chart.error_y(error.to_vec());
                }
                plot.bar_chart(chart);
                if matches!(
                    self.graph_type,
                    GraphType::BarLine | GraphType::BarLineSymbol
                ) {
                    let second = table
                        .columns
                        .iter()
                        .filter(|column| column.role == ColumnRole::Y)
                        .filter_map(|column| column.values.as_f64())
                        .nth(1)
                        .unwrap_or(y);
                    let line = second
                        .iter()
                        .enumerate()
                        .take(centers.len())
                        .map(|(index, value)| PlotPoint::new(*value, centers[index]))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if self.graph_type == GraphType::BarLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
            }
            GraphType::FloatingColumn => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumn requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumn requires a lower column")?;
                let bars = x.into_iter().enumerate().take(y.len()).map(|(index, x)| {
                    RangeBar::new(x, lower.get(index).copied().unwrap_or(0.0), y[index])
                });
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
            }
            GraphType::FloatingColumnScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnScatter requires a lower column")?;
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], (lower[index] + y[index]) * 0.5))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
            }
            GraphType::FloatingColumnLine => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnLine requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnLine requires a lower column")?;
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], (lower[index] + y[index]) * 0.5))
                    .collect::<Vec<_>>();
                plot.line(Line::new(points).name("line"));
            }
            GraphType::FloatingColumnScatterLine => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnScatterLine requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnScatterLine requires a lower column")?;
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], (lower[index] + y[index]) * 0.5))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points.clone()).name("points"));
                plot.line(Line::new(points).name("line"));
            }
            GraphType::FloatingColumnError => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnError requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnError requires a lower column")?;
                let error = self
                    .mapping
                    .error_y
                    .as_ref()
                    .and_then(|error| table.f64(&error.0))
                    .ok_or("FloatingColumnError requires .error_y()")?;
                let count = x.len().min(y.len()).min(lower.len()).min(error.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(
                    FloatingColumn::new(bars)
                        .errors(error.iter().copied().take(count))
                        .name(self.graph_type.name()),
                );
            }
            GraphType::FloatingColumnLabel => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnLabel requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnLabel requires a lower column")?;
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next()
                    .map(|values| values.iter().cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(
                    FloatingColumn::new(bars)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::RangeBar => {
                let y = self.y_column(table).ok_or("RangeBar requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("RangeBar requires a lower column")?;
                let bars = x.into_iter().enumerate().take(y.len()).map(|(index, x)| {
                    RangeBar::new(x, lower.get(index).copied().unwrap_or(0.0), y[index])
                });
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
            }
            GraphType::Interval => {
                let y = self.y_column(table).ok_or("Interval requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("Interval requires a lower column")?;
                let upper = self
                    .upper
                    .as_ref()
                    .and_then(|upper| table.f64(&upper.0))
                    .ok_or("Interval requires an upper column")?;
                let count = x.len().min(y.len()).min(lower.len()).min(upper.len());
                let bars =
                    (0..count).map(|index| RangeBar::new(x[index], lower[index], upper[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], y[index]))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("mean"));
            }
            GraphType::Gantt => {
                let end = self.y_column(table).ok_or("Gantt requires a Y column")?;
                let start = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("Gantt requires a start column")?;
                let tasks = (0..end.len().min(start.len()))
                    .map(|index| GanttTask::new(index as f64, start[index], end[index]));
                plot.gantt(Gantt::new(tasks).name(self.graph_type.name()));
            }
            GraphType::GanttProgress => {
                let end = self
                    .y_column(table)
                    .ok_or("GanttProgress requires an end column")?;
                let start = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("GanttProgress requires a start column")?;
                let progress = self
                    .upper
                    .as_ref()
                    .and_then(|upper| table.f64(&upper.0))
                    .ok_or("GanttProgress requires a progress column")?;
                let count = end.len().min(start.len()).min(progress.len());
                let tasks = (0..count).map(|index| {
                    GanttTask::new(index as f64, start[index], end[index]).progress(progress[index])
                });
                plot.gantt(Gantt::new(tasks).name(self.graph_type.name()));
            }
            GraphType::Bullet => {
                let value = self
                    .y_column(table)
                    .and_then(|values| values.first().copied())
                    .ok_or("Bullet requires a Y column")?;
                let target = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .and_then(|values| values.first().copied())
                    .unwrap_or(value);
                plot.bullet(Bullet::new(value, target).name(self.graph_type.name()));
            }
            GraphType::Lollipop | GraphType::VerticalDropLine => {
                let points = self
                    .points(table)
                    .ok_or("Lollipop requires an X/Y column")?;
                let marker_radius = if self.graph_type == GraphType::Lollipop {
                    4.0
                } else {
                    0.0
                };
                plot.lollipop(
                    Lollipop::new(points)
                        .marker_radius(marker_radius)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Candlestick | GraphType::HighLowClose => {
                let [open, high, low, close] =
                    self.ohlc.as_ref().ok_or("Candlestick requires .ohlc()")?;
                let open = table.f64(&open.0).ok_or("missing open column")?;
                let high = table.f64(&high.0).ok_or("missing high column")?;
                let low = table.f64(&low.0).ok_or("missing low column")?;
                let close = table.f64(&close.0).ok_or("missing close column")?;
                let count = open.len().min(high.len()).min(low.len()).min(close.len());
                let x = self.x_column(table, count);
                let values = (0..count).map(|index| {
                    let open_value = if self.graph_type == GraphType::HighLowClose {
                        close[index]
                    } else {
                        open[index]
                    };
                    Ohlc::new(x[index], open_value, high[index], low[index], close[index])
                });
                plot.candlestick(Candlestick::new(values).name(self.graph_type.name()));
            }
            GraphType::Ternary | GraphType::TernaryScatter => {
                let [a, b, c] = self.ternary.as_ref().ok_or("Ternary requires .ternary()")?;
                let a = table.f64(&a.0).ok_or("missing ternary A column")?;
                let b = table.f64(&b.0).ok_or("missing ternary B column")?;
                let c = table.f64(&c.0).ok_or("missing ternary C column")?;
                let count = a.len().min(b.len()).min(c.len());
                let points = (0..count)
                    .map(|index| [a[index], b[index], c[index]])
                    .collect::<Vec<_>>();
                let mut ternary = Ternary::new(points).name(self.graph_type.name());
                if self.graph_type == GraphType::TernaryScatter {
                    ternary = ternary.line(false).markers(true).closed(false);
                }
                plot.ternary(ternary);
            }
            GraphType::Ternary3D
            | GraphType::Ternary3DLine
            | GraphType::Ternary3DError
            | GraphType::Ternary3DLineError
            | GraphType::Ternary3DDrop
            | GraphType::Ternary3DLineDrop
            | GraphType::Ternary3DLineErrorDrop
            | GraphType::Ternary3DErrorDrop => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(4)
                    .collect::<Vec<_>>();
                if columns.len() < 4 {
                    return Err("Ternary3D requires four numeric columns".into());
                }
                let count = columns.iter().map(Vec::len).min().unwrap_or(0);
                let points = (0..count)
                    .map(|index| {
                        (
                            columns[0][index],
                            columns[1][index],
                            columns[2][index],
                            columns[3][index],
                        )
                    })
                    .collect::<Vec<_>>();
                let mut ternary = Ternary3D::new(points).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::Ternary3DLine
                        | GraphType::Ternary3DLineError
                        | GraphType::Ternary3DLineDrop
                        | GraphType::Ternary3DLineErrorDrop
                ) {
                    ternary = ternary.line(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::Ternary3DError
                        | GraphType::Ternary3DLineError
                        | GraphType::Ternary3DLineErrorDrop
                        | GraphType::Ternary3DErrorDrop
                ) {
                    ternary = ternary.error_z(0.3);
                }
                if matches!(
                    self.graph_type,
                    GraphType::Ternary3DDrop
                        | GraphType::Ternary3DLineDrop
                        | GraphType::Ternary3DLineErrorDrop
                        | GraphType::Ternary3DErrorDrop
                ) {
                    ternary = ternary.drop_lines(true);
                }
                plot.ternary3d(ternary);
            }
            GraphType::Beeswarm => {
                let y = self.y_column(table).ok_or("Beeswarm requires a Y column")?;
                let x = self.x_column(table, y.len());
                let points = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .enumerate()
                    .map(|(index, (x, y))| {
                        let jitter = ((index * 7 % 11) as f64 / 11.0 - 0.5) * 0.28;
                        PlotPoint::new(x + jitter, y)
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name(self.graph_type.name()));
            }
            GraphType::GroupedBeeswarm => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedBeeswarm requires Y columns".into());
                }
                let mut points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    for (sample_index, value) in values.iter().copied().enumerate() {
                        let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        points.push(PlotPoint::new(x + jitter, value));
                    }
                }
                plot.points(Points::new(points).name(self.graph_type.name()));
            }
            GraphType::Waterfall | GraphType::Bridge | GraphType::HorizontalBridge => {
                let y = self
                    .y_column(table)
                    .ok_or("Waterfall requires a Y column")?;
                plot.waterfall(
                    Waterfall::new(y.to_vec())
                        .total(matches!(
                            self.graph_type,
                            GraphType::Bridge | GraphType::HorizontalBridge
                        ))
                        .horizontal(self.graph_type == GraphType::HorizontalBridge)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::StackedBridge
            | GraphType::StackedTotalBridge
            | GraphType::HorizontalStackedBridge
            | GraphType::HorizontalStackedTotalBridge => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedBridge requires Y columns".into());
                }
                plot.stacked_bridge(
                    StackedBridge::new(series)
                        .total(matches!(
                            self.graph_type,
                            GraphType::StackedTotalBridge | GraphType::HorizontalStackedTotalBridge
                        ))
                        .horizontal(matches!(
                            self.graph_type,
                            GraphType::HorizontalStackedBridge
                                | GraphType::HorizontalStackedTotalBridge
                        ))
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Vector => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 4 {
                    return Err("Vector requires X, Y, X2 and Y2 columns".into());
                }
                let (x1, y1, x2, y2) = (&numeric[0], &numeric[1], &numeric[2], &numeric[3]);
                let count = x1.len().min(y1.len()).min(x2.len()).min(y2.len());
                let arrows = (0..count)
                    .filter_map(|index| {
                        let (x1, y1, x2, y2) = (x1[index], y1[index], x2[index], y2[index]);
                        if ![x1, y1, x2, y2].into_iter().all(f64::is_finite) {
                            return None;
                        }
                        Some(Arrow::new(PlotPoint::new(x1, y1), PlotPoint::new(x2, y2)))
                    })
                    .collect::<Vec<_>>();
                if arrows.is_empty() {
                    return Err("Vector requires finite data".into());
                }
                plot.arrows(Arrows::new(arrows).name(self.graph_type.name()));
            }
            GraphType::VectorAngle => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 4 {
                    return Err("VectorAngle requires X, Y, Angle and Magnitude columns".into());
                }
                let (x, y, angle, magnitude) = (&numeric[0], &numeric[1], &numeric[2], &numeric[3]);
                let count = x.len().min(y.len()).min(angle.len()).min(magnitude.len());
                let arrows = (0..count)
                    .filter_map(|index| {
                        let (x, y, angle, magnitude) =
                            (x[index], y[index], angle[index], magnitude[index]);
                        if ![x, y, angle, magnitude].into_iter().all(f64::is_finite) {
                            return None;
                        }
                        let radians = angle.to_radians();
                        Some(Arrow::new(
                            PlotPoint::new(x, y),
                            PlotPoint::new(
                                x + magnitude * radians.cos(),
                                y + magnitude * radians.sin(),
                            ),
                        ))
                    })
                    .collect::<Vec<_>>();
                if arrows.is_empty() {
                    return Err("VectorAngle requires finite data".into());
                }
                plot.arrows(Arrows::new(arrows).name(self.graph_type.name()));
            }
            GraphType::Vector3D => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 6 {
                    return Err("Vector3D requires X, Y, Z, DX, DY and DZ columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let vectors = (0..count)
                    .filter_map(|index| {
                        let values = (0..6)
                            .map(|column| numeric[column][index])
                            .collect::<Vec<_>>();
                        if !values.iter().all(|value| value.is_finite()) {
                            return None;
                        }
                        Some(Vector3::new(
                            values[0], values[1], values[2], values[3], values[4], values[5],
                        ))
                    })
                    .collect::<Vec<_>>();
                if vectors.is_empty() {
                    return Err("Vector3D requires finite data".into());
                }
                plot.vector3d(Vector3D::new(vectors).name(self.graph_type.name()));
            }
            GraphType::PolarQuiver => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 4 {
                    return Err(
                        "PolarQuiver requires Angle, Radius, Angle2 and Radius2 columns".into(),
                    );
                }
                let (angle, radius, angle2, radius2) =
                    (&numeric[0], &numeric[1], &numeric[2], &numeric[3]);
                let count = angle
                    .len()
                    .min(radius.len())
                    .min(angle2.len())
                    .min(radius2.len());
                let arrows = (0..count)
                    .filter_map(|index| {
                        let (angle, radius, angle2, radius2) =
                            (angle[index], radius[index], angle2[index], radius2[index]);
                        if ![angle, radius, angle2, radius2]
                            .into_iter()
                            .all(f64::is_finite)
                        {
                            return None;
                        }
                        let (a1, r1) = (angle.to_radians(), radius);
                        let (a2, r2) = (angle2.to_radians(), radius2);
                        Some(Arrow::new(
                            PlotPoint::new(r1 * a1.cos(), r1 * a1.sin()),
                            PlotPoint::new(r2 * a2.cos(), r2 * a2.sin()),
                        ))
                    })
                    .collect::<Vec<_>>();
                if arrows.is_empty() {
                    return Err("PolarQuiver requires finite data".into());
                }
                plot.arrows(Arrows::new(arrows).name(self.graph_type.name()));
            }
            GraphType::Durov => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 6 {
                    return Err("Durov requires Ca, Mg, NaK, HCO3, SO4 and Cl columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let samples = (0..rows)
                    .map(|row| {
                        numeric
                            .iter()
                            .take(6)
                            .map(|values| values[row])
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.durov(Durov::new(samples).name(self.graph_type.name()));
            }
            GraphType::SmithChart => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 2 {
                    return Err("SmithChart requires Resistance and Reactance columns".into());
                }
                let count = numeric[0].len().min(numeric[1].len());
                let points = (0..count)
                    .filter_map(|index| {
                        let (resistance, reactance) = (numeric[0][index], numeric[1][index]);
                        (resistance.is_finite() && reactance.is_finite())
                            .then_some((resistance, reactance))
                    })
                    .collect::<Vec<_>>();
                if points.is_empty() {
                    return Err("SmithChart requires finite data".into());
                }
                plot.smith_chart(SmithChart::new(points).name(self.graph_type.name()));
            }
            GraphType::Piper => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 6 {
                    return Err("Piper requires Ca, Mg, NaK, HCO3, SO4 and Cl columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let samples = (0..rows)
                    .map(|row| {
                        numeric
                            .iter()
                            .take(6)
                            .map(|values| values[row])
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.piper(Piper::new(samples).name(self.graph_type.name()));
            }
            GraphType::ClusterPlot => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("ClusterPlot requires X, Y and Group columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let pairs = (0..count)
                    .filter_map(|index| {
                        let (x, y) = (numeric[0][index], numeric[1][index]);
                        (x.is_finite() && y.is_finite())
                            .then_some((PlotPoint::new(x, y), numeric[2][index].max(0.0) as usize))
                    })
                    .collect::<Vec<_>>();
                let points = pairs.iter().map(|(point, _)| *point).collect::<Vec<_>>();
                let groups = pairs.iter().map(|(_, group)| *group).collect::<Vec<_>>();
                if points.is_empty() {
                    return Err("ClusterPlot requires finite data".into());
                }
                let group_count = groups.iter().copied().max().unwrap_or(0) + 1;
                let labels = (0..group_count)
                    .map(|index| format!("G{index}"))
                    .collect::<Vec<_>>();
                plot.cluster_plot(
                    ClusterPlot::new(points, groups)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Alluvial | GraphType::ParallelSets => {
                let mut stages = Vec::new();
                let mut values = None;
                for column in &table.columns {
                    if let Some(strings) = column.values.as_strings() {
                        stages.push(strings.to_vec());
                    } else if let Some(numbers) = column.values.as_f64() {
                        values = Some(numbers.to_vec());
                    }
                }
                if stages.is_empty() {
                    return Err("Alluvial requires text/category columns".into());
                }
                let values = values.ok_or("Alluvial requires a numeric value column")?;
                plot.alluvial(Alluvial::new(stages, values).name(self.graph_type.name()));
            }
            GraphType::Dendrogram => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("Dendrogram requires Left, Right and Height columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let merges = (0..rows)
                    .filter_map(|row| {
                        let left = numeric[0][row];
                        let right = numeric[1][row];
                        let height = numeric[2][row];
                        if !(left.is_finite() && right.is_finite() && height.is_finite()) {
                            return None;
                        }
                        Some((left.max(0.0) as usize, right.max(0.0) as usize, height))
                    })
                    .collect::<Vec<_>>();
                if merges.is_empty() {
                    return Err("Dendrogram requires finite data".into());
                }
                let labels = (0..=merges.len())
                    .map(|index| format!("L{index}"))
                    .collect::<Vec<_>>();
                plot.dendrogram(
                    Dendrogram::new(merges)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Stiff => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 2 {
                    return Err("Stiff requires at least two numeric columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let samples = (0..rows)
                    .map(|row| numeric.iter().map(|values| values[row]).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                let labels = (0..rows).map(|row| row.to_string()).collect::<Vec<_>>();
                plot.stiff(
                    Stiff::new(samples)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Chord => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("Chord requires Source, Target and Value columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let mut flows = Vec::new();
                let mut node_count = 0;
                for index in 0..count {
                    let source = numeric[0][index];
                    let target = numeric[1][index];
                    let value = numeric[2][index];
                    if !(source.is_finite() && target.is_finite() && value.is_finite()) {
                        continue;
                    }
                    let source = source.max(0.0) as usize;
                    let target = target.max(0.0) as usize;
                    node_count = node_count.max(source).max(target);
                    flows.push((source, target, value));
                }
                if flows.is_empty() {
                    return Err("Chord requires finite data".into());
                }
                let labels = (0..=node_count)
                    .map(|index| index.to_string())
                    .collect::<Vec<_>>();
                plot.chord(Chord::new(labels, flows).name(self.graph_type.name()));
            }
            GraphType::Network => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 2 {
                    return Err("Network requires Source and Target columns".into());
                }
                let count = numeric[0].len().min(numeric[1].len());
                let mut edges = Vec::new();
                let mut node_count = 0;
                for index in 0..count {
                    let from = numeric[0][index];
                    let to = numeric[1][index];
                    if !(from.is_finite() && to.is_finite()) {
                        continue;
                    }
                    let from = from.max(0.0) as usize;
                    let to = to.max(0.0) as usize;
                    let weight = numeric
                        .get(2)
                        .and_then(|values| values.get(index))
                        .copied()
                        .filter(|value| value.is_finite())
                        .unwrap_or(1.0);
                    node_count = node_count.max(from).max(to);
                    edges.push(NetworkEdge { from, to, weight });
                }
                if edges.is_empty() {
                    return Err("Network requires finite data".into());
                }
                let nodes = (0..=node_count)
                    .map(|index| NetworkNode {
                        label: index.to_string(),
                    })
                    .collect::<Vec<_>>();
                plot.network(Network::new(nodes, edges).name(self.graph_type.name()));
            }
            GraphType::KiteDiagram => {
                let mut series = Vec::new();
                let mut labels = Vec::new();
                for column in &table.columns {
                    if column.role != ColumnRole::Y || column.values.is_empty() {
                        continue;
                    }
                    let Some(values) = column.values.as_f64() else {
                        continue;
                    };
                    series.push(values.to_vec());
                    labels.push(column.name.clone());
                }
                if series.is_empty() {
                    return Err("KiteDiagram requires Y columns".into());
                }
                let count = series.iter().map(Vec::len).max().unwrap_or(0);
                let x = self.x_column(table, count);
                plot.kite_diagram(
                    KiteDiagram::new(series)
                        .x(x)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Sankey => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("Sankey requires Source, Target and Value columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let flows = (0..count)
                    .filter_map(|index| {
                        let source = numeric[0][index];
                        let target = numeric[1][index];
                        let value = numeric[2][index];
                        if !(source.is_finite() && target.is_finite() && value.is_finite()) {
                            return None;
                        }
                        Some((source.max(0.0) as usize, target.max(0.0) as usize, value))
                    })
                    .collect::<Vec<_>>();
                if flows.is_empty() {
                    return Err("Sankey requires finite data".into());
                }
                let node_count = flows
                    .iter()
                    .map(|(from, to, _)| (*from).max(*to))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let labels = (0..node_count)
                    .map(|index| index.to_string())
                    .collect::<Vec<_>>();
                plot.sankey(
                    Sankey::new(flows)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Sunburst => {
                let y = self.y_column(table).ok_or("Sunburst requires a Y column")?;
                let x = self.x_column(table, y.len());
                let labels = (0..y.len())
                    .map(|index| {
                        x.get(index)
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| format!("{:.2}", y[index]))
                    })
                    .collect::<Vec<_>>();
                plot.sunburst(
                    Sunburst::new(y.to_vec())
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Treemap => {
                let y = self.y_column(table).ok_or("Treemap requires a Y column")?;
                let x = self.x_column(table, y.len());
                let labels = (0..y.len())
                    .map(|index| {
                        x.get(index)
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| format!("{:.2}", y[index]))
                    })
                    .collect::<Vec<_>>();
                plot.treemap(
                    Treemap::new(y.to_vec())
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::SymmetryPlot => {
                let mut values = self
                    .y_column(table)
                    .ok_or("SymmetryPlot requires a Y column")?
                    .to_vec();
                values.retain(|value| value.is_finite());
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if values.len() < 2 {
                    return Err("SymmetryPlot requires at least two finite values".into());
                }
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
                let max = points
                    .iter()
                    .map(|point| point.x.max(point.y))
                    .fold(0.0_f64, f64::max)
                    .max(1e-12);
                plot.set_bounds(PlotBounds::new(0.0, max * 1.05, 0.0, max * 1.05));
                plot.line(
                    Line::new(vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(max, max)])
                        .name("symmetry reference"),
                );
                plot.points(Points::new(points).name(self.graph_type.name()));
            }
            GraphType::GroupedSymmetryPlot => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedSymmetryPlot requires Y columns".into());
                }
                let mut groups = Vec::new();
                let mut max = 0.0_f64;
                for values in series {
                    let mut values = values
                        .into_iter()
                        .filter(|value| value.is_finite())
                        .collect::<Vec<_>>();
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if values.len() < 2 {
                        continue;
                    }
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
                    groups.push(points);
                }
                if groups.is_empty() {
                    return Err("GroupedSymmetryPlot requires at least two finite values".into());
                }
                let max = max.max(1e-12);
                plot.set_bounds(PlotBounds::new(0.0, max * 1.05, 0.0, max * 1.05));
                plot.line(
                    Line::new(vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(max, max)])
                        .name("symmetry reference"),
                );
                for (group_index, points) in groups.into_iter().enumerate() {
                    plot.points(Points::new(points).name(format!("symmetry {group_index}")));
                }
            }
            GraphType::Cdf => {
                let mut values = self
                    .y_column(table)
                    .ok_or("CDF requires a Y column")?
                    .to_vec();
                values.retain(|value| value.is_finite());
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if values.is_empty() {
                    return Err("CDF requires finite data".into());
                }
                let count = values.len() as f64;
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(*value, (index + 1) as f64 / count))
                    .collect::<Vec<_>>();
                plot.line(Line::new(points).name(self.graph_type.name()));
            }
            GraphType::GroupedCdf => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedCdf requires Y columns".into());
                }
                for (series_index, values) in series.into_iter().enumerate() {
                    let mut values = values
                        .into_iter()
                        .filter(|value| value.is_finite())
                        .collect::<Vec<_>>();
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if values.is_empty() {
                        continue;
                    }
                    let count = values.len() as f64;
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(*value, (index + 1) as f64 / count))
                        .collect::<Vec<_>>();
                    plot.line(Line::new(points).name(format!("cdf {series_index}")));
                }
            }
            GraphType::Pareto => {
                let mut values = self
                    .y_column(table)
                    .ok_or("Pareto requires a Y column")?
                    .to_vec();
                values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                if values.is_empty() {
                    return Err("Pareto requires data".into());
                }
                let max = values[0];
                let total = values.iter().sum::<f64>().max(1e-12);
                let bars = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| Bar::new(index as f64 + 0.5, *value, 0.62));
                plot.set_bounds(PlotBounds::new(0.0, values.len() as f64, 0.0, max * 1.05));
                plot.bar_chart(BarChart::new(bars).name("pareto"));
                let mut cumulative = 0.0;
                let line = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        cumulative += value;
                        PlotPoint::new(index as f64 + 0.5, cumulative / total * max)
                    })
                    .collect::<Vec<_>>();
                plot.line(Line::new(line).name("cumulative"));
            }
            GraphType::GroupedPareto => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedPareto requires Y columns".into());
                }
                let series = series
                    .into_iter()
                    .map(|mut values| {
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
                    plot.line(Line::new(line).name(format!("cumulative {series_index}")));
                }
                plot.set_bounds(PlotBounds::new(0.0, max_len as f64, 0.0, max * 1.05));
                plot.bar_chart(BarChart::new(bars).name("grouped pareto"));
            }
            GraphType::Polar
            | GraphType::PolarScatter
            | GraphType::PolarSymbol
            | GraphType::PolarArea
            | GraphType::PolarAreaSymbol
            | GraphType::PolarAreaLine
            | GraphType::PolarAreaLineSymbol => {
                let points = self.points(table).ok_or("Polar requires an X/Y column")?;
                let mut line = PolarLine::new(points).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::PolarScatter
                        | GraphType::PolarSymbol
                        | GraphType::PolarAreaSymbol
                        | GraphType::PolarAreaLineSymbol
                ) {
                    line = line.line(false).markers(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::PolarArea
                        | GraphType::PolarAreaSymbol
                        | GraphType::PolarAreaLine
                        | GraphType::PolarAreaLineSymbol
                ) {
                    line = line.filled(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::PolarSymbol
                        | GraphType::PolarAreaLine
                        | GraphType::PolarAreaLineSymbol
                ) {
                    line = line.line(true);
                }
                plot.polar_line(line);
            }
            GraphType::PolarBubble => {
                let points = self
                    .points(table)
                    .ok_or("PolarBubble requires X/Y columns")?;
                let size = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y)
                    .nth(1)
                    .and_then(|column| column.values.as_f64())
                    .ok_or("PolarBubble requires a size column")?;
                plot.item(
                    PolarBubble::new(points)
                        .sizes(size.iter().copied())
                        .name(self.graph_type.name()),
                );
            }
            GraphType::PolarBar
            | GraphType::PolarBarLine
            | GraphType::PolarBarScatter
            | GraphType::PolarBarArea
            | GraphType::PolarBarLineScatter
            | GraphType::PolarBarAreaLine
            | GraphType::PolarBarAreaScatter
            | GraphType::PolarBarAreaLineScatter => {
                let y = self.y_column(table).ok_or("PolarBar requires a Y column")?;
                plot.polar_bar(PolarBar::new(y.to_vec()).name(self.graph_type.name()));
                if self.graph_type != GraphType::PolarBar {
                    let count = y.len().max(1) as f64;
                    let points = y
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            PlotPoint::new(index as f64 / count * std::f64::consts::TAU, *value)
                        })
                        .collect::<Vec<_>>();
                    let mut line = PolarLine::new(points).name("polar overlay");
                    if matches!(
                        self.graph_type,
                        GraphType::PolarBarScatter | GraphType::PolarBarAreaScatter
                    ) {
                        line = line.line(false).markers(true);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::PolarBarArea
                            | GraphType::PolarBarAreaLine
                            | GraphType::PolarBarAreaScatter
                            | GraphType::PolarBarAreaLineScatter
                    ) {
                        line = line.filled(true).markers(true);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::PolarBarLineScatter | GraphType::PolarBarAreaLineScatter
                    ) {
                        line = line.markers(true);
                    }
                    if matches!(self.graph_type, GraphType::PolarBarAreaLine) {
                        line = line.markers(false);
                    }
                    plot.polar_line(line);
                }
            }
            GraphType::Radar
            | GraphType::RadarFilled
            | GraphType::RadarScatter
            | GraphType::RadarLine
            | GraphType::RadarFilledScatter
            | GraphType::RadarFilledLine => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("Radar requires Y columns".into());
                }
                let labels = self
                    .mapping
                    .label
                    .as_ref()
                    .and_then(|label| table.column(&label.0))
                    .and_then(|column| column.values.as_strings())
                    .map(|values| values.to_vec())
                    .unwrap_or_default();
                let mut radar = Radar::new(series)
                    .labels(labels)
                    .name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::RadarFilled
                        | GraphType::RadarFilledScatter
                        | GraphType::RadarFilledLine
                ) {
                    radar = radar.filled(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::RadarScatter | GraphType::RadarFilledScatter
                ) {
                    radar = radar.line(false);
                }
                if self.graph_type == GraphType::RadarLine {
                    radar = radar.markers(false);
                }
                if self.graph_type == GraphType::RadarFilledLine {
                    radar = radar.markers(false);
                }
                plot.radar(radar);
            }
            GraphType::QQPlot => {
                let y = self.y_column(table).ok_or("Q-Q Plot requires a Y column")?;
                plot.qq_plot(QQPlot::new(y.to_vec()).name(self.graph_type.name()));
            }
            GraphType::KaplanMeier
            | GraphType::KaplanMeierCensored
            | GraphType::KaplanMeierConfidence
            | GraphType::KaplanMeierConfidenceCensored => {
                let events = self
                    .y_column(table)
                    .ok_or("KaplanMeier requires a Y column")?;
                let times = self.x_column(table, events.len());
                let mut observations = times
                    .iter()
                    .zip(events.iter())
                    .filter(|(time, event)| time.is_finite() && event.is_finite())
                    .map(|(time, event)| (*time, *event > 0.5))
                    .collect::<Vec<_>>();
                if observations.is_empty() {
                    return Err("KaplanMeier requires observations".into());
                }
                observations.sort_by(|left, right| {
                    left.0
                        .partial_cmp(&right.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let mut at_risk = observations.len();
                let mut survival = 1.0_f64;
                let mut points = vec![PlotPoint::new(0.0, 1.0)];
                let mut censored_points = Vec::new();
                let mut cumulative_variance = 0.0_f64;
                let mut lower_points = vec![PlotPoint::new(0.0, 1.0)];
                let mut upper_points = vec![PlotPoint::new(0.0, 1.0)];
                let mut index = 0;
                while index < observations.len() {
                    let time = observations[index].0;
                    let mut events_here = 0;
                    let mut censored_here = 0;
                    while index < observations.len() && (observations[index].0 - time).abs() < 1e-12
                    {
                        if observations[index].1 {
                            events_here += 1;
                        } else {
                            censored_here += 1;
                        }
                        index += 1;
                    }
                    if events_here > 0 {
                        let n_before = at_risk as f64;
                        let events_f = events_here as f64;
                        survival *= 1.0 - events_here as f64 / at_risk as f64;
                        points.push(PlotPoint::new(time, survival));
                        if n_before > events_f {
                            cumulative_variance += events_f / (n_before * (n_before - events_f));
                        } else {
                            cumulative_variance = f64::INFINITY;
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::KaplanMeierConfidence
                                | GraphType::KaplanMeierConfidenceCensored
                        ) {
                            let (lower, upper) = if cumulative_variance.is_finite() {
                                let margin = 1.96 * survival * cumulative_variance.sqrt();
                                (
                                    (survival - margin).clamp(0.0, 1.0),
                                    (survival + margin).clamp(0.0, 1.0),
                                )
                            } else {
                                (0.0, 0.0)
                            };
                            lower_points.push(PlotPoint::new(time, lower));
                            upper_points.push(PlotPoint::new(time, upper));
                        }
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::KaplanMeierCensored | GraphType::KaplanMeierConfidenceCensored
                    ) && censored_here > 0
                    {
                        censored_points.push(PlotPoint::new(time, survival));
                    }
                    at_risk -= events_here + censored_here;
                }
                plot.line(
                    Line::new(points)
                        .mode(LineMode::HorizontalStep)
                        .name("survival"),
                );
                if !censored_points.is_empty() {
                    plot.points(Points::new(censored_points).name("censored"));
                }
                if matches!(
                    self.graph_type,
                    GraphType::KaplanMeierConfidence | GraphType::KaplanMeierConfidenceCensored
                ) {
                    plot.line(
                        Line::new(lower_points)
                            .mode(LineMode::HorizontalStep)
                            .name("lower"),
                    );
                    plot.line(
                        Line::new(upper_points)
                            .mode(LineMode::HorizontalStep)
                            .name("upper"),
                    );
                }
            }
            GraphType::KaplanMeierGrouped
            | GraphType::KaplanMeierGroupedCensored
            | GraphType::KaplanMeierGroupedConfidence
            | GraphType::KaplanMeierGroupedConfidenceCensored => {
                let events = self
                    .y_column(table)
                    .ok_or("KaplanMeierGrouped requires a Y column")?;
                let times = self.x_column(table, events.len());
                let group_name = self
                    .mapping
                    .group
                    .as_ref()
                    .map(|column| column.0.as_str())
                    .or_else(|| {
                        table
                            .columns
                            .iter()
                            .find(|column| column.role == ColumnRole::Group)
                            .map(|column| column.name.as_str())
                    })
                    .ok_or("KaplanMeierGrouped requires a group column")?;
                let group_values = table
                    .column(group_name)
                    .and_then(|column| column.values.as_strings())
                    .ok_or("KaplanMeierGrouped group column must be text")?;
                let length = times.len().min(events.len()).min(group_values.len());
                let mut labels = Vec::new();
                for label in group_values.iter().take(length) {
                    if !label.is_empty() && !labels.contains(label) {
                        labels.push(label.clone());
                    }
                }
                labels.sort();
                for label in labels {
                    let mut observations = Vec::new();
                    for index in 0..length {
                        if &group_values[index] != &label {
                            continue;
                        }
                        let time = times[index];
                        let event = events[index];
                        if time.is_finite() && event.is_finite() {
                            observations.push((time, event > 0.5));
                        }
                    }
                    if observations.is_empty() {
                        continue;
                    }
                    observations.sort_by(|left, right| {
                        left.0
                            .partial_cmp(&right.0)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let mut at_risk = observations.len();
                    let mut survival = 1.0_f64;
                    let mut points = vec![PlotPoint::new(0.0, 1.0)];
                    let mut censored_points = Vec::new();
                    let mut cumulative_variance = 0.0_f64;
                    let mut lower_points = vec![PlotPoint::new(0.0, 1.0)];
                    let mut upper_points = vec![PlotPoint::new(0.0, 1.0)];
                    let mut index = 0;
                    while index < observations.len() {
                        let time = observations[index].0;
                        let mut events_here = 0;
                        let mut censored_here = 0;
                        while index < observations.len()
                            && (observations[index].0 - time).abs() < 1e-12
                        {
                            if observations[index].1 {
                                events_here += 1;
                            } else {
                                censored_here += 1;
                            }
                            index += 1;
                        }
                        if events_here > 0 {
                            let n_before = at_risk as f64;
                            let events_f = events_here as f64;
                            survival *= 1.0 - events_here as f64 / at_risk as f64;
                            points.push(PlotPoint::new(time, survival));
                            if n_before > events_f {
                                cumulative_variance +=
                                    events_f / (n_before * (n_before - events_f));
                            } else {
                                cumulative_variance = f64::INFINITY;
                            }
                            if self.graph_type == GraphType::KaplanMeierGroupedConfidence {
                                let (lower, upper) = if cumulative_variance.is_finite() {
                                    let margin = 1.96 * survival * cumulative_variance.sqrt();
                                    (
                                        (survival - margin).clamp(0.0, 1.0),
                                        (survival + margin).clamp(0.0, 1.0),
                                    )
                                } else {
                                    (0.0, 0.0)
                                };
                                lower_points.push(PlotPoint::new(time, lower));
                                upper_points.push(PlotPoint::new(time, upper));
                            }
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::KaplanMeierGroupedCensored
                                | GraphType::KaplanMeierGroupedConfidenceCensored
                        ) && censored_here > 0
                        {
                            censored_points.push(PlotPoint::new(time, survival));
                        }
                        at_risk -= events_here + censored_here;
                    }
                    plot.line(
                        Line::new(points)
                            .mode(LineMode::HorizontalStep)
                            .name(label.clone()),
                    );
                    if !censored_points.is_empty() {
                        plot.points(Points::new(censored_points).name(format!("censored {label}")));
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::KaplanMeierGroupedConfidence
                            | GraphType::KaplanMeierGroupedConfidenceCensored
                    ) {
                        plot.line(
                            Line::new(lower_points)
                                .mode(LineMode::HorizontalStep)
                                .name(format!("lower {label}")),
                        );
                        plot.line(
                            Line::new(upper_points)
                                .mode(LineMode::HorizontalStep)
                                .name(format!("upper {label}")),
                        );
                    }
                }
            }
            GraphType::GroupedQQPlot => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedQQPlot requires Y columns".into());
                }
                for (series_index, values) in series.into_iter().enumerate() {
                    plot.qq_plot(QQPlot::new(values).name(format!("qq {series_index}")));
                }
            }
            GraphType::Ridgeline => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("Ridgeline requires Y columns".into());
                }
                plot.ridgeline(Ridgeline::new(series).name(self.graph_type.name()));
            }
            GraphType::Parallel => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| {
                        column
                            .values
                            .as_f64()
                            .map(|values| (column.name.clone(), values.to_vec()))
                    })
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("Parallel requires at least two numeric columns".into());
                }
                let labels = columns
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect::<Vec<_>>();
                let series = (0..columns[0].1.len())
                    .map(|index| {
                        columns
                            .iter()
                            .map(|(_, values)| values.get(index).copied().unwrap_or(f64::NAN))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.parallel(
                    Parallel::new(series)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::RowLine => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("RowLine requires at least two numeric columns".into());
                }
                let rows = (0..columns[0].len())
                    .map(|index| {
                        columns
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(f64::NAN))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.row_line(RowLine::new(rows).name(self.graph_type.name()));
            }
            GraphType::FloatingBars3D => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(4)
                    .collect::<Vec<_>>();
                if columns.len() < 4 {
                    return Err("FloatingBars3D requires four numeric columns".into());
                }
                let count = columns.iter().map(Vec::len).min().unwrap_or(0);
                let bars = (0..count)
                    .map(|index| {
                        (
                            columns[0][index],
                            columns[1][index],
                            columns[2][index],
                            columns[3][index],
                        )
                    })
                    .collect::<Vec<_>>();
                plot.floating_bars3d(FloatingBars3D::new(bars).name(self.graph_type.name()));
            }
            GraphType::SurfaceXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("SurfaceXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("SurfaceXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("SurfaceXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    (0..bins)
                        .map(|row| {
                            (0..bins)
                                .map(|col| {
                                    if counts[row][col] > 0.0 {
                                        sum[row][col] / counts[row][col]
                                    } else {
                                        f64::NAN
                                    }
                                })
                                .collect()
                        })
                        .collect(),
                    (0..bins)
                        .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                        .collect(),
                    (0..bins)
                        .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                        .collect(),
                );
                plot.surface3d(Surface3D::new(matrix).name(self.graph_type.name()));
            }
            GraphType::Ternary3DSurface | GraphType::Ternary3DSurfaceContour => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(4)
                    .collect::<Vec<_>>();
                if columns.len() < 4 {
                    return Err("Ternary3DSurface requires four numeric columns".into());
                }
                let count = columns.iter().map(Vec::len).min().unwrap_or(0);
                let mut points = Vec::with_capacity(count);
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    let (a, b, c, z) = (
                        columns[0][index],
                        columns[1][index],
                        columns[2][index],
                        columns[3][index],
                    );
                    if !(a.is_finite() && b.is_finite() && c.is_finite() && z.is_finite()) {
                        continue;
                    }
                    let x = b + c * 0.5;
                    let y = c * 0.866_025_403_784_438_6;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    points.push((x, y, z));
                }
                if points.is_empty() {
                    return Err("Ternary3DSurface requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for (x, y, z) in points {
                    let col = ((x - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z;
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    (0..bins)
                        .map(|row| {
                            (0..bins)
                                .map(|col| {
                                    if counts[row][col] > 0.0 {
                                        sum[row][col] / counts[row][col]
                                    } else {
                                        f64::NAN
                                    }
                                })
                                .collect()
                        })
                        .collect(),
                    (0..bins)
                        .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                        .collect(),
                    (0..bins)
                        .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                        .collect(),
                );
                let mut surface = Surface3D::new(matrix).name(self.graph_type.name());
                if self.graph_type == GraphType::Ternary3DSurfaceContour {
                    surface = surface.projection(true);
                }
                plot.surface3d(surface);
            }
            GraphType::ContourXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("ContourXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("ContourXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("ContourXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    (0..bins)
                        .map(|row| {
                            (0..bins)
                                .map(|col| {
                                    if counts[row][col] > 0.0 {
                                        sum[row][col] / counts[row][col]
                                    } else {
                                        f64::NAN
                                    }
                                })
                                .collect()
                        })
                        .collect(),
                    (0..bins)
                        .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                        .collect(),
                    (0..bins)
                        .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                        .collect(),
                );
                plot.contour(Contour::new(matrix).name(self.graph_type.name()));
            }
            GraphType::HeatmapXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("HeatmapXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("HeatmapXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("HeatmapXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let z_matrix = (0..bins)
                    .map(|row| {
                        (0..bins)
                            .map(|col| {
                                if counts[row][col] > 0.0 {
                                    sum[row][col] / counts[row][col]
                                } else {
                                    f64::NAN
                                }
                            })
                            .collect()
                    })
                    .collect();
                plot.heatmap(Heatmap::new(z_matrix).name(self.graph_type.name()));
            }
            GraphType::BubbleMatrixXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("BubbleMatrixXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self
                    .mapping
                    .z
                    .as_ref()
                    .ok_or("BubbleMatrixXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("BubbleMatrixXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    (0..bins)
                        .map(|row| {
                            (0..bins)
                                .map(|col| {
                                    if counts[row][col] > 0.0 {
                                        sum[row][col] / counts[row][col]
                                    } else {
                                        f64::NAN
                                    }
                                })
                                .collect()
                        })
                        .collect(),
                    (0..bins)
                        .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                        .collect(),
                    (0..bins)
                        .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                        .collect(),
                );
                plot.bubble_matrix(BubbleMatrix::new(matrix).name(self.graph_type.name()));
            }
            GraphType::PolarHeatmapXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("PolarHeatmapXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self
                    .mapping
                    .z
                    .as_ref()
                    .ok_or("PolarHeatmapXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("PolarHeatmapXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    (0..bins)
                        .map(|row| {
                            (0..bins)
                                .map(|col| {
                                    if counts[row][col] > 0.0 {
                                        sum[row][col] / counts[row][col]
                                    } else {
                                        f64::NAN
                                    }
                                })
                                .collect()
                        })
                        .collect(),
                    (0..bins)
                        .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                        .collect(),
                    (0..bins)
                        .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                        .collect(),
                );
                plot.polar_heatmap(PolarHeatmap::new(matrix).name(self.graph_type.name()));
            }
            GraphType::WindroseXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("WindroseXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("WindroseXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("WindroseXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    (0..bins)
                        .map(|row| {
                            (0..bins)
                                .map(|col| {
                                    if counts[row][col] > 0.0 {
                                        sum[row][col] / counts[row][col]
                                    } else {
                                        f64::NAN
                                    }
                                })
                                .collect()
                        })
                        .collect(),
                    (0..bins)
                        .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                        .collect(),
                    (0..bins)
                        .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                        .collect(),
                );
                plot.windrose(Windrose::new(matrix).name(self.graph_type.name()));
            }
            GraphType::Andrews => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("Andrews requires at least two numeric columns".into());
                }
                let series = (0..columns[0].len())
                    .map(|index| {
                        columns
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(f64::NAN))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.andrews(Andrews::new(series).name(self.graph_type.name()));
            }
            GraphType::DensityDots => {
                let y = self
                    .y_column(table)
                    .ok_or("Density Dots requires a Y column")?;
                let x = self.x_column(table, y.len());
                let points = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .map(|(x, y)| PlotPoint::new(x, y))
                    .collect::<Vec<_>>();
                plot.density_dots(DensityDots::new(points).name(self.graph_type.name()));
            }
            GraphType::GroupedDensityDots => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedDensityDots requires Y columns".into());
                }
                let mut points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    for value in values {
                        points.push(PlotPoint::new(group_index as f64, *value));
                    }
                }
                plot.density_dots(DensityDots::new(points).name(self.graph_type.name()));
            }
            GraphType::Rug => {
                let y = self.y_column(table).ok_or("Rug requires a Y column")?;
                let x = self.x_column(table, y.len());
                plot.rug(Rug::new(x).name(self.graph_type.name()));
            }
            GraphType::StackedColumn
            | GraphType::StackedColumn100
            | GraphType::StackedBar
            | GraphType::StackedBar100 => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedColumn requires Y columns".into());
                }
                let series = if matches!(
                    self.graph_type,
                    GraphType::StackedColumn100 | GraphType::StackedBar100
                ) {
                    normalize_series(series)
                } else {
                    series
                };
                plot.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(matches!(
                            self.graph_type,
                            GraphType::StackedBar | GraphType::StackedBar100
                        ))
                        .name(self.graph_type.name()),
                );
            }
            GraphType::GroupedColumn
            | GraphType::GroupedBar
            | GraphType::GroupedColumnError
            | GraphType::GroupedBarError => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedColumn requires Y columns".into());
                }
                let is_error = matches!(
                    self.graph_type,
                    GraphType::GroupedColumnError | GraphType::GroupedBarError
                );
                let errors = if is_error {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let chart = GroupedBarChart::new(series)
                    .horizontal(matches!(
                        self.graph_type,
                        GraphType::GroupedBar | GraphType::GroupedBarError
                    ))
                    .errors(errors)
                    .name(self.graph_type.name());
                plot.grouped_bar_chart(chart);
            }
            GraphType::StackedArea | GraphType::StackedArea100 => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedArea requires Y columns".into());
                }
                plot.stacked_area(
                    StackedArea::new(series)
                        .normalized(self.graph_type == GraphType::StackedArea100)
                        .name(self.graph_type.name()),
                );
            }
            GraphType::Area => {
                let points = self.points(table).ok_or("Area requires an X/Y column")?;
                plot.area(Area::new(points).name(self.graph_type.name()));
            }
            GraphType::FilledArea | GraphType::ErrorBand => {
                let upper = self
                    .points(table)
                    .ok_or("FilledArea requires an X/Y column")?;
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .map(|values| {
                        let y = self.y_column(table).unwrap_or_default();
                        let x = self.x_column(table, y.len());
                        x.into_iter()
                            .zip(values.iter().copied())
                            .map(|(x, y)| PlotPoint::new(x, y))
                            .collect::<Vec<_>>()
                    })
                    .ok_or_else(|| "FilledArea/ErrorBand requires lower column".to_string())?;
                plot.filled_area(FilledArea::new(upper, PlotPoints::from(lower)));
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
                let y = self
                    .y_column(table)
                    .ok_or("Histogram requires a Y column")?;
                plot.histogram(
                    Histogram::new(y.to_vec())
                        .bins(20)
                        .name(self.graph_type.name()),
                );
                if matches!(
                    self.graph_type,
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
                    let mut sorted = y.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if !sorted.is_empty() {
                        let len = sorted.len();
                        let mut box_plot = BoxPlot::new([BoxElem::new(
                            0.0,
                            sorted[0],
                            quantile(&sorted, 0.25),
                            quantile(&sorted, 0.5),
                            quantile(&sorted, 0.75),
                            sorted[len - 1],
                            0.6,
                        )])
                        .name("box");
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxMean
                                | GraphType::HistogramBoxMeanOutliers
                                | GraphType::HistogramBoxMeanViolin
                                | GraphType::HistogramBoxMeanViolinOutliers
                                | GraphType::HistogramBoxMeanScatter
                                | GraphType::HistogramBoxMeanScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatter
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            let mean = y.iter().copied().sum::<f64>() / len as f64;
                            box_plot = box_plot.means([mean]);
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxOutliers
                                | GraphType::HistogramBoxMeanOutliers
                                | GraphType::HistogramBoxViolinOutliers
                                | GraphType::HistogramBoxMeanViolinOutliers
                                | GraphType::HistogramBoxScatterOutliers
                                | GraphType::HistogramBoxMeanScatterOutliers
                                | GraphType::HistogramBoxViolinScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            let q1 = quantile(&sorted, 0.25);
                            let q3 = quantile(&sorted, 0.75);
                            let iqr = q3 - q1;
                            let outliers = y
                                .iter()
                                .copied()
                                .filter(|value| {
                                    value.is_finite()
                                        && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                                })
                                .collect::<Vec<_>>();
                            box_plot = box_plot.outliers([outliers]);
                        }
                        plot.item_on_right(box_plot);
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxViolin
                                | GraphType::HistogramBoxMeanViolin
                                | GraphType::HistogramBoxViolinOutliers
                                | GraphType::HistogramBoxMeanViolinOutliers
                                | GraphType::HistogramBoxViolinScatter
                                | GraphType::HistogramBoxMeanViolinScatter
                                | GraphType::HistogramBoxViolinScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            plot.item_on_right(
                                Violin::new(y.to_vec()).at(0.0).width(0.5).name("violin"),
                            );
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxScatter
                                | GraphType::HistogramBoxMeanScatter
                                | GraphType::HistogramBoxScatterOutliers
                                | GraphType::HistogramBoxMeanScatterOutliers
                                | GraphType::HistogramBoxViolinScatter
                                | GraphType::HistogramBoxMeanViolinScatter
                                | GraphType::HistogramBoxViolinScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            plot.item_on_right(
                                Points::new(
                                    y.iter()
                                        .map(|value| PlotPoint::new(0.0, *value))
                                        .collect::<Vec<_>>(),
                                )
                                .name("scatter"),
                            );
                        }
                    }
                }
            }
            GraphType::GroupedHistogram => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedHistogram requires Y columns".into());
                }
                let min = series
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|value| value.is_finite())
                    .fold(f64::INFINITY, f64::min);
                let max = series
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|value| value.is_finite())
                    .fold(f64::NEG_INFINITY, f64::max);
                if !min.is_finite() || !max.is_finite() {
                    return Err("GroupedHistogram requires finite data".into());
                }
                let bins = 20;
                let range = (max - min).max(1e-12);
                let bin_width = range / bins as f64;
                let bar_width = 0.8 / series.len() as f64;
                let mut bars = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let mut counts = vec![0_usize; bins];
                    for value in values.iter().copied().filter(|value| value.is_finite()) {
                        let index = (((value - min) / bin_width).floor() as isize)
                            .clamp(0, bins as isize - 1)
                            as usize;
                        counts[index] += 1;
                    }
                    let offset =
                        (series_index as f64 - (series.len() as f64 - 1.0) / 2.0) * bar_width;
                    for (bin, count) in counts.into_iter().enumerate() {
                        if count > 0 {
                            bars.push(Bar::new(bin as f64 + 0.5 + offset, count as f64, bar_width));
                        }
                    }
                }
                plot.bar_chart(BarChart::new(bars).name(self.graph_type.name()));
            }
            GraphType::HistogramDistribution => {
                let y = self
                    .y_column(table)
                    .ok_or("HistogramDistribution requires a Y column")?;
                plot.histogram_distribution(
                    HistogramDistribution::new(y.to_vec()).name(self.graph_type.name()),
                );
            }
            GraphType::StackedHistogram | GraphType::StackedHistogram100 => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedHistogram requires Y columns".into());
                }
                let mut histogram = StackedHistogram::new(series).name(self.graph_type.name());
                if self.graph_type == GraphType::StackedHistogram100 {
                    histogram = histogram.mode(StackedHistogramMode::Percent);
                }
                plot.stacked_histogram(histogram);
            }
            GraphType::StackedHeatmap3D | GraphType::StackedSurface3D => {
                let numeric = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("StackedHeatmap3D requires X, Y and at least one Z column".into());
                }
                let x = &numeric[0];
                let y = &numeric[1];
                let count = x.len().min(y.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("StackedHeatmap3D requires finite data".into());
                }
                let bins = 16usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut layers = Vec::new();
                for z_column in numeric.iter().skip(2) {
                    let mut sum = vec![vec![0.0_f64; bins]; bins];
                    let mut counts = vec![vec![0.0_f64; bins]; bins];
                    for index in 0..count {
                        let Some(value) = z_column.get(index).copied() else {
                            continue;
                        };
                        if !(x[index].is_finite() && y[index].is_finite() && value.is_finite()) {
                            continue;
                        }
                        let col = ((x[index] - min_x) / span_x * bins as f64)
                            .floor()
                            .clamp(0.0, (bins - 1) as f64)
                            as usize;
                        let row = ((y[index] - min_y) / span_y * bins as f64)
                            .floor()
                            .clamp(0.0, (bins - 1) as f64)
                            as usize;
                        sum[row][col] += value;
                        counts[row][col] += 1.0;
                    }
                    layers.push(Matrix::with_xy(
                        (0..bins)
                            .map(|row| {
                                (0..bins)
                                    .map(|col| {
                                        if counts[row][col] > 0.0 {
                                            sum[row][col] / counts[row][col]
                                        } else {
                                            f64::NAN
                                        }
                                    })
                                    .collect()
                            })
                            .collect(),
                        (0..bins)
                            .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                            .collect(),
                        (0..bins)
                            .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                            .collect(),
                    ));
                }
                let mut heatmap = StackedHeatmap3D::new(layers).name(self.graph_type.name());
                if self.graph_type == GraphType::StackedSurface3D {
                    heatmap = heatmap.surface(true);
                }
                plot.stacked_heatmap3d(heatmap);
            }
            GraphType::Histogram3D => {
                let y = self
                    .y_column(table)
                    .ok_or("Histogram3D requires a Y column")?;
                let x = self.x_column(table, y.len());
                let count = x.len().min(y.len());
                if count == 0 {
                    return Err("Histogram3D requires data".into());
                }
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("Histogram3D requires finite data".into());
                }
                let bins = 10usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut z = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    let px = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let py = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    z[py][px] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    z,
                    (0..bins).map(|index| index as f64).collect(),
                    (0..bins).map(|index| index as f64).collect(),
                );
                plot.bars3d(Bars3D::new(matrix).name(self.graph_type.name()));
            }
            GraphType::Violin => {
                let y = self.y_column(table).ok_or("Violin requires a Y column")?;
                plot.violin(Violin::new(y.to_vec()).name(self.graph_type.name()));
            }
            GraphType::GroupedViolin | GraphType::GroupedViolinScatter => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedViolin requires Y columns".into());
                }
                let mut points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    plot.violin(
                        Violin::new(values.clone())
                            .at(x)
                            .name(format!("violin {group_index}")),
                    );
                    if self.graph_type == GraphType::GroupedViolinScatter {
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                            points.push(PlotPoint::new(x + jitter, value));
                        }
                    }
                }
                if self.graph_type == GraphType::GroupedViolinScatter {
                    plot.points(Points::new(points).name("points"));
                }
            }
            GraphType::BoxChart => {
                let y = self.y_column(table).ok_or("BoxChart requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxChart requires data".into());
                }
                let len = sorted.len();
                let box_elem = BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.6,
                );
                plot.box_plot(BoxPlot::new([box_elem]).name(self.graph_type.name()));
            }
            GraphType::BoxScatter
            | GraphType::BoxOutliersScatter
            | GraphType::BoxMeanOutliersScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("BoxScatter requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxScatter requires data".into());
                }
                let len = sorted.len();
                let box_elem = BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.6,
                );
                let mut box_plot = BoxPlot::new([box_elem]).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::BoxOutliersScatter | GraphType::BoxMeanOutliersScatter
                ) {
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    let outliers = y
                        .iter()
                        .copied()
                        .filter(|value| {
                            value.is_finite()
                                && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        })
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                if self.graph_type == GraphType::BoxMeanOutliersScatter {
                    box_plot =
                        box_plot.means([y.iter().copied().sum::<f64>() / y.len().max(1) as f64]);
                }
                plot.box_plot(box_plot);
                let points = y
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, value)| {
                        let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.32;
                        PlotPoint::new(jitter, value)
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("scatter"));
            }
            GraphType::Raincloud
            | GraphType::RaincloudMean
            | GraphType::RaincloudOutliers
            | GraphType::RaincloudMeanOutliers => {
                let y = self
                    .y_column(table)
                    .ok_or("Raincloud requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("Raincloud requires data".into());
                }
                let len = sorted.len();
                let box_elem = BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.32,
                );
                plot.violin(Violin::new(y.to_vec()).at(0.0).width(0.6).name("violin"));
                let mut box_plot = BoxPlot::new([box_elem]).name("box");
                if matches!(
                    self.graph_type,
                    GraphType::RaincloudMean | GraphType::RaincloudMeanOutliers
                ) {
                    let mean = y.iter().copied().sum::<f64>() / len as f64;
                    box_plot = box_plot.means([mean]);
                }
                if matches!(
                    self.graph_type,
                    GraphType::RaincloudOutliers | GraphType::RaincloudMeanOutliers
                ) {
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    let outliers = y
                        .iter()
                        .copied()
                        .filter(|value| {
                            value.is_finite()
                                && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        })
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                plot.box_plot(box_plot);
                let points = y
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, value)| {
                        let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        PlotPoint::new(jitter, value)
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
            }
            GraphType::GroupedRaincloud
            | GraphType::GroupedRaincloudMean
            | GraphType::GroupedRaincloudOutliers
            | GraphType::GroupedRaincloudMeanOutliers => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedRaincloud requires Y columns".into());
                }
                let mut all_points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    let mut sorted = values.clone();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if sorted.is_empty() {
                        continue;
                    }
                    let len = sorted.len();
                    let box_elem = BoxElem::new(
                        x,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.32,
                    );
                    plot.violin(
                        Violin::new(values.clone())
                            .at(x)
                            .width(0.6)
                            .name(format!("violin {group_index}")),
                    );
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let mut box_plot = BoxPlot::new([box_elem]).name(format!("box {group_index}"));
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedRaincloudMean | GraphType::GroupedRaincloudMeanOutliers
                    ) {
                        box_plot =
                            box_plot.means([values.iter().copied().sum::<f64>() / len as f64]);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedRaincloudOutliers
                            | GraphType::GroupedRaincloudMeanOutliers
                    ) {
                        let iqr = q3 - q1;
                        let outliers = values
                            .iter()
                            .copied()
                            .filter(|value| {
                                value.is_finite()
                                    && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            })
                            .collect::<Vec<_>>();
                        box_plot = box_plot.outliers([outliers]);
                    }
                    plot.box_plot(box_plot);
                    for (sample_index, value) in values.iter().copied().enumerate() {
                        let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        all_points.push(PlotPoint::new(x + jitter, value));
                    }
                }
                plot.points(Points::new(all_points).name("points"));
            }
            GraphType::BoxMean => {
                let y = self.y_column(table).ok_or("BoxMean requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxMean requires data".into());
                }
                let len = sorted.len();
                let mean = y.iter().copied().sum::<f64>() / len as f64;
                plot.box_plot(
                    BoxPlot::new([BoxElem::new(
                        0.0,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.6,
                    )])
                    .means([mean])
                    .name(self.graph_type.name()),
                );
            }
            GraphType::BoxOutliers | GraphType::BoxMeanOutliers => {
                let y = self
                    .y_column(table)
                    .ok_or("BoxOutliers requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxOutliers requires data".into());
                }
                let len = sorted.len();
                let q1 = quantile(&sorted, 0.25);
                let q3 = quantile(&sorted, 0.75);
                let iqr = q3 - q1;
                let low = q1 - 1.5 * iqr;
                let high = q3 + 1.5 * iqr;
                let outliers = y
                    .iter()
                    .copied()
                    .filter(|value| value.is_finite() && (*value < low || *value > high))
                    .collect::<Vec<_>>();
                let mut box_plot = BoxPlot::new([BoxElem::new(
                    0.0,
                    sorted[0],
                    q1,
                    quantile(&sorted, 0.5),
                    q3,
                    sorted[len - 1],
                    0.6,
                )])
                .outliers([outliers])
                .name(self.graph_type.name());
                if self.graph_type == GraphType::BoxMeanOutliers {
                    let mean = y.iter().copied().sum::<f64>() / len as f64;
                    box_plot = box_plot.means([mean]);
                }
                plot.box_plot(box_plot);
            }
            GraphType::GroupedBox
            | GraphType::GroupedBoxMean
            | GraphType::GroupedBoxOutliers
            | GraphType::GroupedBoxMeanOutliers
            | GraphType::GroupedBoxScatter
            | GraphType::GroupedBoxMeanScatter
            | GraphType::GroupedBoxOutliersScatter
            | GraphType::GroupedBoxMeanOutliersScatter => {
                let mut boxes = Vec::new();
                let mut means = Vec::new();
                let mut outlier_groups = Vec::new();
                for (index, column) in table.columns.iter().enumerate() {
                    if column.role != ColumnRole::Y {
                        continue;
                    }
                    let Some(values) = column.values.as_f64() else {
                        continue;
                    };
                    let mut sorted = values.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if sorted.is_empty() {
                        continue;
                    }
                    let len = sorted.len();
                    means.push(values.iter().copied().sum::<f64>() / len as f64);
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    outlier_groups.push(
                        values
                            .iter()
                            .copied()
                            .filter(|value| {
                                value.is_finite()
                                    && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            })
                            .collect::<Vec<_>>(),
                    );
                    boxes.push(BoxElem::new(
                        index as f64,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.6,
                    ));
                }
                if boxes.is_empty() {
                    return Err("GroupedBox requires Y columns".into());
                }
                let mut box_plot = BoxPlot::new(boxes).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxMean
                        | GraphType::GroupedBoxMeanOutliers
                        | GraphType::GroupedBoxMeanScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    box_plot = box_plot.means(means);
                }
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxOutliers
                        | GraphType::GroupedBoxMeanOutliers
                        | GraphType::GroupedBoxOutliersScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    box_plot = box_plot.outliers(outlier_groups);
                }
                plot.box_plot(box_plot);
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxScatter
                        | GraphType::GroupedBoxMeanScatter
                        | GraphType::GroupedBoxOutliersScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    let mut points = Vec::new();
                    let mut group_index = 0usize;
                    for column in &table.columns {
                        if column.role != ColumnRole::Y {
                            continue;
                        }
                        let Some(values) = column.values.as_f64() else {
                            continue;
                        };
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            if !value.is_finite() {
                                continue;
                            }
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.32;
                            points.push(PlotPoint::new(group_index as f64 + jitter, value));
                        }
                        group_index += 1;
                    }
                    plot.points(Points::new(points).name("scatter"));
                }
            }
            GraphType::BoxViolin
            | GraphType::BoxMeanViolin
            | GraphType::BoxViolinScatter
            | GraphType::BoxMeanViolinScatter
            | GraphType::BoxOutliersViolin
            | GraphType::BoxMeanOutliersViolin
            | GraphType::BoxOutliersViolinScatter
            | GraphType::BoxMeanOutliersViolinScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("BoxViolin requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxViolin requires data".into());
                }
                let len = sorted.len();
                let mut box_plot = BoxPlot::new([BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.6,
                )])
                .name("box");
                if matches!(
                    self.graph_type,
                    GraphType::BoxMeanViolin
                        | GraphType::BoxMeanViolinScatter
                        | GraphType::BoxMeanOutliersViolin
                        | GraphType::BoxMeanOutliersViolinScatter
                ) {
                    let mean = y.iter().copied().sum::<f64>() / y.len().max(1) as f64;
                    box_plot = box_plot.means([mean]);
                }
                if matches!(
                    self.graph_type,
                    GraphType::BoxOutliersViolin
                        | GraphType::BoxMeanOutliersViolin
                        | GraphType::BoxOutliersViolinScatter
                        | GraphType::BoxMeanOutliersViolinScatter
                ) {
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    let outliers = y
                        .iter()
                        .copied()
                        .filter(|value| {
                            value.is_finite()
                                && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        })
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                plot.box_plot(box_plot);
                plot.violin(Violin::new(y.to_vec()).at(0.0).width(0.5).name("violin"));
                if matches!(
                    self.graph_type,
                    GraphType::BoxViolinScatter
                        | GraphType::BoxMeanViolinScatter
                        | GraphType::BoxOutliersViolinScatter
                        | GraphType::BoxMeanOutliersViolinScatter
                ) {
                    let points = y
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(index, value)| {
                            let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.4;
                            PlotPoint::new(jitter, value)
                        })
                        .collect::<Vec<_>>();
                    plot.points(Points::new(points).name("points"));
                }
            }
            GraphType::GroupedBoxViolin
            | GraphType::GroupedBoxViolinScatter
            | GraphType::GroupedBoxMeanViolin
            | GraphType::GroupedBoxMeanViolinScatter
            | GraphType::GroupedBoxOutliersViolin
            | GraphType::GroupedBoxMeanOutliersViolin
            | GraphType::GroupedBoxOutliersViolinScatter
            | GraphType::GroupedBoxMeanOutliersViolinScatter => {
                let mut boxes = Vec::new();
                let mut means = Vec::new();
                let mut points = Vec::new();
                let mut outlier_groups = Vec::new();
                for (index, column) in table.columns.iter().enumerate() {
                    if column.role != ColumnRole::Y {
                        continue;
                    }
                    let Some(values) = column.values.as_f64() else {
                        continue;
                    };
                    let mut sorted = values.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if sorted.is_empty() {
                        continue;
                    }
                    let len = sorted.len();
                    means.push(values.iter().copied().sum::<f64>() / len as f64);
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    outlier_groups.push(
                        values
                            .iter()
                            .copied()
                            .filter(|value| {
                                value.is_finite()
                                    && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            })
                            .collect::<Vec<_>>(),
                    );
                    boxes.push(BoxElem::new(
                        index as f64,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.6,
                    ));
                    plot.violin(
                        Violin::new(values.to_vec())
                            .at(index as f64)
                            .width(0.5)
                            .name("violin"),
                    );
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedBoxViolinScatter
                            | GraphType::GroupedBoxMeanViolinScatter
                            | GraphType::GroupedBoxOutliersViolinScatter
                            | GraphType::GroupedBoxMeanOutliersViolinScatter
                    ) {
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            if !value.is_finite() {
                                continue;
                            }
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.4;
                            points.push(PlotPoint::new(index as f64 + jitter, value));
                        }
                    }
                }
                if boxes.is_empty() {
                    return Err("GroupedBoxViolin requires Y columns".into());
                }
                let mut box_plot = BoxPlot::new(boxes).name("boxes");
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxMeanViolin
                        | GraphType::GroupedBoxMeanViolinScatter
                        | GraphType::GroupedBoxMeanOutliersViolin
                        | GraphType::GroupedBoxMeanOutliersViolinScatter
                ) {
                    box_plot = box_plot.means(means);
                }
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxOutliersViolin
                        | GraphType::GroupedBoxMeanOutliersViolin
                        | GraphType::GroupedBoxOutliersViolinScatter
                        | GraphType::GroupedBoxMeanOutliersViolinScatter
                ) {
                    box_plot = box_plot.outliers(outlier_groups);
                }
                plot.box_plot(box_plot);
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxViolinScatter
                        | GraphType::GroupedBoxMeanViolinScatter
                        | GraphType::GroupedBoxOutliersViolinScatter
                        | GraphType::GroupedBoxMeanOutliersViolinScatter
                ) {
                    plot.points(Points::new(points).name("points"));
                }
            }
            GraphType::ProbabilityPlot => {
                let y = self
                    .y_column(table)
                    .ok_or("ProbabilityPlot requires a Y column")?;
                plot.qq_plot(QQPlot::new(y.to_vec()).name(self.graph_type.name()));
            }
            GraphType::GroupedProbabilityPlot => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedProbabilityPlot requires Y columns".into());
                }
                for (series_index, values) in series.into_iter().enumerate() {
                    plot.qq_plot(QQPlot::new(values).name(format!("probability {series_index}")));
                }
            }
            GraphType::Pie | GraphType::Doughnut => {
                let y = self.y_column(table).ok_or("Pie requires a Y column")?;
                let mut pie = Pie::new(y.iter().copied()).name(self.graph_type.name());
                if self.graph_type == GraphType::Doughnut {
                    pie = pie.inner_radius(0.55);
                }
                plot.pie(pie);
            }
            GraphType::Pie3D | GraphType::Donut3D => {
                let y = self.y_column(table).ok_or("Pie3D requires a Y column")?;
                let mut pie = Pie3D::new(y.iter().copied()).name(self.graph_type.name());
                if self.graph_type == GraphType::Donut3D {
                    pie = pie.inner_radius(0.5);
                }
                plot.pie3d(pie);
            }
            GraphType::Polygon => {
                let points = self
                    .points(table)
                    .ok_or("Polygon requires X/Y columns")?
                    .resolve(0.0..=0.0);
                plot.polygon(Polygon::new(points).name(self.graph_type.name()));
            }
            GraphType::Text => {
                let points = self
                    .points(table)
                    .ok_or("Text requires X/Y columns")?
                    .resolve(0.0..=0.0);
                let position = *points.first().ok_or("Text requires at least one point")?;
                let text = self
                    .labels(table, points.len())
                    .and_then(|labels| labels.into_iter().next())
                    .unwrap_or_else(|| self.graph_type.name().to_string());
                plot.text(Text::new(position, text).name(self.graph_type.name()));
            }
            GraphType::HLine => {
                let y = self
                    .y_column(table)
                    .and_then(|values| values.first().copied())
                    .ok_or("HLine requires a Y value")?;
                plot.hline(HLine::new(y).name(self.graph_type.name()));
            }
            GraphType::VLine => {
                let y = self.y_column(table).ok_or("VLine requires a Y column")?;
                let x = self
                    .x_column(table, y.len())
                    .first()
                    .copied()
                    .ok_or("VLine requires an X value")?;
                plot.vline(VLine::new(x).name(self.graph_type.name()));
            }
            GraphType::Span => {
                let y = self.y_column(table).ok_or("Span requires a Y column")?;
                let x = self.x_column(table, y.len());
                let minimum = x.iter().copied().fold(f64::INFINITY, f64::min);
                let maximum = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                if !minimum.is_finite() || !maximum.is_finite() {
                    return Err("Span requires finite X values".into());
                }
                plot.span(
                    Span::new()
                        .x_range(minimum, maximum)
                        .name(self.graph_type.name()),
                );
            }
            other => {
                return Err(format!(
                    "DataPlot does not yet support graph type {}",
                    other.name()
                ));
            }
        }
        Ok(())
    }

    /// 尝试转换成 Plot。
    pub fn try_into_plot(self) -> Result<Plot, String> {
        let table = self
            .table
            .clone()
            .map(|table| Arc::new(table.filtered_by_mask()));
        let matrix = self.matrix.clone();
        if table.is_none()
            && matrix.is_none()
            && self.image.is_none()
            && !matches!(
                self.graph_type,
                GraphType::Function3D | GraphType::Parametric3D
            )
        {
            return Err("DataPlot requires a table, matrix, or image".into());
        }
        let id = self.id.clone();
        let graph_type = self.graph_type;
        let bounds = self.bounds;
        let mut built = None;
        let mut plot = Plot::new(id);
        let mut error = None;
        plot = plot.build(|ui| {
            if let Some(bounds) = bounds {
                ui.set_bounds(bounds);
            }
            if let Err(err) = self.build_items(table.as_deref(), matrix.as_deref(), ui) {
                error = Some(err);
            }
        });
        if let Some(err) = error {
            built = Some(err);
        }
        match built {
            Some(err) => Err(err),
            None => {
                let _ = graph_type;
                Ok(plot)
            }
        }
    }

    /// 转换成 Plot；无效数据时返回空 Plot。
    pub fn into_plot(self) -> Plot {
        self.try_into_plot()
            .unwrap_or_else(|_| Plot::new("invalid-data-plot"))
    }
}

impl gpui::IntoElement for DataPlot {
    type Element = PlotElement;

    fn into_element(self) -> Self::Element {
        self.into_plot().into_element()
    }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let position = (sorted.len() - 1) as f64 * q.clamp(0.0, 1.0);
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let fraction = position - lower as f64;
    sorted[lower] * (1.0 - fraction) + sorted[upper] * fraction
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let a = a.to_array();
    let b = b.to_array();
    Color32::from_rgba_unmultiplied(
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
        (a[3] as f32 + (b[3] as f32 - a[3] as f32) * t) as u8,
    )
}

fn normalize_series(series: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let count = series.iter().map(Vec::len).max().unwrap_or(0);
    let mut result = vec![vec![0.0; count]; series.len()];
    for index in 0..count {
        let total = series
            .iter()
            .map(|values| values.get(index).copied().unwrap_or(0.0))
            .filter(|value| value.is_finite())
            .sum::<f64>();
        for (series_index, values) in series.iter().enumerate() {
            let value = values.get(index).copied().unwrap_or(0.0);
            result[series_index][index] = if total.abs() > 1e-12 {
                value / total * 100.0
            } else {
                0.0
            };
        }
    }
    result
}

fn polar_matrix_points(matrix: &Matrix) -> Vec<PlotPoint> {
    let rows = matrix.rows();
    let columns = matrix.columns();
    let mut points = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let Some(value) = matrix
                .z
                .get(row)
                .and_then(|values| values.get(column))
                .copied()
                .filter(|value| value.is_finite())
            else {
                continue;
            };
            let angle = if columns > 1 {
                column as f64 / (columns - 1) as f64 * std::f64::consts::TAU
            } else {
                0.0
            };
            points.push(PlotPoint::new(angle, value.abs()));
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Arc<DataTable> {
        Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 3.0, 2.0], ColumnRole::Y),
        )
    }

    #[test]
    fn builds_line_plot_from_table() {
        let plot = DataPlot::new(GraphType::LineSymbol)
            .id("line-from-data")
            .from_table(table())
            .x("X")
            .y("Y")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn builds_pie_plot_from_table() {
        let plot = DataPlot::new(GraphType::Pie)
            .id("pie-from-data")
            .from_table(table())
            .y("Y")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn missing_column_is_reported() {
        let result = DataPlot::new(GraphType::Line)
            .from_table(table())
            .y("Missing")
            .try_into_plot();
        assert!(result.is_err());
    }

    #[test]
    fn builds_contour_from_matrix() {
        let matrix = Matrix::new(vec![
            vec![0.0, 1.0, 2.0],
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
        ]);
        let plot = DataPlot::new(GraphType::ContourColorFill)
            .id("contour-from-matrix")
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn builds_new_statistical_and_2d_types() {
        for graph_type in [
            GraphType::Lollipop,
            GraphType::VerticalDropLine,
            GraphType::Beeswarm,
            GraphType::Waterfall,
            GraphType::Pareto,
            GraphType::Cdf,
            GraphType::SymmetryPlot,
            GraphType::Treemap,
            GraphType::Sunburst,
            GraphType::Polar,
            GraphType::Radar,
            GraphType::QQPlot,
            GraphType::Ridgeline,
            GraphType::DensityDots,
            GraphType::Rug,
            GraphType::StackedColumn100,
            GraphType::StackedBar,
            GraphType::StackedBar100,
            GraphType::StackedArea,
            GraphType::StackedArea100,
            GraphType::GroupedColumn,
            GraphType::GroupedBar,
            GraphType::HistogramDistribution,
            GraphType::BoxScatter,
            GraphType::ProbabilityPlot,
            GraphType::Histogram3D,
            GraphType::GroupedBox,
            GraphType::GroupedBoxMean,
            GraphType::GroupedBoxOutliers,
            GraphType::GroupedBoxMeanOutliers,
            GraphType::GroupedBoxViolin,
            GraphType::BoxViolin,
            GraphType::ColumnLine,
            GraphType::BoxMean,
            GraphType::BoxOutliers,
            GraphType::BoxMeanOutliers,
            GraphType::Bar,
            GraphType::BarLine,
            GraphType::RowLine,
            GraphType::Bridge,
            GraphType::StackedBridge,
            GraphType::StackedTotalBridge,
            GraphType::HorizontalStackedBridge,
            GraphType::HorizontalStackedTotalBridge,
            GraphType::HorizontalBridge,
            GraphType::Parallel,
            GraphType::Andrews,
            GraphType::StackedHistogram,
            GraphType::StackedHistogram100,
            GraphType::BubbleErrorY,
            GraphType::BubbleErrorX,
            GraphType::BubbleErrorXY,
            GraphType::PolarScatter,
            GraphType::RadarFilled,
            GraphType::PolarBar,
            GraphType::PolarArea,
            GraphType::Pie3D,
            GraphType::Donut3D,
        ] {
            let plot = DataPlot::new(graph_type)
                .from_table(table())
                .x("X")
                .y("Y")
                .try_into_plot();
            assert!(
                plot.is_ok(),
                "{} should build from a table",
                graph_type.name()
            );
        }
    }

    #[test]
    fn builds_ohlc_and_ternary_from_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
                .add_f64("Open", vec![1.0, 2.0, 2.5], ColumnRole::Y)
                .add_f64("High", vec![1.5, 2.5, 3.0], ColumnRole::Y)
                .add_f64("Low", vec![0.8, 1.5, 2.0], ColumnRole::Y)
                .add_f64("Close", vec![1.2, 2.2, 2.8], ColumnRole::Y)
                .add_f64("A", vec![0.7, 0.2, 0.1], ColumnRole::Y)
                .add_f64("B", vec![0.2, 0.6, 0.2], ColumnRole::Y)
                .add_f64("C", vec![0.1, 0.2, 0.7], ColumnRole::Y),
        );
        let candlestick = DataPlot::new(GraphType::Candlestick)
            .from_table(table.clone())
            .x("X")
            .ohlc("Open", "High", "Low", "Close")
            .try_into_plot();
        assert!(candlestick.is_ok());

        let ternary = DataPlot::new(GraphType::Ternary)
            .from_table(table.clone())
            .ternary("A", "B", "C")
            .try_into_plot();
        assert!(ternary.is_ok());

        let ternary_scatter = DataPlot::new(GraphType::TernaryScatter)
            .from_table(table)
            .ternary("A", "B", "C")
            .try_into_plot();
        assert!(ternary_scatter.is_ok());
    }

    #[test]
    fn surface_xyz_builds_from_xy_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::SurfaceXYZ)
            .from_table(table)
            .x("X")
            .y("Y")
            .z("Z")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn contour_xyz_builds_from_xy_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::ContourXYZ)
            .from_table(table)
            .x("X")
            .y("Y")
            .z("Z")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn heatmap_xyz_builds_from_xy_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::HeatmapXYZ)
            .from_table(table)
            .x("X")
            .y("Y")
            .z("Z")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn bubble_matrix_xyz_builds_from_xy_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::BubbleMatrixXYZ)
            .from_table(table)
            .x("X")
            .y("Y")
            .z("Z")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn polar_heatmap_xyz_builds_from_xy_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::PolarHeatmapXYZ)
            .from_table(table)
            .x("X")
            .y("Y")
            .z("Z")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn windrose_xyz_builds_from_xy_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::WindroseXYZ)
            .from_table(table)
            .x("X")
            .y("Y")
            .z("Z")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn ternary_3d_surface_builds_from_four_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("A", vec![0.2, 0.4, 0.1, 0.3], ColumnRole::Y)
                .add_f64("B", vec![0.6, 0.2, 0.3, 0.4], ColumnRole::Y)
                .add_f64("C", vec![0.2, 0.4, 0.6, 0.3], ColumnRole::Y)
                .add_f64("Z", vec![1.0, 2.0, 1.5, 2.5], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Ternary3DSurface)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("A", vec![0.2, 0.4, 0.1, 0.3], ColumnRole::Y)
                .add_f64("B", vec![0.6, 0.2, 0.3, 0.4], ColumnRole::Y)
                .add_f64("C", vec![0.2, 0.4, 0.6, 0.3], ColumnRole::Y)
                .add_f64("Z", vec![1.0, 2.0, 1.5, 2.5], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Ternary3DSurfaceContour)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn stacked_heatmap_3d_builds_from_multiple_z_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z1", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y)
                .add_f64("Z2", vec![1.0, 2.0, 2.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::StackedHeatmap3D)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y)
                .add_f64("Z1", vec![0.0, 1.0, 1.0, 2.0], ColumnRole::Y)
                .add_f64("Z2", vec![1.0, 2.0, 2.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::StackedSurface3D)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn vector_builds_from_four_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X1", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y1", vec![0.0, 1.0], ColumnRole::Y)
                .add_f64("X2", vec![1.0, 2.0], ColumnRole::X)
                .add_f64("Y2", vec![1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Vector)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn polar_quiver_builds_from_four_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Angle", vec![0.0, 90.0], ColumnRole::Y)
                .add_f64("Radius", vec![1.0, 1.0], ColumnRole::Y)
                .add_f64("Angle2", vec![90.0, 180.0], ColumnRole::Y)
                .add_f64("Radius2", vec![2.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::PolarQuiver)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn vector3d_builds_from_six_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 1.0], ColumnRole::Y)
                .add_f64("Z", vec![0.0, 1.0], ColumnRole::Y)
                .add_f64("DX", vec![1.0, 0.5], ColumnRole::Y)
                .add_f64("DY", vec![0.5, 1.0], ColumnRole::Y)
                .add_f64("DZ", vec![0.2, 0.3], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Vector3D)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn binned_scatter_builds_from_xy() {
        let plot = DataPlot::new(GraphType::BinnedScatter)
            .from_table(table())
            .x("X")
            .y("Y")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn sankey_builds_from_three_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Source", vec![0.0, 0.0, 1.0], ColumnRole::Y)
                .add_f64("Target", vec![2.0, 3.0, 3.0], ColumnRole::Y)
                .add_f64("Value", vec![2.0, 3.0, 4.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Sankey)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn double_y_builds_from_two_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![100.0, 80.0, 60.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::DoubleY)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn stacked_column_line_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::StackedColumnLine)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn grouped_column_line_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::GroupedColumnLine)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn interval_builds_from_lower_upper_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![2.0, 3.0], ColumnRole::Y)
                .add_f64("Lower", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("Upper", vec![3.0, 4.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Interval)
            .from_table(table)
            .lower("Lower")
            .upper("Upper")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn grouped_column_scatter_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::GroupedColumnScatter)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn stacked_column_scatter_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::StackedColumnScatter)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn column_scatter_builds_from_y_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::ColumnScatter)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn bar_scatter_builds_from_y_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::BarScatter)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn column_error_builds_from_error_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Error", vec![0.1, 0.2, 0.3], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::ColumnError)
            .from_table(table)
            .error_y("Error")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn bar_label_builds_from_label_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_text(
                    "Label",
                    vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
                    ColumnRole::Label,
                ),
        );
        let plot = DataPlot::new(GraphType::BarLabel)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn polar_bubble_builds_from_three_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Angle", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Radius", vec![1.0, 1.5, 2.0], ColumnRole::Y)
                .add_f64("Size", vec![0.5, 1.0, 1.5], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::PolarBubble)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn polar_symbol_and_area_symbol_build() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Angle", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Radius", vec![1.0, 1.5, 2.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::PolarSymbol)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::PolarAreaSymbol)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Angle", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Radius", vec![1.0, 1.5, 2.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::PolarAreaLine)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::PolarAreaLineSymbol)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn polar_bar_overlay_variants_build() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Angle", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Radius", vec![1.0, 1.5, 2.0], ColumnRole::Y),
        );
        for graph_type in [
            GraphType::PolarBarLine,
            GraphType::PolarBarScatter,
            GraphType::PolarBarArea,
            GraphType::PolarBarLineScatter,
            GraphType::PolarBarAreaLine,
            GraphType::PolarBarAreaScatter,
            GraphType::PolarBarAreaLineScatter,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn polar_heatmap_contour_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::PolarHeatmapContour)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        for graph_type in [
            GraphType::PolarHeatmapScatter,
            GraphType::PolarContourScatter,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_matrix(matrix.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn histogram_box_variants_build() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y),
        );
        for graph_type in [
            GraphType::HistogramBox,
            GraphType::HistogramBoxMean,
            GraphType::HistogramBoxOutliers,
            GraphType::HistogramBoxMeanOutliers,
            GraphType::HistogramBoxViolin,
            GraphType::HistogramBoxMeanViolin,
            GraphType::HistogramBoxViolinOutliers,
            GraphType::HistogramBoxMeanViolinOutliers,
            GraphType::HistogramBoxScatter,
            GraphType::HistogramBoxMeanScatter,
            GraphType::HistogramBoxScatterOutliers,
            GraphType::HistogramBoxMeanScatterOutliers,
            GraphType::HistogramBoxViolinScatter,
            GraphType::HistogramBoxMeanViolinScatter,
            GraphType::HistogramBoxViolinScatterOutliers,
            GraphType::HistogramBoxMeanViolinScatterOutliers,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn radar_scatter_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("A", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("B", vec![2.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::RadarScatter)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("A", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("B", vec![2.0, 1.0], ColumnRole::Y),
        );
        for graph_type in [
            GraphType::RadarLine,
            GraphType::RadarFilledScatter,
            GraphType::RadarFilledLine,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn raincloud_builds_from_y_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Raincloud)
            .from_table(table.clone())
            .try_into_plot();
        assert!(plot.is_ok());
        for graph_type in [
            GraphType::RaincloudMean,
            GraphType::RaincloudOutliers,
            GraphType::RaincloudMeanOutliers,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn grouped_raincloud_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::GroupedRaincloud)
            .from_table(table.clone())
            .try_into_plot();
        assert!(plot.is_ok());
        for graph_type in [
            GraphType::GroupedRaincloudMean,
            GraphType::GroupedRaincloudOutliers,
            GraphType::GroupedRaincloudMeanOutliers,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn grouped_violin_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        for graph_type in [GraphType::GroupedViolin, GraphType::GroupedViolinScatter] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn grouped_beeswarm_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedBeeswarm)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_density_dots_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedDensityDots)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_cdf_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedCdf)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_qq_plot_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedQQPlot)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_probability_plot_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedProbabilityPlot)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_symmetry_plot_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0, 3.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedSymmetryPlot)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_histogram_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedHistogram)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_pareto_builds_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![3.0, 2.0, 1.0], ColumnRole::Y)
                .add_f64("Y2", vec![1.0, 4.0, 2.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedPareto)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn stacked_bars3d_100_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::StackedBars3D100)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn stacked_area3d_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::StackedArea3D)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn stacked_area3d_100_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::StackedArea3D100)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn scatter3d_error_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Scatter3DErrorDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn line3d_error_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DError)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn line3d_error_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DErrorDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn line3d_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn line3d_symbol_error_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DSymbolError)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn line3d_symbol_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DSymbolDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn line3d_symbol_error_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DSymbolErrorDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn bars3d_drop_and_error_drop_build_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        assert!(
            DataPlot::new(GraphType::Bars3DDrop)
                .from_matrix(matrix.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::Bars3DErrorDrop)
                .from_matrix(matrix)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn column3d_drop_and_error_drop_build_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        assert!(
            DataPlot::new(GraphType::Column3DDrop)
                .from_matrix(matrix.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::Column3DErrorDrop)
                .from_matrix(matrix)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn gantt_progress_builds_from_start_end_progress_columns() {
        let table = Arc::new(
            DataTable::new("Tasks")
                .add_f64("Start", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("End", vec![4.0, 6.0], ColumnRole::Y)
                .add_f64("Progress", vec![0.5, 0.75], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::GanttProgress)
            .from_table(table)
            .lower("Start")
            .upper("Progress")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn floating_column_scatter_builds_from_bounds_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![3.0, 4.0], ColumnRole::Y)
                .add_f64("Lower", vec![1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::FloatingColumnScatter)
            .from_table(table)
            .lower("Lower")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn floating_column_line_builds_from_bounds_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![3.0, 4.0], ColumnRole::Y)
                .add_f64("Lower", vec![1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::FloatingColumnLine)
            .from_table(table)
            .lower("Lower")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn floating_column_scatter_line_builds_from_bounds_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![3.0, 4.0], ColumnRole::Y)
                .add_f64("Lower", vec![1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::FloatingColumnScatterLine)
            .from_table(table)
            .lower("Lower")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn floating_column_error_builds_from_error_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![3.0, 4.0], ColumnRole::Y)
                .add_f64("Lower", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("Error", vec![0.2, 0.3], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::FloatingColumnError)
            .from_table(table)
            .lower("Lower")
            .error_y("Error")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn floating_column_label_builds_from_label_column() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                .add_f64("Y", vec![3.0, 4.0], ColumnRole::Y)
                .add_f64("Lower", vec![1.0, 2.0], ColumnRole::Y)
                .add_text(
                    "Label",
                    vec!["a".to_owned(), "b".to_owned()],
                    ColumnRole::Label,
                ),
        );
        let plot = DataPlot::new(GraphType::FloatingColumnLabel)
            .from_table(table)
            .lower("Lower")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn grouped_box_scatter_variants_build_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        for graph_type in [
            GraphType::GroupedBoxScatter,
            GraphType::GroupedBoxMeanScatter,
            GraphType::GroupedBoxOutliersScatter,
            GraphType::GroupedBoxMeanOutliersScatter,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn box_violin_scatter_variants_build() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::BoxViolinScatter)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::GroupedBoxViolinScatter)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::BoxMeanViolin)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::BoxMeanViolinScatter)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedBoxMeanViolin)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::GroupedBoxMeanViolinScatter)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        for graph_type in [
            GraphType::GroupedBoxOutliersViolin,
            GraphType::GroupedBoxMeanOutliersViolin,
            GraphType::GroupedBoxOutliersViolinScatter,
            GraphType::GroupedBoxMeanOutliersViolinScatter,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn box_outliers_scatter_variants_build() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::BoxOutliersScatter)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::BoxMeanOutliersScatter)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        for graph_type in [
            GraphType::BoxOutliersViolin,
            GraphType::BoxMeanOutliersViolin,
            GraphType::BoxOutliersViolinScatter,
            GraphType::BoxMeanOutliersViolinScatter,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_table(table.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn grouped_bar_line_and_stacked_bar_line_build_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedBarLine)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::StackedBarLine)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn grouped_bar_scatter_and_stacked_bar_scatter_build_from_y_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 1.0, 1.0], ColumnRole::Y),
        );
        assert!(
            DataPlot::new(GraphType::GroupedBarScatter)
                .from_table(table.clone())
                .try_into_plot()
                .is_ok()
        );
        assert!(
            DataPlot::new(GraphType::StackedBarScatter)
                .from_table(table)
                .try_into_plot()
                .is_ok()
        );
    }

    #[test]
    fn bubble3d_variants_build_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        for graph_type in [
            GraphType::Bubble3DDrop,
            GraphType::Bubble3DError,
            GraphType::Bubble3DErrorDrop,
        ] {
            assert!(
                DataPlot::new(graph_type)
                    .from_matrix(matrix.clone())
                    .try_into_plot()
                    .is_ok()
            );
        }
    }

    #[test]
    fn network_builds_from_source_target() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Source", vec![0.0, 0.0, 1.0], ColumnRole::Y)
                .add_f64("Target", vec![1.0, 2.0, 2.0], ColumnRole::Y)
                .add_f64("Weight", vec![2.0, 1.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Network)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn chord_builds_from_three_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Source", vec![0.0, 0.0, 1.0], ColumnRole::Y)
                .add_f64("Target", vec![1.0, 2.0, 2.0], ColumnRole::Y)
                .add_f64("Value", vec![2.0, 1.0, 3.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Chord)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn stiff_builds_from_numeric_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("C1", vec![2.0, 1.0], ColumnRole::Y)
                .add_f64("C2", vec![1.0, 3.0], ColumnRole::Y)
                .add_f64("C3", vec![3.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Stiff)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn dendrogram_builds_from_three_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Left", vec![0.0, 2.0], ColumnRole::Y)
                .add_f64("Right", vec![1.0, 3.0], ColumnRole::Y)
                .add_f64("Height", vec![0.5, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Dendrogram)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn alluvial_builds_from_stage_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_text("A", vec!["x".to_owned(), "y".to_owned()], ColumnRole::Label)
                .add_text("B", vec!["p".to_owned(), "q".to_owned()], ColumnRole::Label)
                .add_f64("Value", vec![1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Alluvial)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn parallel_sets_builds_from_stage_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_text("A", vec!["x".to_owned(), "y".to_owned()], ColumnRole::Label)
                .add_text("B", vec!["p".to_owned(), "q".to_owned()], ColumnRole::Label)
                .add_f64("Value", vec![1.0, 2.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::ParallelSets)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn cluster_plot_builds_from_xy_group() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![0.0, 1.0, 2.0], ColumnRole::Y)
                .add_f64("Group", vec![0.0, 0.0, 1.0], ColumnRole::Group),
        );
        let plot = DataPlot::new(GraphType::ClusterPlot)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn piper_builds_from_six_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Ca", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("Mg", vec![2.0, 1.0], ColumnRole::Y)
                .add_f64("NaK", vec![3.0, 2.0], ColumnRole::Y)
                .add_f64("HCO3", vec![2.0, 3.0], ColumnRole::Y)
                .add_f64("SO4", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("Cl", vec![3.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Piper)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn smith_chart_builds_from_resistance_reactance() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("R", vec![1.0, 2.0], ColumnRole::X)
                .add_f64("X", vec![0.5, -0.5], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::SmithChart)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn durov_builds_from_six_columns() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("Ca", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("Mg", vec![2.0, 1.0], ColumnRole::Y)
                .add_f64("NaK", vec![3.0, 2.0], ColumnRole::Y)
                .add_f64("HCO3", vec![2.0, 3.0], ColumnRole::Y)
                .add_f64("SO4", vec![1.0, 2.0], ColumnRole::Y)
                .add_f64("Cl", vec![3.0, 1.0], ColumnRole::Y),
        );
        let plot = DataPlot::new(GraphType::Durov)
            .from_table(table)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    #[test]
    fn plot_image_builds_from_image_data() {
        let image = ImageData::new(1, 1, [Color32::from_rgb(255, 0, 0)]);
        let plot = DataPlot::new(GraphType::PlotImage)
            .from_image(image)
            .try_into_plot()
            .unwrap();
        let svg = plot.to_svg(320.0, 240.0);
        assert!(svg.contains("#ff0000"));
    }

    #[test]
    fn plot_image_builds_from_matrix() {
        let matrix = Matrix::new(vec![vec![0.0, 1.0], vec![2.0, 3.0]]);
        let plot = DataPlot::new(GraphType::PlotImage)
            .from_matrix(matrix)
            .try_into_plot()
            .unwrap();
        let svg = plot.to_svg(320.0, 240.0);
        assert!(svg.contains("#ffffff"));
    }

    #[test]
    fn all_graph_types_are_mapped_by_data_plot() {
        let table = Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
                .add_f64("Y2", vec![2.0, 3.0, 4.0, 5.0], ColumnRole::Y)
                .add_f64("Y3", vec![3.0, 4.0, 5.0, 6.0], ColumnRole::Y)
                .add_f64("Z", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Z)
                .add_f64("Error", vec![0.1, 0.1, 0.1, 0.1], ColumnRole::ErrorY)
                .add_f64("ErrorX", vec![0.05, 0.05, 0.05, 0.05], ColumnRole::ErrorX)
                .add_f64("Lower", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::Y)
                .add_f64("Upper", vec![2.0, 3.0, 4.0, 5.0], ColumnRole::Y)
                .add_f64("Open", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
                .add_f64("High", vec![2.0, 3.0, 4.0, 5.0], ColumnRole::Y)
                .add_f64("Low", vec![0.5, 1.5, 2.5, 3.5], ColumnRole::Y)
                .add_f64("Close", vec![1.5, 2.5, 3.5, 4.5], ColumnRole::Y)
                .add_f64("A", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
                .add_f64("B", vec![2.0, 3.0, 4.0, 5.0], ColumnRole::Y)
                .add_f64("C", vec![3.0, 4.0, 5.0, 6.0], ColumnRole::Y)
                .add_f64("Color", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Ignore)
                .add_f64("Size", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Ignore)
                .add_text(
                    "Group",
                    vec!["a".into(), "a".into(), "b".into(), "b".into()],
                    ColumnRole::Group,
                )
                .add_text(
                    "Label",
                    vec!["a".into(), "b".into(), "c".into(), "d".into()],
                    ColumnRole::Label,
                ),
        );
        let matrix = Arc::new(Matrix::new(vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
            vec![3.0, 4.0, 5.0],
        ]));
        let mut unsupported = Vec::new();
        let mut errors = Vec::new();
        for graph_type in GraphType::ALL {
            let result = DataPlot::new(graph_type)
                .from_table(table.clone())
                .from_matrix(matrix.clone())
                .x("X")
                .y("Y")
                .z("Z")
                .error_y("Error")
                .color("Color")
                .size("Size")
                .lower("Lower")
                .upper("Upper")
                .ohlc("Open", "High", "Low", "Close")
                .ternary("A", "B", "C")
                .try_into_plot();
            match result {
                Ok(plot) => {
                    let svg = plot.to_svg(320.0, 240.0);
                    assert!(
                        svg.starts_with("<svg") && svg.ends_with("</svg>"),
                        "{graph_type:?} produced invalid SVG"
                    );
                    let png = plot
                        .to_png(320.0, 240.0)
                        .unwrap_or_else(|error| panic!("{graph_type:?}: {error}"));
                    assert!(
                        png.starts_with(&[0x89, b'P', b'N', b'G']),
                        "{graph_type:?} produced invalid PNG"
                    );
                    let pdf = plot
                        .to_pdf(320.0, 240.0)
                        .unwrap_or_else(|error| panic!("{graph_type:?}: {error}"));
                    assert!(
                        pdf.starts_with(b"%PDF-1.4"),
                        "{graph_type:?} produced invalid PDF"
                    );
                }
                Err(error) => {
                    if error.contains("does not yet support") {
                        unsupported.push(format!("{graph_type:?}: {error}"));
                    } else {
                        errors.push(format!("{graph_type:?}: {error}"));
                    }
                }
            }
        }
        assert!(
            unsupported.is_empty(),
            "unmapped graph types: {unsupported:#?}"
        );
        assert!(errors.is_empty(), "data plot build errors: {errors:#?}");
    }
}
