//! 高层 DataPlot：从 DataTable + Mapping 生成 Plot。

use std::sync::Arc;

use ecolor::Color32;
use gpui_plot_core::{
    ColumnRef, ColumnRole, DataTable, GraphType, ImageData, Mapping, Matrix, PlotBounds, PlotError,
    PlotPoint, PlotPoints, TextAlign,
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

mod build_annotation;
mod build_bar_gantt;
mod build_cartesian_line;
mod build_cartesian_misc;
mod build_distribution;
mod build_matrix;
mod build_network;
mod build_polar_survival;
mod build_ternary_special;

/// 从表格构建数据图。
///
/// # 示例
///
/// ```
/// use std::sync::Arc;
/// use gpui_plot::{ColumnRole, DataPlot, DataTable, GraphType};
///
/// let table = Arc::new(
///     DataTable::new("Book1")
///         .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
///         .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
/// );
/// let plot = DataPlot::new(GraphType::Line)
///     .from_table(table)
///     .try_into_plot()
///     .unwrap();
/// ```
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
    /// 输入：`graph_type`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：`self`、`id`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`id` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `id` 的实现时请同步检查调用方与回归测试。
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// 设置数据表。
    /// 输入：`self`、`table`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`from_table` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `from_table` 的实现时请同步检查调用方与回归测试。
    pub fn from_table(mut self, table: impl Into<Arc<DataTable>>) -> Self {
        self.table = Some(table.into());
        self
    }

    /// 设置矩阵数据。
    /// 输入：`self`、`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`from_matrix` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `from_matrix` 的实现时请同步检查调用方与回归测试。
    pub fn from_matrix(mut self, matrix: impl Into<Arc<Matrix>>) -> Self {
        self.matrix = Some(matrix.into());
        self
    }

    /// 设置图像数据。
    /// 输入：`self`、`image`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`from_image` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `from_image` 的实现时请同步检查调用方与回归测试。
    pub fn from_image(mut self, image: impl Into<Arc<ImageData>>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// 设置字段映射。
    /// 输入：`self`、`mapping`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`mapping` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `mapping` 的实现时请同步检查调用方与回归测试。
    pub fn mapping(mut self, mapping: Mapping) -> Self {
        self.mapping = mapping;
        self
    }

    /// 设置 X 列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`x` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `x` 的实现时请同步检查调用方与回归测试。
    pub fn x(mut self, name: impl Into<String>) -> Self {
        self.mapping.x = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y 列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`y` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `y` 的实现时请同步检查调用方与回归测试。
    pub fn y(mut self, name: impl Into<String>) -> Self {
        self.mapping.y = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y 误差列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`error_y` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `error_y` 的实现时请同步检查调用方与回归测试。
    pub fn error_y(mut self, name: impl Into<String>) -> Self {
        self.mapping.error_y = Some(ColumnRef::new(name));
        self
    }

    /// 设置标签列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`label` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `label` 的实现时请同步检查调用方与回归测试。
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.mapping.label = Some(ColumnRef::new(name));
        self
    }

    /// 设置分组列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`group` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `group` 的实现时请同步检查调用方与回归测试。
    pub fn group(mut self, name: impl Into<String>) -> Self {
        self.mapping.group = Some(ColumnRef::new(name));
        self
    }

    /// 设置颜色映射列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`color` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `color` 的实现时请同步检查调用方与回归测试。
    pub fn color(mut self, name: impl Into<String>) -> Self {
        self.mapping.color = Some(ColumnRef::new(name));
        self
    }

    /// 设置尺寸映射列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`size` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `size` 的实现时请同步检查调用方与回归测试。
    pub fn size(mut self, name: impl Into<String>) -> Self {
        self.mapping.size = Some(ColumnRef::new(name));
        self
    }

    /// 设置填充区域的下边界列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`lower` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `lower` 的实现时请同步检查调用方与回归测试。
    pub fn lower(mut self, name: impl Into<String>) -> Self {
        self.lower = Some(ColumnRef::new(name));
        self
    }

    /// 设置区间上界列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`upper` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `upper` 的实现时请同步检查调用方与回归测试。
    pub fn upper(mut self, name: impl Into<String>) -> Self {
        self.upper = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Z 列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`z` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `z` 的实现时请同步检查调用方与回归测试。
    pub fn z(mut self, name: impl Into<String>) -> Self {
        self.mapping.z = Some(ColumnRef::new(name));
        self
    }

    /// 设置 OHLC 四列。
    /// 输入：`self`、`open`、`high`、`low`、`close`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ohlc` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ohlc` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：`self`、`a`、`b`、`c`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ternary` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ternary` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：`self`、`bounds`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bounds` 的实现时请同步检查调用方与回归测试。
    pub fn bounds(mut self, bounds: PlotBounds) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// 图型。
    /// 输入：`self`。
    /// 返回：返回 `GraphType`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`graph_type` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `graph_type` 的实现时请同步检查调用方与回归测试。
    pub fn graph_type(&self) -> GraphType {
        self.graph_type
    }

    /// 功能：Y列（`y_column`）。
    /// 输入：`self`、`table`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`y_column` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `y_column` 的实现时请同步检查调用方与回归测试。
    fn y_column<'a>(&self, table: &'a DataTable) -> Option<&'a [f64]> {
        if let Some(y) = &self.mapping.y {
            table.f64(&y.0)
        } else {
            table
                .column_by_role(ColumnRole::Y)
                .and_then(|column| column.values.as_f64())
        }
    }

    /// 功能：X列（`x_column`）。
    /// 输入：`self`、`table`、`len`。
    /// 返回：返回 `Vec<f64>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`x_column` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `x_column` 的实现时请同步检查调用方与回归测试。
    fn x_column(&self, table: &DataTable, len: usize) -> Vec<f64> {
        if let Some(x) = &self.mapping.x {
            if let Some(values) = table.f64(&x.0) {
                return values.to_vec();
            }
        }
        (0..len).map(|index| index as f64).collect()
    }

    /// 功能：分组错误列集合（`grouped_error_columns`）。
    /// 输入：`self`、`table`、`series_count`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`grouped_error_columns` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `grouped_error_columns` 的实现时请同步检查调用方与回归测试。
    fn grouped_error_columns(
        &self,
        table: &DataTable,
        series_count: usize,
    ) -> Result<Vec<Vec<f64>>, PlotError> {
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

    /// 功能：分组错误X列集合（`grouped_error_x_columns`）。
    /// 输入：`self`、`table`、`series_count`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`grouped_error_x_columns` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `grouped_error_x_columns` 的实现时请同步检查调用方与回归测试。
    fn grouped_error_x_columns(
        &self,
        table: &DataTable,
        series_count: usize,
    ) -> Result<Vec<Vec<f64>>, PlotError> {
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

    /// 功能：点集合（`points`）。
    /// 输入：`self`、`table`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`points` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `points` 的实现时请同步检查调用方与回归测试。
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

    /// 功能：颜色集合（`colors`）。
    /// 输入：`self`、`table`、`len`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`colors` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `colors` 的实现时请同步检查调用方与回归测试。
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

    /// 功能：处理 sizes 相关逻辑（`sizes`）。
    /// 输入：`self`、`table`、`len`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`sizes` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `sizes` 的实现时请同步检查调用方与回归测试。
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

    /// 功能：标签集合（`labels`）。
    /// 输入：`self`、`table`、`len`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`labels` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `labels` 的实现时请同步检查调用方与回归测试。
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

    /// 功能：构建图元集合（`build_items`）。
    /// 输入：`self`、`table`、`matrix`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_items` 的实现时请同步检查调用方与回归测试。
    fn build_items(
        &self,
        table: Option<&DataTable>,
        matrix: Option<&Matrix>,
        plot: &mut PlotUi,
    ) -> Result<(), PlotError> {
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
        if self.build_cartesian_line_items(table, plot)? {
            return Ok(());
        }
        if self.build_cartesian_misc_items(table, plot)? {
            return Ok(());
        }
        if self.build_bar_and_gantt_items(table, plot)? {
            return Ok(());
        }
        if self.build_ternary_and_special_items(table, plot)? {
            return Ok(());
        }
        if self.build_network_items(table, plot)? {
            return Ok(());
        }
        if self.build_polar_and_survival_items(table, plot)? {
            return Ok(());
        }
        if self.build_matrix_items(table, plot)? {
            return Ok(());
        }
        if self.build_distribution_items(table, plot)? {
            return Ok(());
        }
        if self.build_annotation_items(table, plot)? {
            return Ok(());
        }
        Err(PlotError::unsupported(format!(
            "DataPlot does not yet support graph type {}",
            self.graph_type.name()
        )))
    }

    /// 尝试转换成 Plot。
    /// 输入：`self`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    /// 相关：`try_into_plot` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `try_into_plot` 的实现时请同步检查调用方与回归测试。
    pub fn try_into_plot(self) -> Result<Plot, PlotError> {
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
        if matches!(graph_type, GraphType::Pie3D | GraphType::Donut3D) {
            plot = plot.axes(false);
        }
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
            None => Ok(plot),
        }
    }

    /// 转换成 Plot；无效数据时返回空 Plot。
    ///
    /// 需要错误信息时请优先使用 [`try_into_plot`](Self::try_into_plot)。
    /// 返回：返回 `Plot`。
    /// 行为：将当前值转换为目标类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`into_plot` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `into_plot` 的实现时请同步检查调用方与回归测试。
    pub fn into_plot(self) -> Plot {
        self.try_into_plot()
            .unwrap_or_else(|_| Plot::new("invalid-data-plot"))
    }
}

impl gpui::IntoElement for DataPlot {
    type Element = PlotElement;

    /// 功能：转换为元素（`into_element`）。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：将当前值转换为目标类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`into_element` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `into_element` 的实现时请同步检查调用方与回归测试。
    fn into_element(self) -> Self::Element {
        self.into_plot().into_element()
    }
}

/// 功能：分位数（`quantile`）。
/// 输入：`sorted`、`q`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`quantile` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `quantile` 的实现时请同步检查调用方与回归测试。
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

/// 功能：插值颜色（`lerp_color`）。
/// 输入：`a`、`b`、`t`。
/// 返回：返回 `Color32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`lerp_color` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `lerp_color` 的实现时请同步检查调用方与回归测试。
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

/// 功能：归一化系列（`normalize_series`）。
/// 输入：`series`。
/// 返回：返回 `Vec<Vec<f64>>`。
/// 行为：将输入归一化到标准范围。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`normalize_series` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `normalize_series` 的实现时请同步检查调用方与回归测试。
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

/// 功能：极坐标矩阵点集合（`polar_matrix_points`）。
/// 输入：`matrix`。
/// 返回：返回 `Vec<PlotPoint>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`polar_matrix_points` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `polar_matrix_points` 的实现时请同步检查调用方与回归测试。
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

    /// 功能：表格（`table`）。
    /// 输入：无。
    /// 返回：返回 `Arc<DataTable>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`table` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `table` 的实现时请同步检查调用方与回归测试。
    fn table() -> Arc<DataTable> {
        Arc::new(
            DataTable::new("Book1")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 3.0, 2.0], ColumnRole::Y),
        )
    }

    /// 功能：验证 `default_id_uses_public_element_id` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `default_id_uses_public_element_id` 对应的行为路径。
    /// 备注：调整 `default_id_uses_public_element_id` 的断言时请保持测试意图一致。
    #[test]
    fn default_id_uses_public_element_id() {
        let plot = DataPlot::new(GraphType::Line);
        assert_eq!(plot.id, "data-gpui-plot-line");
    }

    /// 功能：验证 `builds_line_plot_from_table` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `builds_line_plot_from_table` 对应的行为路径。
    /// 备注：调整 `builds_line_plot_from_table` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `builds_pie_plot_from_table` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `builds_pie_plot_from_table` 对应的行为路径。
    /// 备注：调整 `builds_pie_plot_from_table` 的断言时请保持测试意图一致。
    #[test]
    fn builds_pie_plot_from_table() {
        let plot = DataPlot::new(GraphType::Pie)
            .id("pie-from-data")
            .from_table(table())
            .y("Y")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `missing_column_is_reported` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `missing_column_is_reported` 对应的行为路径。
    /// 备注：调整 `missing_column_is_reported` 的断言时请保持测试意图一致。
    #[test]
    fn missing_column_is_reported() {
        let result = DataPlot::new(GraphType::Line)
            .from_table(table())
            .y("Missing")
            .try_into_plot();
        assert!(result.is_err());
    }

    /// 功能：验证 `builds_contour_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `builds_contour_from_matrix` 对应的行为路径。
    /// 备注：调整 `builds_contour_from_matrix` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `builds_new_statistical_and_2d_types` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `builds_new_statistical_and_2d_types` 对应的行为路径。
    /// 备注：调整 `builds_new_statistical_and_2d_types` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `builds_ohlc_and_ternary_from_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `builds_ohlc_and_ternary_from_columns` 对应的行为路径。
    /// 备注：调整 `builds_ohlc_and_ternary_from_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `surface_xyz_builds_from_xy_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `surface_xyz_builds_from_xy_z_columns` 对应的行为路径。
    /// 备注：调整 `surface_xyz_builds_from_xy_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `contour_xyz_builds_from_xy_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `contour_xyz_builds_from_xy_z_columns` 对应的行为路径。
    /// 备注：调整 `contour_xyz_builds_from_xy_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `heatmap_xyz_builds_from_xy_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `heatmap_xyz_builds_from_xy_z_columns` 对应的行为路径。
    /// 备注：调整 `heatmap_xyz_builds_from_xy_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `bubble_matrix_xyz_builds_from_xy_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `bubble_matrix_xyz_builds_from_xy_z_columns` 对应的行为路径。
    /// 备注：调整 `bubble_matrix_xyz_builds_from_xy_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `polar_heatmap_xyz_builds_from_xy_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `polar_heatmap_xyz_builds_from_xy_z_columns` 对应的行为路径。
    /// 备注：调整 `polar_heatmap_xyz_builds_from_xy_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `windrose_xyz_builds_from_xy_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `windrose_xyz_builds_from_xy_z_columns` 对应的行为路径。
    /// 备注：调整 `windrose_xyz_builds_from_xy_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `ternary_3d_surface_builds_from_four_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `ternary_3d_surface_builds_from_four_columns` 对应的行为路径。
    /// 备注：调整 `ternary_3d_surface_builds_from_four_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `stacked_heatmap_3d_builds_from_multiple_z_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stacked_heatmap_3d_builds_from_multiple_z_columns` 对应的行为路径。
    /// 备注：调整 `stacked_heatmap_3d_builds_from_multiple_z_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `vector_builds_from_four_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `vector_builds_from_four_columns` 对应的行为路径。
    /// 备注：调整 `vector_builds_from_four_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `polar_quiver_builds_from_four_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `polar_quiver_builds_from_four_columns` 对应的行为路径。
    /// 备注：调整 `polar_quiver_builds_from_four_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `vector3d_builds_from_six_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `vector3d_builds_from_six_columns` 对应的行为路径。
    /// 备注：调整 `vector3d_builds_from_six_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `binned_scatter_builds_from_xy` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `binned_scatter_builds_from_xy` 对应的行为路径。
    /// 备注：调整 `binned_scatter_builds_from_xy` 的断言时请保持测试意图一致。
    #[test]
    fn binned_scatter_builds_from_xy() {
        let plot = DataPlot::new(GraphType::BinnedScatter)
            .from_table(table())
            .x("X")
            .y("Y")
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `sankey_builds_from_three_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `sankey_builds_from_three_columns` 对应的行为路径。
    /// 备注：调整 `sankey_builds_from_three_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `double_y_builds_from_two_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `double_y_builds_from_two_y_columns` 对应的行为路径。
    /// 备注：调整 `double_y_builds_from_two_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `stacked_column_line_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stacked_column_line_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `stacked_column_line_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_column_line_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_column_line_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_column_line_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `interval_builds_from_lower_upper_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `interval_builds_from_lower_upper_columns` 对应的行为路径。
    /// 备注：调整 `interval_builds_from_lower_upper_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_column_scatter_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_column_scatter_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_column_scatter_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `stacked_column_scatter_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stacked_column_scatter_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `stacked_column_scatter_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `column_scatter_builds_from_y_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `column_scatter_builds_from_y_column` 对应的行为路径。
    /// 备注：调整 `column_scatter_builds_from_y_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `bar_scatter_builds_from_y_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `bar_scatter_builds_from_y_column` 对应的行为路径。
    /// 备注：调整 `bar_scatter_builds_from_y_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `column_error_builds_from_error_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `column_error_builds_from_error_column` 对应的行为路径。
    /// 备注：调整 `column_error_builds_from_error_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `bar_label_builds_from_label_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `bar_label_builds_from_label_column` 对应的行为路径。
    /// 备注：调整 `bar_label_builds_from_label_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `polar_bubble_builds_from_three_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `polar_bubble_builds_from_three_columns` 对应的行为路径。
    /// 备注：调整 `polar_bubble_builds_from_three_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `polar_symbol_and_area_symbol_build` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `polar_symbol_and_area_symbol_build` 对应的行为路径。
    /// 备注：调整 `polar_symbol_and_area_symbol_build` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `polar_bar_overlay_variants_build` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `polar_bar_overlay_variants_build` 对应的行为路径。
    /// 备注：调整 `polar_bar_overlay_variants_build` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `polar_heatmap_contour_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `polar_heatmap_contour_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `polar_heatmap_contour_builds_from_matrix` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `histogram_box_variants_build` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `histogram_box_variants_build` 对应的行为路径。
    /// 备注：调整 `histogram_box_variants_build` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `radar_scatter_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `radar_scatter_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `radar_scatter_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `raincloud_builds_from_y_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `raincloud_builds_from_y_column` 对应的行为路径。
    /// 备注：调整 `raincloud_builds_from_y_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_raincloud_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_raincloud_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_raincloud_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_violin_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_violin_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_violin_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_beeswarm_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_beeswarm_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_beeswarm_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_density_dots_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_density_dots_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_density_dots_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_cdf_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_cdf_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_cdf_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_qq_plot_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_qq_plot_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_qq_plot_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_probability_plot_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_probability_plot_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_probability_plot_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_symmetry_plot_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_symmetry_plot_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_symmetry_plot_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_histogram_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_histogram_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_histogram_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_pareto_builds_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_pareto_builds_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_pareto_builds_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `stacked_bars3d_100_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stacked_bars3d_100_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `stacked_bars3d_100_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn stacked_bars3d_100_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::StackedBars3D100)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `stacked_area3d_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stacked_area3d_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `stacked_area3d_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn stacked_area3d_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::StackedArea3D)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `stacked_area3d_100_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stacked_area3d_100_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `stacked_area3d_100_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn stacked_area3d_100_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::StackedArea3D100)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `scatter3d_error_drop_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `scatter3d_error_drop_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `scatter3d_error_drop_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn scatter3d_error_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Scatter3DErrorDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `line3d_error_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `line3d_error_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `line3d_error_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn line3d_error_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DError)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `line3d_error_drop_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `line3d_error_drop_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `line3d_error_drop_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn line3d_error_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DErrorDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `line3d_drop_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `line3d_drop_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `line3d_drop_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn line3d_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `line3d_symbol_error_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `line3d_symbol_error_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `line3d_symbol_error_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn line3d_symbol_error_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DSymbolError)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `line3d_symbol_drop_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `line3d_symbol_drop_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `line3d_symbol_drop_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn line3d_symbol_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DSymbolDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `line3d_symbol_error_drop_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `line3d_symbol_error_drop_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `line3d_symbol_error_drop_builds_from_matrix` 的断言时请保持测试意图一致。
    #[test]
    fn line3d_symbol_error_drop_builds_from_matrix() {
        let matrix = Arc::new(Matrix::new(vec![vec![1.0, 2.0, 3.0], vec![2.0, 1.0, 1.0]]));
        let plot = DataPlot::new(GraphType::Line3DSymbolErrorDrop)
            .from_matrix(matrix)
            .try_into_plot();
        assert!(plot.is_ok());
    }

    /// 功能：验证 `bars3d_drop_and_error_drop_build_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `bars3d_drop_and_error_drop_build_from_matrix` 对应的行为路径。
    /// 备注：调整 `bars3d_drop_and_error_drop_build_from_matrix` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `column3d_drop_and_error_drop_build_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `column3d_drop_and_error_drop_build_from_matrix` 对应的行为路径。
    /// 备注：调整 `column3d_drop_and_error_drop_build_from_matrix` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `gantt_progress_builds_from_start_end_progress_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `gantt_progress_builds_from_start_end_progress_columns` 对应的行为路径。
    /// 备注：调整 `gantt_progress_builds_from_start_end_progress_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `floating_column_scatter_builds_from_bounds_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `floating_column_scatter_builds_from_bounds_columns` 对应的行为路径。
    /// 备注：调整 `floating_column_scatter_builds_from_bounds_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `floating_column_line_builds_from_bounds_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `floating_column_line_builds_from_bounds_columns` 对应的行为路径。
    /// 备注：调整 `floating_column_line_builds_from_bounds_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `floating_column_scatter_line_builds_from_bounds_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `floating_column_scatter_line_builds_from_bounds_columns` 对应的行为路径。
    /// 备注：调整 `floating_column_scatter_line_builds_from_bounds_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `floating_column_error_builds_from_error_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `floating_column_error_builds_from_error_column` 对应的行为路径。
    /// 备注：调整 `floating_column_error_builds_from_error_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `floating_column_label_builds_from_label_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `floating_column_label_builds_from_label_column` 对应的行为路径。
    /// 备注：调整 `floating_column_label_builds_from_label_column` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_box_scatter_variants_build_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_box_scatter_variants_build_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_box_scatter_variants_build_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `box_violin_scatter_variants_build` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `box_violin_scatter_variants_build` 对应的行为路径。
    /// 备注：调整 `box_violin_scatter_variants_build` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `box_outliers_scatter_variants_build` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `box_outliers_scatter_variants_build` 对应的行为路径。
    /// 备注：调整 `box_outliers_scatter_variants_build` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_bar_line_and_stacked_bar_line_build_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_bar_line_and_stacked_bar_line_build_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_bar_line_and_stacked_bar_line_build_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `grouped_bar_scatter_and_stacked_bar_scatter_build_from_y_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `grouped_bar_scatter_and_stacked_bar_scatter_build_from_y_columns` 对应的行为路径。
    /// 备注：调整 `grouped_bar_scatter_and_stacked_bar_scatter_build_from_y_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `bubble3d_variants_build_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `bubble3d_variants_build_from_matrix` 对应的行为路径。
    /// 备注：调整 `bubble3d_variants_build_from_matrix` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `network_builds_from_source_target` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `network_builds_from_source_target` 对应的行为路径。
    /// 备注：调整 `network_builds_from_source_target` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `chord_builds_from_three_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `chord_builds_from_three_columns` 对应的行为路径。
    /// 备注：调整 `chord_builds_from_three_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `stiff_builds_from_numeric_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `stiff_builds_from_numeric_columns` 对应的行为路径。
    /// 备注：调整 `stiff_builds_from_numeric_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `dendrogram_builds_from_three_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `dendrogram_builds_from_three_columns` 对应的行为路径。
    /// 备注：调整 `dendrogram_builds_from_three_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `alluvial_builds_from_stage_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `alluvial_builds_from_stage_columns` 对应的行为路径。
    /// 备注：调整 `alluvial_builds_from_stage_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `parallel_sets_builds_from_stage_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `parallel_sets_builds_from_stage_columns` 对应的行为路径。
    /// 备注：调整 `parallel_sets_builds_from_stage_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `cluster_plot_builds_from_xy_group` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `cluster_plot_builds_from_xy_group` 对应的行为路径。
    /// 备注：调整 `cluster_plot_builds_from_xy_group` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `piper_builds_from_six_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `piper_builds_from_six_columns` 对应的行为路径。
    /// 备注：调整 `piper_builds_from_six_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `smith_chart_builds_from_resistance_reactance` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `smith_chart_builds_from_resistance_reactance` 对应的行为路径。
    /// 备注：调整 `smith_chart_builds_from_resistance_reactance` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `durov_builds_from_six_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `durov_builds_from_six_columns` 对应的行为路径。
    /// 备注：调整 `durov_builds_from_six_columns` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `plot_image_builds_from_image_data` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plot_image_builds_from_image_data` 对应的行为路径。
    /// 备注：调整 `plot_image_builds_from_image_data` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `plot_image_builds_from_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plot_image_builds_from_matrix` 对应的行为路径。
    /// 备注：调整 `plot_image_builds_from_matrix` 的断言时请保持测试意图一致。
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
    fn pure_3d_plot_exports_xyz_axes_and_respects_axes_toggle() {
        let matrix = Matrix::new(vec![vec![0.0, 1.0], vec![1.0, 2.0]]);
        let plot = Plot::new("3d-axes-export").build(|ui| {
            ui.surface3d(Surface3D::new(matrix));
        });
        assert!(plot.is_pure_3d());

        let svg = plot.to_svg(400.0, 300.0);
        assert!(svg.contains(">X</text>"));
        assert!(svg.contains(">Y</text>"));
        assert!(svg.contains(">Z</text>"));

        let svg = plot.axes(false).to_svg(400.0, 300.0);
        assert!(!svg.contains(">X</text>"));
        assert!(!svg.contains(">Y</text>"));
        assert!(!svg.contains(">Z</text>"));
    }

    #[test]
    fn pseudo_3d_pie_charts_disable_axes() {
        for graph_type in [GraphType::Pie3D, GraphType::Donut3D] {
            let plot = DataPlot::new(graph_type)
                .from_table(table())
                .y("Y")
                .try_into_plot()
                .unwrap();
            assert!(!plot.axes_visible(), "{graph_type:?} should not show axes");
        }
    }

    /// 功能：验证 `all_graph_types_are_mapped_by_data_plot` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `all_graph_types_are_mapped_by_data_plot` 对应的行为路径。
    /// 备注：调整 `all_graph_types_are_mapped_by_data_plot` 的断言时请保持测试意图一致。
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
                Err(PlotError::Unsupported(message)) => {
                    unsupported.push(format!("{graph_type:?}: {message}"));
                }
                Err(error) => {
                    errors.push(format!("{graph_type:?}: {error}"));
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
