//! Plot 容器、构建上下文和运行时状态。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use emath::{Pos2, Rect};
use gpui::{Pixels, Size};
use gpui_plot_core::{
    Axes3DStyle, AxisSide, PlotBounds, PlotError, PlotHit, PlotItem, PlotTransform,
    items::{
        alluvial::Alluvial,
        andrews::Andrews,
        area::Area,
        arrows::Arrows,
        bar_chart::BarChart,
        bars3d::Bars3D,
        box_plot::BoxPlot,
        bubble_matrix::BubbleMatrix,
        bullet::Bullet,
        candlestick::Candlestick,
        chord::Chord,
        cluster::ClusterPlot,
        contour::Contour,
        dendrogram::Dendrogram,
        density_dots::DensityDots,
        durov::Durov,
        filled_area::FilledArea,
        floating_bars3d::FloatingBars3D,
        floating_column::FloatingColumn,
        function3d::Function3D,
        gantt::Gantt,
        grouped_bar::GroupedBarChart,
        heatmap::Heatmap,
        histogram::Histogram,
        histogram_distribution::HistogramDistribution,
        kite::KiteDiagram,
        line::Line,
        line3d::Line3D,
        lollipop::Lollipop,
        network::Network,
        parallel::Parallel,
        parametric3d::Parametric3D,
        pie::Pie,
        pie3d::Pie3D,
        piper::Piper,
        plot_image::PlotImage,
        points::Points,
        polar::PolarLine,
        polar_bar::PolarBar,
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
        rug::Rug,
        sankey::Sankey,
        scatter3d::Scatter3D,
        selection_highlight::SelectionHighlight,
        smith::SmithChart,
        stacked_area::StackedArea,
        stacked_bar::StackedBarChart,
        stacked_bars3d::StackedBars3D,
        stacked_bridge::StackedBridge,
        stacked_heatmap3d::StackedHeatmap3D,
        stacked_histogram::StackedHistogram,
        stiff::Stiff,
        sunburst::Sunburst,
        surface3d::Surface3D,
        ternary::Ternary,
        ternary3d::Ternary3D,
        text::Text,
        top_axis::TopAxis,
        treemap::Treemap,
        vector3d::Vector3D,
        violin::Violin,
        waterfall::Waterfall,
        waterfall3d::Waterfall3D,
        windrose::Windrose,
    },
};

use crate::{axis::Axis, legend::Legend, theme::PlotTheme};

/// 图表交互配置。
#[derive(Clone, Copy, Debug)]
pub struct PlotInteractions {
    /// 左键拖动平移。
    pub pan: bool,
    /// 滚轮缩放。
    pub scroll_zoom: bool,
    /// 右键框选缩放。
    pub box_zoom: bool,
    /// 双击重置。
    pub reset: bool,
    /// 3D 左键拖动旋转。
    pub rotate_3d: bool,
    /// Shift + 左键拖动选择数据区域。
    pub selection: bool,
}

/// 多个 Plot 共享的图显区域水平对齐状态。
#[derive(Clone, Debug)]
pub struct PlotAreaAlignment {
    state: Arc<Mutex<PlotAreaAlignmentState>>,
}

#[derive(Clone, Debug, Default)]
struct PlotAreaAlignmentState {
    entries: HashMap<String, (f32, f32)>,
    left: f32,
    right: f32,
}

impl PlotAreaAlignment {
    /// 创建对齐状态。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(PlotAreaAlignmentState::default())),
        }
    }

    /// 创建可由多个 Plot 共享的对齐状态。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`shared` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `shared` 的实现时请同步检查调用方与回归测试。
    pub fn shared() -> Self {
        Self::new()
    }

    /// 当前共享的左侧内边距。
    /// 输入：`self`。
    /// 返回：返回 `f32`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`left` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `left` 的实现时请同步检查调用方与回归测试。
    pub fn left(&self) -> f32 {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .left
    }

    /// 当前共享的右侧内边距。
    /// 输入：`self`。
    /// 返回：返回 `f32`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `right` 的实现时请同步检查调用方与回归测试。
    pub fn right(&self) -> f32 {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .right
    }

    /// 清空对齐组中记录的所有 Plot。
    /// 输入：`self`。
    /// 返回：无返回值。
    /// 行为：清空对应状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`clear` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `clear` 的实现时请同步检查调用方与回归测试。
    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.entries.clear();
        state.left = 0.0;
        state.right = 0.0;
    }

    /// 功能：更新（`update`）。
    /// 输入：`self`、`id`、`left`、`right`。
    /// 返回：返回 `(f32, f32, bool)`。
    /// 行为：更新当前状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`update` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `update` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn update(&self, id: &str, left: f32, right: f32) -> (f32, f32, bool) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.entries.insert(id.to_owned(), (left, right));
        let mut max_left = 0.0_f32;
        let mut max_right = 0.0_f32;
        for &(entry_left, entry_right) in state.entries.values() {
            max_left = max_left.max(entry_left);
            max_right = max_right.max(entry_right);
        }
        let changed = max_left != state.left || max_right != state.right;
        state.left = max_left;
        state.right = max_right;
        (max_left, max_right, changed)
    }

    /// 判断两个对齐状态是否来自同一个共享组。
    /// 输入：`self`、`self`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`same` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `same` 的实现时请同步检查调用方与回归测试。
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }
}

impl Default for PlotAreaAlignment {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`default` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `default` 的实现时请同步检查调用方与回归测试。
    fn default() -> Self {
        Self::new()
    }
}

/// 多个 Plot 共享的 X 轴范围句柄。
#[derive(Clone, Debug)]
pub struct SharedXAxis(Arc<Mutex<PlotBounds>>);

impl SharedXAxis {
    /// 创建共享 X 轴范围。
    /// 输入：`initial`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
    pub fn new(initial: PlotBounds) -> Self {
        Self(Arc::new(Mutex::new(initial)))
    }

    /// 当前共享范围。
    /// 输入：`self`。
    /// 返回：返回 `PlotBounds`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bounds` 的实现时请同步检查调用方与回归测试。
    pub fn bounds(&self) -> PlotBounds {
        *self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// 功能：处理（`handle`）。
    /// 输入：`self`。
    /// 返回：返回 `&Arc<Mutex<PlotBounds>>`。
    /// 行为：处理对应事件或输入。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`handle` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `handle` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn handle(&self) -> &Arc<Mutex<PlotBounds>> {
        &self.0
    }
}

/// 多个 Plot 共享的 Y 轴范围句柄。
#[derive(Clone, Debug)]
pub struct SharedYAxis(Arc<Mutex<PlotBounds>>);

impl SharedYAxis {
    /// 创建共享 Y 轴范围。
    /// 输入：`initial`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
    pub fn new(initial: PlotBounds) -> Self {
        Self(Arc::new(Mutex::new(initial)))
    }

    /// 当前共享范围。
    /// 输入：`self`。
    /// 返回：返回 `PlotBounds`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bounds` 的实现时请同步检查调用方与回归测试。
    pub fn bounds(&self) -> PlotBounds {
        *self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// 功能：处理（`handle`）。
    /// 输入：`self`。
    /// 返回：返回 `&Arc<Mutex<PlotBounds>>`。
    /// 行为：处理对应事件或输入。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`handle` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `handle` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn handle(&self) -> &Arc<Mutex<PlotBounds>> {
        &self.0
    }
}

impl Default for PlotInteractions {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`default` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `default` 的实现时请同步检查调用方与回归测试。
    fn default() -> Self {
        Self {
            pan: true,
            scroll_zoom: true,
            box_zoom: true,
            reset: true,
            rotate_3d: true,
            selection: true,
        }
    }
}

/// 图表构建上下文。
#[derive(Default)]
pub struct PlotUi {
    items: Vec<Box<dyn PlotItem>>,
    right_items: Vec<Box<dyn PlotItem>>,
    top_items: Vec<Box<dyn PlotItem>>,
    bounds: Option<PlotBounds>,
    overlays: Vec<Plot>,
}

impl PlotUi {
    /// 添加任意图元。
    /// 输入：`self`、`item`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`item` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `item` 的实现时请同步检查调用方与回归测试。
    pub fn item(&mut self, item: impl PlotItem) {
        let item: Box<dyn PlotItem> = Box::new(item);
        match item.axis_side() {
            AxisSide::Right => self.right_items.push(item),
            AxisSide::Top => self.top_items.push(item),
            AxisSide::Left => self.items.push(item),
        }
    }

    /// 将图元添加到右侧独立 Y 轴。
    /// 输入：`self`、`item`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`item_on_right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `item_on_right` 的实现时请同步检查调用方与回归测试。
    pub fn item_on_right(&mut self, item: impl PlotItem) {
        self.right_items.push(Box::new(item));
    }

    /// 将图元添加到顶部独立 X 轴。
    /// 输入：`self`、`item`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`item_on_top` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `item_on_top` 的实现时请同步检查调用方与回归测试。
    pub fn item_on_top(&mut self, item: impl PlotItem) {
        self.top_items.push(Box::new(item));
    }

    /// 添加独立坐标范围的叠加图层。
    /// 输入：`self`、`plot`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`overlay` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `overlay` 的实现时请同步检查调用方与回归测试。
    pub fn overlay(&mut self, plot: Plot) {
        self.overlays.push(plot);
    }

    /// 添加折线。
    /// 输入：`self`、`line`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`line` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `line` 的实现时请同步检查调用方与回归测试。
    pub fn line(&mut self, line: Line) {
        self.item(line);
    }

    /// 添加散点。
    /// 输入：`self`、`points`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`points` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `points` 的实现时请同步检查调用方与回归测试。
    pub fn points(&mut self, points: Points) {
        self.item(points);
    }

    /// 添加选择高亮图层。
    /// 输入：`self`、`highlight`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`selection_highlight` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `selection_highlight` 的实现时请同步检查调用方与回归测试。
    pub fn selection_highlight(&mut self, highlight: SelectionHighlight) {
        self.item(highlight);
    }

    /// 添加面积图。
    /// 输入：`self`、`area`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`area` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `area` 的实现时请同步检查调用方与回归测试。
    pub fn area(&mut self, area: Area) {
        self.item(area);
    }

    /// 添加直方图。
    /// 输入：`self`、`histogram`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`histogram` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `histogram` 的实现时请同步检查调用方与回归测试。
    pub fn histogram(&mut self, histogram: Histogram) {
        self.item(histogram);
    }

    /// 添加直方图 + 正态分布。
    /// 输入：`self`、`histogram`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`histogram_distribution` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `histogram_distribution` 的实现时请同步检查调用方与回归测试。
    pub fn histogram_distribution(&mut self, histogram: HistogramDistribution) {
        self.item(histogram);
    }

    /// 添加饼图。
    /// 输入：`self`、`pie`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`pie` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `pie` 的实现时请同步检查调用方与回归测试。
    pub fn pie(&mut self, pie: Pie) {
        self.item(pie);
    }

    /// 添加 3D 饼图。
    /// 输入：`self`、`pie`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`pie3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `pie3d` 的实现时请同步检查调用方与回归测试。
    pub fn pie3d(&mut self, pie: Pie3D) {
        self.item(pie);
    }

    /// 添加平行坐标图。
    /// 输入：`self`、`parallel`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`parallel` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `parallel` 的实现时请同步检查调用方与回归测试。
    pub fn parallel(&mut self, parallel: Parallel) {
        self.item(parallel);
    }

    /// 添加 Andrews 曲线。
    /// 输入：`self`、`andrews`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`andrews` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `andrews` 的实现时请同步检查调用方与回归测试。
    pub fn andrews(&mut self, andrews: Andrews) {
        self.item(andrews);
    }

    /// 添加气泡矩阵。
    /// 输入：`self`、`matrix`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bubble_matrix` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bubble_matrix` 的实现时请同步检查调用方与回归测试。
    pub fn bubble_matrix(&mut self, matrix: BubbleMatrix) {
        self.item(matrix);
    }

    /// 添加堆叠直方图。
    /// 输入：`self`、`histogram`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stacked_histogram` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stacked_histogram` 的实现时请同步检查调用方与回归测试。
    pub fn stacked_histogram(&mut self, histogram: StackedHistogram) {
        self.item(histogram);
    }

    /// 添加 3D 堆叠热图。
    /// 输入：`self`、`heatmap`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stacked_heatmap3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stacked_heatmap3d` 的实现时请同步检查调用方与回归测试。
    pub fn stacked_heatmap3d(&mut self, heatmap: StackedHeatmap3D) {
        self.item(heatmap);
    }

    /// 添加堆叠桥形图。
    /// 输入：`self`、`bridge`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stacked_bridge` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stacked_bridge` 的实现时请同步检查调用方与回归测试。
    pub fn stacked_bridge(&mut self, bridge: StackedBridge) {
        self.item(bridge);
    }

    /// 添加 3D 堆叠柱形图。
    /// 输入：`self`、`bars`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stacked_bars3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stacked_bars3d` 的实现时请同步检查调用方与回归测试。
    pub fn stacked_bars3d(&mut self, bars: StackedBars3D) {
        self.item(bars);
    }

    /// 添加 3D 三元散点。
    /// 输入：`self`、`ternary`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ternary3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ternary3d` 的实现时请同步检查调用方与回归测试。
    pub fn ternary3d(&mut self, ternary: Ternary3D) {
        self.item(ternary);
    }

    /// 添加极坐标热图。
    /// 输入：`self`、`heatmap`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`polar_heatmap` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `polar_heatmap` 的实现时请同步检查调用方与回归测试。
    pub fn polar_heatmap(&mut self, heatmap: PolarHeatmap) {
        self.item(heatmap);
    }

    /// 添加极坐标等高线。
    /// 输入：`self`、`contour`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`polar_contour` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `polar_contour` 的实现时请同步检查调用方与回归测试。
    pub fn polar_contour(&mut self, contour: PolarContour) {
        self.item(contour);
    }

    /// 添加风向玫瑰图。
    /// 输入：`self`、`windrose`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`windrose` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `windrose` 的实现时请同步检查调用方与回归测试。
    pub fn windrose(&mut self, windrose: Windrose) {
        self.item(windrose);
    }

    /// 添加行式折线图。
    /// 输入：`self`、`row_line`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`row_line` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `row_line` 的实现时请同步检查调用方与回归测试。
    pub fn row_line(&mut self, row_line: RowLine) {
        self.item(row_line);
    }

    /// 添加 3D 浮动柱。
    /// 输入：`self`、`bars`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`floating_bars3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `floating_bars3d` 的实现时请同步检查调用方与回归测试。
    pub fn floating_bars3d(&mut self, bars: FloatingBars3D) {
        self.item(bars);
    }

    /// 添加 3D 函数曲面。
    /// 输入：`self`、`function`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`function3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `function3d` 的实现时请同步检查调用方与回归测试。
    pub fn function3d(&mut self, function: Function3D) {
        self.item(function);
    }

    /// 添加 3D 参数曲面。
    /// 输入：`self`、`function`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`parametric3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `parametric3d` 的实现时请同步检查调用方与回归测试。
    pub fn parametric3d(&mut self, function: Parametric3D) {
        self.item(function);
    }

    /// 添加堆叠柱状图。
    /// 输入：`self`、`chart`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stacked_bar_chart` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stacked_bar_chart` 的实现时请同步检查调用方与回归测试。
    pub fn stacked_bar_chart(&mut self, chart: StackedBarChart) {
        self.item(chart);
    }

    /// 添加小提琴图。
    /// 输入：`self`、`violin`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`violin` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `violin` 的实现时请同步检查调用方与回归测试。
    pub fn violin(&mut self, violin: Violin) {
        self.item(violin);
    }

    /// 添加等高线。
    /// 输入：`self`、`contour`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`contour` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `contour` 的实现时请同步检查调用方与回归测试。
    pub fn contour(&mut self, contour: Contour) {
        self.item(contour);
    }

    /// 添加雷达图。
    /// 输入：`self`、`radar`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`radar` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `radar` 的实现时请同步检查调用方与回归测试。
    pub fn radar(&mut self, radar: Radar) {
        self.item(radar);
    }

    /// 添加 3D 曲面。
    /// 输入：`self`、`surface`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`surface3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `surface3d` 的实现时请同步检查调用方与回归测试。
    pub fn surface3d(&mut self, surface: Surface3D) {
        self.item(surface);
    }

    /// 添加极坐标折线。
    /// 输入：`self`、`line`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`polar_line` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `polar_line` 的实现时请同步检查调用方与回归测试。
    pub fn polar_line(&mut self, line: PolarLine) {
        self.item(line);
    }

    /// 添加极坐标柱状图。
    /// 输入：`self`、`bar`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`polar_bar` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `polar_bar` 的实现时请同步检查调用方与回归测试。
    pub fn polar_bar(&mut self, bar: PolarBar) {
        self.item(bar);
    }

    /// 添加三元图。
    /// 输入：`self`、`ternary`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ternary` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ternary` 的实现时请同步检查调用方与回归测试。
    pub fn ternary(&mut self, ternary: Ternary) {
        self.item(ternary);
    }

    /// 添加堆叠面积图。
    /// 输入：`self`、`area`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stacked_area` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stacked_area` 的实现时请同步检查调用方与回归测试。
    pub fn stacked_area(&mut self, area: StackedArea) {
        self.item(area);
    }

    /// 添加 K 线图。
    /// 输入：`self`、`chart`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`candlestick` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `candlestick` 的实现时请同步检查调用方与回归测试。
    pub fn candlestick(&mut self, chart: Candlestick) {
        self.item(chart);
    }

    /// 添加 Bullet 图。
    /// 输入：`self`、`bullet`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bullet` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bullet` 的实现时请同步检查调用方与回归测试。
    pub fn bullet(&mut self, bullet: Bullet) {
        self.item(bullet);
    }

    /// 添加 Lollipop / DropLine。
    /// 输入：`self`、`lollipop`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`lollipop` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `lollipop` 的实现时请同步检查调用方与回归测试。
    pub fn lollipop(&mut self, lollipop: Lollipop) {
        self.item(lollipop);
    }

    /// 添加 3D 散点。
    /// 输入：`self`、`scatter`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`scatter3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `scatter3d` 的实现时请同步检查调用方与回归测试。
    pub fn scatter3d(&mut self, scatter: Scatter3D) {
        self.item(scatter);
    }

    /// 添加 3D 折线。
    /// 输入：`self`、`line`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`line3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `line3d` 的实现时请同步检查调用方与回归测试。
    pub fn line3d(&mut self, line: Line3D) {
        self.item(line);
    }

    /// 添加 3D 柱状图。
    /// 输入：`self`、`bars`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bars3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bars3d` 的实现时请同步检查调用方与回归测试。
    pub fn bars3d(&mut self, bars: Bars3D) {
        self.item(bars);
    }

    /// 添加瀑布图。
    /// 输入：`self`、`waterfall`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`waterfall` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `waterfall` 的实现时请同步检查调用方与回归测试。
    pub fn waterfall(&mut self, waterfall: Waterfall) {
        self.item(waterfall);
    }

    /// 添加甘特图。
    /// 输入：`self`、`gantt`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`gantt` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `gantt` 的实现时请同步检查调用方与回归测试。
    pub fn gantt(&mut self, gantt: Gantt) {
        self.item(gantt);
    }

    /// 添加分组柱状图。
    /// 输入：`self`、`chart`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`grouped_bar_chart` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `grouped_bar_chart` 的实现时请同步检查调用方与回归测试。
    pub fn grouped_bar_chart(&mut self, chart: GroupedBarChart) {
        self.item(chart);
    }

    /// 添加 3D 瀑布图。
    /// 输入：`self`、`waterfall`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`waterfall3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `waterfall3d` 的实现时请同步检查调用方与回归测试。
    pub fn waterfall3d(&mut self, waterfall: Waterfall3D) {
        self.item(waterfall);
    }

    /// 添加浮动柱 / 区间条。
    /// 输入：`self`、`column`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`floating_column` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `floating_column` 的实现时请同步检查调用方与回归测试。
    pub fn floating_column(&mut self, column: FloatingColumn) {
        self.item(column);
    }

    /// 添加正态 Q-Q 图。
    /// 输入：`self`、`plot`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`qq_plot` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `qq_plot` 的实现时请同步检查调用方与回归测试。
    pub fn qq_plot(&mut self, plot: QQPlot) {
        self.item(plot);
    }

    /// 添加山脊图。
    /// 输入：`self`、`ridgeline`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ridgeline` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ridgeline` 的实现时请同步检查调用方与回归测试。
    pub fn ridgeline(&mut self, ridgeline: Ridgeline) {
        self.item(ridgeline);
    }

    /// 添加 3D 向量图。
    /// 输入：`self`、`vectors`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`vector3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `vector3d` 的实现时请同步检查调用方与回归测试。
    pub fn vector3d(&mut self, vectors: Vector3D) {
        self.item(vectors);
    }

    /// 添加 3D 缎带图。
    /// 输入：`self`、`ribbon`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ribbon3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ribbon3d` 的实现时请同步检查调用方与回归测试。
    pub fn ribbon3d(&mut self, ribbon: Ribbon3D) {
        self.item(ribbon);
    }

    /// 添加密度点图。
    /// 输入：`self`、`dots`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`density_dots` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `density_dots` 的实现时请同步检查调用方与回归测试。
    pub fn density_dots(&mut self, dots: DensityDots) {
        self.item(dots);
    }

    /// 添加边缘刻度图。
    /// 输入：`self`、`rug`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`rug` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `rug` 的实现时请同步检查调用方与回归测试。
    pub fn rug(&mut self, rug: Rug) {
        self.item(rug);
    }

    /// 添加右侧 Y 轴。
    /// 输入：`self`、`axis`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`right_axis` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `right_axis` 的实现时请同步检查调用方与回归测试。
    pub fn right_axis(&mut self, axis: RightAxis) {
        self.item(axis);
    }

    /// 添加顶部 X 轴。
    /// 输入：`self`、`axis`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`top_axis` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `top_axis` 的实现时请同步检查调用方与回归测试。
    pub fn top_axis(&mut self, axis: TopAxis) {
        self.item(axis);
    }

    /// 添加箭头。
    /// 输入：`self`、`arrows`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`arrows` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `arrows` 的实现时请同步检查调用方与回归测试。
    pub fn arrows(&mut self, arrows: Arrows) {
        self.item(arrows);
    }

    /// 添加柱状图。
    /// 输入：`self`、`chart`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bar_chart` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bar_chart` 的实现时请同步检查调用方与回归测试。
    pub fn bar_chart(&mut self, chart: BarChart) {
        self.item(chart);
    }

    /// 添加箱线图。
    /// 输入：`self`、`plot`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`box_plot` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `box_plot` 的实现时请同步检查调用方与回归测试。
    pub fn box_plot(&mut self, plot: BoxPlot) {
        self.item(plot);
    }

    /// 添加热力图。
    /// 输入：`self`、`heatmap`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`heatmap` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `heatmap` 的实现时请同步检查调用方与回归测试。
    pub fn heatmap(&mut self, heatmap: Heatmap) {
        self.item(heatmap);
    }

    /// 添加图像占位图元。
    /// 输入：`self`、`image`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`image` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `image` 的实现时请同步检查调用方与回归测试。
    pub fn image(&mut self, image: PlotImage) {
        self.item(image);
    }

    /// 添加多边形。
    /// 输入：`self`、`polygon`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`polygon` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `polygon` 的实现时请同步检查调用方与回归测试。
    pub fn polygon(&mut self, polygon: Polygon) {
        self.item(polygon);
    }

    /// 添加文本。
    /// 输入：`self`、`text`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`text` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `text` 的实现时请同步检查调用方与回归测试。
    pub fn text(&mut self, text: Text) {
        self.item(text);
    }

    /// 添加矩形树图。
    /// 输入：`self`、`treemap`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`treemap` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `treemap` 的实现时请同步检查调用方与回归测试。
    pub fn treemap(&mut self, treemap: Treemap) {
        self.item(treemap);
    }

    /// 添加旭日图。
    /// 输入：`self`、`sunburst`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`sunburst` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `sunburst` 的实现时请同步检查调用方与回归测试。
    pub fn sunburst(&mut self, sunburst: Sunburst) {
        self.item(sunburst);
    }

    /// 添加桑基图。
    /// 输入：`self`、`sankey`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`sankey` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `sankey` 的实现时请同步检查调用方与回归测试。
    pub fn sankey(&mut self, sankey: Sankey) {
        self.item(sankey);
    }

    /// 添加风筝图。
    /// 输入：`self`、`kite`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`kite_diagram` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `kite_diagram` 的实现时请同步检查调用方与回归测试。
    pub fn kite_diagram(&mut self, kite: KiteDiagram) {
        self.item(kite);
    }

    /// 添加网络图。
    /// 输入：`self`、`network`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`network` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `network` 的实现时请同步检查调用方与回归测试。
    pub fn network(&mut self, network: Network) {
        self.item(network);
    }

    /// 添加弦图。
    /// 输入：`self`、`chord`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`chord` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `chord` 的实现时请同步检查调用方与回归测试。
    pub fn chord(&mut self, chord: Chord) {
        self.item(chord);
    }

    /// 添加 Stiff 图。
    /// 输入：`self`、`stiff`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`stiff` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `stiff` 的实现时请同步检查调用方与回归测试。
    pub fn stiff(&mut self, stiff: Stiff) {
        self.item(stiff);
    }

    /// 添加聚类图。
    /// 输入：`self`、`cluster`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`cluster_plot` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `cluster_plot` 的实现时请同步检查调用方与回归测试。
    pub fn cluster_plot(&mut self, cluster: ClusterPlot) {
        self.item(cluster);
    }

    /// 添加树状图。
    /// 输入：`self`、`dendrogram`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`dendrogram` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `dendrogram` 的实现时请同步检查调用方与回归测试。
    pub fn dendrogram(&mut self, dendrogram: Dendrogram) {
        self.item(dendrogram);
    }

    /// 添加冲积图。
    /// 输入：`self`、`alluvial`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`alluvial` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `alluvial` 的实现时请同步检查调用方与回归测试。
    pub fn alluvial(&mut self, alluvial: Alluvial) {
        self.item(alluvial);
    }

    /// 添加 Piper 图。
    /// 输入：`self`、`piper`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`piper` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `piper` 的实现时请同步检查调用方与回归测试。
    pub fn piper(&mut self, piper: Piper) {
        self.item(piper);
    }

    /// 添加 Smith 圆图。
    /// 输入：`self`、`chart`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`smith_chart` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `smith_chart` 的实现时请同步检查调用方与回归测试。
    pub fn smith_chart(&mut self, chart: SmithChart) {
        self.item(chart);
    }

    /// 添加 Durov 图。
    /// 输入：`self`、`durov`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`durov` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `durov` 的实现时请同步检查调用方与回归测试。
    pub fn durov(&mut self, durov: Durov) {
        self.item(durov);
    }

    /// 添加两条曲线之间的填充。
    /// 输入：`self`、`area`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`filled_area` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `filled_area` 的实现时请同步检查调用方与回归测试。
    pub fn filled_area(&mut self, area: FilledArea) {
        self.item(area);
    }

    /// 添加水平参考线。
    /// 输入：`self`、`line`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`hline` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `hline` 的实现时请同步检查调用方与回归测试。
    pub fn hline(&mut self, line: HLine) {
        self.item(line);
    }

    /// 添加垂直参考线。
    /// 输入：`self`、`line`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`vline` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `vline` 的实现时请同步检查调用方与回归测试。
    pub fn vline(&mut self, line: VLine) {
        self.item(line);
    }

    /// 添加区间高亮。
    /// 输入：`self`、`span`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`span` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `span` 的实现时请同步检查调用方与回归测试。
    pub fn span(&mut self, span: Span) {
        self.item(span);
    }

    /// 设置初始数据范围。
    /// 输入：`self`、`bounds`。
    /// 返回：无返回值。
    /// 行为：更新对应字段或状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`set_bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `set_bounds` 的实现时请同步检查调用方与回归测试。
    pub fn set_bounds(&mut self, bounds: PlotBounds) {
        self.bounds = Some(bounds);
    }
}

/// 运行时拖拽状态。
#[derive(Clone, Copy, Debug)]
pub(crate) enum DragState {
    Pan {
        start_screen: Pos2,
        start_bounds: PlotBounds,
        start_view: Option<Rect>,
    },
    BoxZoom {
        start: Pos2,
        current: Pos2,
    },
    Rotate {
        start_screen: Pos2,
        start_camera: (f32, f32),
    },
    Select {
        start: Pos2,
        current: Pos2,
    },
    LegendScroll {
        start_y: f32,
        start_scroll: f32,
        track_height: f32,
        thumb_height: f32,
        max_scroll: f32,
    },
}

/// 按 ElementId 持久化的图表运行时状态。
pub struct PlotMemory {
    /// 当前数据范围。
    pub(crate) bounds: PlotBounds,
    /// 重置时恢复的初始范围。
    pub(crate) initial_bounds: PlotBounds,
    /// 当前拖拽。
    pub(crate) drag: Option<DragState>,
    /// 隐藏系列索引。
    pub(crate) hidden: Vec<bool>,
    /// 图例条目命中区域：(屏幕矩形, 系列索引)。
    pub(crate) legend_hits: Vec<(Rect, usize)>,
    /// “全部显示”按钮命中区域。
    pub(crate) legend_show_all_hit: Option<Rect>,
    /// “全部显示”按钮是否悬停。
    pub(crate) legend_show_all_hovered: bool,
    /// “全部隐藏”按钮命中区域。
    pub(crate) legend_hide_all_hit: Option<Rect>,
    /// “全部隐藏”按钮是否悬停。
    pub(crate) legend_hide_all_hovered: bool,
    /// 图例滚动位置。
    pub(crate) legend_scroll: f32,
    /// 整个图例面板区域。
    pub(crate) legend_area: Option<Rect>,
    /// 图例可滚动条目区域。
    pub(crate) legend_scroll_area: Option<Rect>,
    /// 图例滚动条轨道。
    pub(crate) legend_scrollbar_track: Option<Rect>,
    /// 图例滚动条滑块。
    pub(crate) legend_scrollbar_thumb: Option<Rect>,
    /// 图例最大滚动距离。
    pub(crate) legend_scroll_max: f32,
    pub(crate) last_legend_toggle: Option<(Pos2, std::time::Instant)>,
    /// 3D 相机附加旋转。
    pub(crate) camera_yaw: f32,
    pub(crate) camera_pitch: f32,
    /// 3D 相机缩放。
    pub(crate) camera_zoom: f32,
    /// 非笛卡尔图表的视口矩形（缩放/平移）。
    pub(crate) view_rect: Option<Rect>,
    /// 当前绘图区矩形，供交互命中使用。
    pub(crate) plot_area: Option<Rect>,
    pub(crate) selection: Option<PlotBounds>,
    pub(crate) cursor: Option<Pos2>,
    pub(crate) last_shared_x: Option<(f64, f64)>,
    pub(crate) last_shared_y: Option<(f64, f64)>,
}

impl PlotMemory {
    /// 功能：创建新实例（`new`）。
    /// 输入：`initial_bounds`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn new(initial_bounds: PlotBounds) -> Self {
        Self {
            bounds: initial_bounds,
            initial_bounds,
            drag: None,
            hidden: Vec::new(),
            legend_hits: Vec::new(),
            legend_show_all_hit: None,
            legend_show_all_hovered: false,
            legend_hide_all_hit: None,
            legend_hide_all_hovered: false,
            legend_scroll: 0.0,
            legend_area: None,
            legend_scroll_area: None,
            legend_scrollbar_track: None,
            legend_scrollbar_thumb: None,
            legend_scroll_max: 0.0,
            last_legend_toggle: None,
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            camera_zoom: 1.0,
            view_rect: None,
            plot_area: None,
            selection: None,
            cursor: None,
            last_shared_x: None,
            last_shared_y: None,
        }
    }
}

impl PlotMemory {
    /// 系列是否隐藏。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`is_hidden` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `is_hidden` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn is_hidden(&self, index: usize) -> bool {
        self.hidden.get(index).copied().unwrap_or(false)
    }

    /// 切换系列隐藏状态。
    /// 输入：`self`、`index`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`toggle_hidden` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `toggle_hidden` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn toggle_hidden(&mut self, index: usize) {
        if self.hidden.len() <= index {
            self.hidden.resize(index + 1, false);
        }
        self.hidden[index] = !self.hidden[index];
    }

    /// 设置某个系列是否隐藏。
    /// 输入：`self`、`index`、`hidden`。
    /// 返回：无返回值。
    /// 行为：更新对应字段或状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`set_hidden` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `set_hidden` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn set_hidden(&mut self, index: usize, hidden: bool) {
        if self.hidden.len() <= index {
            self.hidden.resize(index + 1, false);
        }
        self.hidden[index] = hidden;
    }

    /// 批量设置图例条目可见性，返回实际发生变化的条目。
    /// 输入：`self`、`indices`、`hidden`。
    /// 返回：返回 `Vec<(usize, bool)>`。
    /// 行为：更新对应字段或状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`set_legend_visibility` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `set_legend_visibility` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn set_legend_visibility(
        &mut self,
        indices: &[usize],
        hidden: bool,
    ) -> Vec<(usize, bool)> {
        let mut changed = Vec::new();
        for &index in indices {
            if self.is_hidden(index) != hidden {
                self.set_hidden(index, hidden);
                changed.push((index, hidden));
            }
        }
        changed
    }

    /// 判断一次图例点击是否应被处理；短时间内的重复分发会被忽略。
    /// 输入：`self`、`screen`。
    /// 返回：返回 `bool`。
    /// 行为：判断是否应当执行对应操作。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`should_toggle_legend` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `should_toggle_legend` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn should_toggle_legend(&mut self, screen: Pos2) -> bool {
        let now = std::time::Instant::now();
        if let Some((last_screen, last_time)) = self.last_legend_toggle {
            if last_screen.distance(screen) < 0.5
                && now.duration_since(last_time) < std::time::Duration::from_millis(400)
            {
                return false;
            }
        }
        self.last_legend_toggle = Some((screen, now));
        true
    }
}

/// 可在 GPUI 中显示的 Plot。
///
/// # 示例
///
/// ```
/// use gpui_plot::{Line, Plot, PlotBounds, PlotPoint, PlotPoints};
///
/// let plot = Plot::new("example").build(|ui| {
///     ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
///     ui.line(Line::new(PlotPoints::from(vec![
///         PlotPoint::new(0.0, 0.0),
///         PlotPoint::new(10.0, 1.0),
///     ])));
/// });
/// ```
pub struct Plot {
    pub(crate) id: gpui::SharedString,
    pub(crate) items: Vec<Box<dyn PlotItem>>,
    pub(crate) initial_bounds: Option<PlotBounds>,
    pub(crate) x_axis: Axis,
    pub(crate) y_axis: Axis,
    pub(crate) theme: PlotTheme,
    pub(crate) legend: Legend,
    pub(crate) interactions: PlotInteractions,
    pub(crate) size: Option<Size<Pixels>>,
    pub(crate) show_axes: bool,
    pub(crate) show_background: bool,
    pub(crate) show_tooltips: bool,
    pub(crate) title: Option<String>,
    pub(crate) subtitle: Option<String>,
    pub(crate) on_selection: Option<Arc<dyn Fn(PlotBounds)>>,
    pub(crate) on_legend_toggle: Option<Arc<dyn Fn(usize, bool)>>,
    pub(crate) on_bounds_change: Option<Arc<dyn Fn(PlotBounds)>>,
    pub(crate) overlays: Vec<Plot>,
    pub(crate) shared_x: Option<SharedXAxis>,
    pub(crate) shared_y: Option<SharedYAxis>,
    pub(crate) area_alignment: Option<PlotAreaAlignment>,
}

impl Plot {
    /// 创建 Plot；`id` 用于在 GPUI 中持久化交互状态。
    /// 输入：`id`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
    pub fn new(id: impl Into<gpui::SharedString>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            initial_bounds: None,
            x_axis: Axis::default(),
            y_axis: Axis::default(),
            theme: PlotTheme::default(),
            legend: Legend::hidden(),
            interactions: PlotInteractions::default(),
            size: None,
            show_axes: true,
            show_background: true,
            show_tooltips: true,
            title: None,
            subtitle: None,
            on_selection: None,
            on_legend_toggle: None,
            on_bounds_change: None,
            overlays: Vec::new(),
            shared_x: None,
            shared_y: None,
            area_alignment: None,
        }
    }

    /// 图表 id。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`id` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `id` 的实现时请同步检查调用方与回归测试。
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 图表标题。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`title_text` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `title_text` 的实现时请同步检查调用方与回归测试。
    pub fn title_text(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// 图表副标题。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`subtitle_text` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `subtitle_text` 的实现时请同步检查调用方与回归测试。
    pub fn subtitle_text(&self) -> Option<&str> {
        self.subtitle.as_deref()
    }

    /// 图例配置。
    /// 输入：`self`。
    /// 返回：返回 `&Legend`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`legend_config` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `legend_config` 的实现时请同步检查调用方与回归测试。
    pub fn legend_config(&self) -> &Legend {
        &self.legend
    }

    /// 是否显示 tooltip。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`tooltips_enabled` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `tooltips_enabled` 的实现时请同步检查调用方与回归测试。
    pub fn tooltips_enabled(&self) -> bool {
        self.show_tooltips
    }

    /// 是否显示坐标轴。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`axes_visible` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `axes_visible` 的实现时请同步检查调用方与回归测试。
    pub fn axes_visible(&self) -> bool {
        self.show_axes
    }

    /// 是否显示背景。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`background_visible` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `background_visible` 的实现时请同步检查调用方与回归测试。
    pub fn background_visible(&self) -> bool {
        self.show_background
    }

    /// 显式尺寸。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`size_px` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `size_px` 的实现时请同步检查调用方与回归测试。
    pub fn size_px(&self) -> Option<Size<Pixels>> {
        self.size
    }

    /// 配色配置。
    /// 输入：`self`。
    /// 返回：返回 `PlotTheme`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`theme_config` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `theme_config` 的实现时请同步检查调用方与回归测试。
    pub fn theme_config(&self) -> PlotTheme {
        self.theme
    }

    /// 交互配置。
    /// 输入：`self`。
    /// 返回：返回 `PlotInteractions`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`interactions_config` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `interactions_config` 的实现时请同步检查调用方与回归测试。
    pub fn interactions_config(&self) -> PlotInteractions {
        self.interactions
    }

    /// 是否包含 3D 图元。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断是否存在对应内容。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`has_3d` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `has_3d` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn has_3d(&self) -> bool {
        self.items.iter().any(|item| item.is_3d())
            || self
                .overlays
                .iter()
                .any(|overlay| overlay.items.iter().any(|item| item.is_3d()))
    }

    /// 是否使用数据范围进行缩放/平移。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`uses_data_bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `uses_data_bounds` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn uses_data_bounds(&self) -> bool {
        self.items.iter().any(|item| item.bounds().is_some())
            || self
                .overlays
                .iter()
                .any(|overlay| overlay.items.iter().any(|item| item.bounds().is_some()))
    }

    /// 是否所有主图元都是 3D 图元。
    pub(crate) fn is_pure_3d(&self) -> bool {
        !self.items.is_empty() && self.items.iter().all(|item| item.is_3d())
    }

    /// 当前主题下的 3D 坐标轴样式。
    pub(crate) fn axes_3d_style(&self) -> Axes3DStyle {
        Axes3DStyle {
            axis_color: self.theme.axis,
            label_color: self.theme.foreground,
            tick_count: self.x_axis.tick_count(),
        }
    }

    /// 具有图例条目的系列索引。
    /// 输入：`self`。
    /// 返回：返回 `Vec<usize>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`legend_entry_indices` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `legend_entry_indices` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn legend_entry_indices(&self) -> Vec<usize> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                (item.name().is_some() && item.color().is_some()).then_some(index)
            })
            .collect()
    }

    /// 添加图元。
    /// 输入：`self`、`item`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`item` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `item` 的实现时请同步检查调用方与回归测试。
    pub fn item(mut self, item: impl PlotItem) -> Self {
        let item: Box<dyn PlotItem> = Box::new(item);
        if item.axis_side() == AxisSide::Right {
            let right_id = format!("{}::right", self.id);
            let handle = self
                .shared_x
                .clone()
                .unwrap_or_else(|| Plot::shared_x_handle(self.initial_bounds()));
            self.shared_x = Some(handle.clone());
            if let Some(overlay) = self
                .overlays
                .iter_mut()
                .find(|overlay| overlay.id.as_ref() == right_id)
            {
                overlay.shared_x = Some(handle);
                let index = overlay.items.len().saturating_sub(1);
                overlay.items.insert(index, item);
            } else {
                let mut overlay = Plot::new(right_id);
                overlay.items.push(item);
                overlay.items.push(Box::new(RightAxis::new()));
                overlay.legend = Legend::inside_top_right();
                overlay.shared_x = Some(handle);
                self.overlays.push(overlay);
            }
            return self;
        }
        if item.axis_side() == AxisSide::Top {
            let top_id = format!("{}::top", self.id);
            let handle = self
                .shared_y
                .clone()
                .unwrap_or_else(|| Plot::shared_y_handle(self.initial_bounds()));
            self.shared_y = Some(handle.clone());
            if let Some(overlay) = self
                .overlays
                .iter_mut()
                .find(|overlay| overlay.id.as_ref() == top_id)
            {
                overlay.shared_y = Some(handle);
                let index = overlay.items.len().saturating_sub(1);
                overlay.items.insert(index, item);
            } else {
                let mut overlay = Plot::new(top_id);
                overlay.items.push(item);
                overlay.items.push(Box::new(TopAxis::new()));
                overlay.legend = Legend::inside_top_right();
                overlay.shared_y = Some(handle);
                self.overlays.push(overlay);
            }
            return self;
        }
        self.items.push(item);
        self
    }

    /// 将图元添加到右侧独立 Y 轴。
    /// 输入：`self`、`item`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`item_on_right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `item_on_right` 的实现时请同步检查调用方与回归测试。
    pub fn item_on_right(mut self, item: impl PlotItem) -> Self {
        let mut overlay = Plot::new(format!("{}::right", self.id));
        overlay.items.push(Box::new(item));
        overlay.items.push(Box::new(RightAxis::new()));
        overlay.legend = Legend::inside_top_right();
        let handle = self
            .shared_x
            .clone()
            .unwrap_or_else(|| Plot::shared_x_handle(self.initial_bounds()));
        self.shared_x = Some(handle.clone());
        overlay.shared_x = Some(handle);
        self.overlays.push(overlay);
        self
    }

    /// 将图元添加到顶部独立 X 轴。
    /// 输入：`self`、`item`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`item_on_top` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `item_on_top` 的实现时请同步检查调用方与回归测试。
    pub fn item_on_top(mut self, item: impl PlotItem) -> Self {
        let mut overlay = Plot::new(format!("{}::top", self.id));
        overlay.items.push(Box::new(item));
        overlay.items.push(Box::new(TopAxis::new()));
        overlay.legend = Legend::inside_top_right();
        let handle = self
            .shared_y
            .clone()
            .unwrap_or_else(|| Plot::shared_y_handle(self.initial_bounds()));
        self.shared_y = Some(handle.clone());
        overlay.shared_y = Some(handle);
        self.overlays.push(overlay);
        self
    }

    /// 对给定屏幕区域和数据范围执行图元命中测试。
    /// 输入：`self`、`cursor`、`bounds`、`area`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`hit_test` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `hit_test` 的实现时请同步检查调用方与回归测试。
    pub fn hit_test(&self, cursor: Pos2, bounds: PlotBounds, area: Rect) -> Option<PlotHit> {
        let transform = PlotTransform::new(bounds, area);
        let mut closest: Option<(f32, PlotHit)> = None;
        for item in &self.items {
            if let Some(hit) = item.find_closest(cursor, &transform, 14.0) {
                let distance = (hit.screen.x - cursor.x).hypot(hit.screen.y - cursor.y);
                if closest
                    .as_ref()
                    .is_none_or(|(best_distance, _)| distance < *best_distance)
                {
                    closest = Some((distance, hit));
                }
            }
        }
        for overlay in &self.overlays {
            let overlay_transform = PlotTransform::new(overlay.resolved_bounds(), area);
            for item in &overlay.items {
                if let Some(hit) = item.find_closest(cursor, &overlay_transform, 14.0) {
                    let distance = (hit.screen.x - cursor.x).hypot(hit.screen.y - cursor.y);
                    if closest
                        .as_ref()
                        .is_none_or(|(best_distance, _)| distance < *best_distance)
                    {
                        closest = Some((distance, hit));
                    }
                }
            }
        }
        closest.map(|(_, hit)| hit)
    }

    /// 添加顶部 X 轴。
    /// 输入：`self`、`axis`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`top_axis` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `top_axis` 的实现时请同步检查调用方与回归测试。
    pub fn top_axis(mut self, axis: TopAxis) -> Self {
        self.items.push(Box::new(axis));
        self
    }

    /// 添加折线。
    /// 输入：`self`、`line`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`line` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `line` 的实现时请同步检查调用方与回归测试。
    pub fn line(self, line: Line) -> Self {
        self.item(line)
    }

    /// 添加散点。
    /// 输入：`self`、`points`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`points` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `points` 的实现时请同步检查调用方与回归测试。
    pub fn points(self, points: Points) -> Self {
        self.item(points)
    }

    /// 使用构建上下文添加图元和初始范围。
    /// 输入：`self`、`build`。
    /// 返回：返回当前类型实例。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`build` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build` 的实现时请同步检查调用方与回归测试。
    pub fn build(mut self, build: impl FnOnce(&mut PlotUi)) -> Self {
        let mut ui = PlotUi::default();
        build(&mut ui);
        if let Some(bounds) = ui.bounds {
            self.initial_bounds = Some(bounds);
        }
        self.items.extend(ui.items);
        self.overlays.extend(ui.overlays);
        if !ui.right_items.is_empty() {
            let mut overlay = Plot::new(format!("{}::right", self.id));
            overlay.items = ui.right_items;
            overlay.items.push(Box::new(RightAxis::new()));
            overlay.legend = Legend::inside_top_right();
            let handle = self
                .shared_x
                .clone()
                .unwrap_or_else(|| Plot::shared_x_handle(self.initial_bounds()));
            self.shared_x = Some(handle.clone());
            overlay.shared_x = Some(handle);
            self.overlays.push(overlay);
        }
        if !ui.top_items.is_empty() {
            let mut overlay = Plot::new(format!("{}::top", self.id));
            overlay.items = ui.top_items;
            overlay.items.push(Box::new(TopAxis::new()));
            let handle = self
                .shared_y
                .clone()
                .unwrap_or_else(|| Plot::shared_y_handle(self.initial_bounds()));
            self.shared_y = Some(handle.clone());
            overlay.shared_y = Some(handle);
            self.overlays.push(overlay);
        }
        self
    }

    /// 设置 X 轴。
    /// 输入：`self`、`axis`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`x_axis` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `x_axis` 的实现时请同步检查调用方与回归测试。
    pub fn x_axis(mut self, axis: Axis) -> Self {
        self.x_axis = axis;
        self
    }

    /// 设置 Y 轴。
    /// 输入：`self`、`axis`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`y_axis` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `y_axis` 的实现时请同步检查调用方与回归测试。
    pub fn y_axis(mut self, axis: Axis) -> Self {
        self.y_axis = axis;
        self
    }

    /// 创建共享 X 轴状态。
    /// 输入：`initial`。
    /// 返回：返回 `SharedXAxis`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`shared_x_handle` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `shared_x_handle` 的实现时请同步检查调用方与回归测试。
    pub fn shared_x_handle(initial: PlotBounds) -> SharedXAxis {
        SharedXAxis::new(initial)
    }

    /// 与其它 Plot 共享 X 轴范围。
    /// 输入：`self`、`handle`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`share_x` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `share_x` 的实现时请同步检查调用方与回归测试。
    pub fn share_x(mut self, handle: SharedXAxis) -> Self {
        self.shared_x = Some(handle);
        self
    }

    /// 与其它 Plot 对齐图显区域（左/右留白取组内最大值）。
    ///
    /// 同一对齐组中的 Plot 应使用唯一 id；动态移除图层时可调用
    /// [`PlotAreaAlignment::clear`] 清理记录。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`align_plot_area` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `align_plot_area` 的实现时请同步检查调用方与回归测试。
    pub fn align_plot_area(mut self, handle: PlotAreaAlignment) -> Self {
        self.area_alignment = Some(handle);
        self
    }

    /// 创建共享 Y 轴状态。
    /// 输入：`initial`。
    /// 返回：返回 `SharedYAxis`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`shared_y_handle` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `shared_y_handle` 的实现时请同步检查调用方与回归测试。
    pub fn shared_y_handle(initial: PlotBounds) -> SharedYAxis {
        SharedYAxis::new(initial)
    }

    /// 与其它 Plot 共享 Y 轴范围。
    /// 输入：`self`、`handle`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`share_y` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `share_y` 的实现时请同步检查调用方与回归测试。
    pub fn share_y(mut self, handle: SharedYAxis) -> Self {
        self.shared_y = Some(handle);
        self
    }

    /// 设置主题。
    /// 输入：`self`、`theme`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`theme` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `theme` 的实现时请同步检查调用方与回归测试。
    pub fn theme(mut self, theme: PlotTheme) -> Self {
        self.theme = theme;
        self
    }

    /// 设置图例。
    /// 输入：`self`、`legend`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`legend` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `legend` 的实现时请同步检查调用方与回归测试。
    pub fn legend(mut self, legend: Legend) -> Self {
        self.legend = legend;
        self
    }

    /// 显式指定元素尺寸，供 GraphPage 多面板布局使用。
    /// 输入：`self`、`width`、`height`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`size` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `size` 的实现时请同步检查调用方与回归测试。
    pub fn size(mut self, width: Pixels, height: Pixels) -> Self {
        self.size = Some(gpui::size(width, height));
        self
    }

    /// 导出 SVG 字符串。
    /// 输入：`self`、`width`、`height`。
    /// 返回：返回 `String`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`to_svg` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `to_svg` 的实现时请同步检查调用方与回归测试。
    pub fn to_svg(&self, width: f32, height: f32) -> String {
        crate::export::svg(self, width, height)
    }

    /// 导出 PNG 字节。
    /// 输入：`self`、`width`、`height`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前值转换为目标形式。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    /// 相关：`to_png` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `to_png` 的实现时请同步检查调用方与回归测试。
    pub fn to_png(&self, width: f32, height: f32) -> Result<Vec<u8>, PlotError> {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let svg = self.to_svg(width, height);
        let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
            .map_err(|error| error.to_string())?;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width as u32, height as u32)
            .ok_or_else(|| "invalid PNG size".to_string())?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::default(),
            &mut pixmap.as_mut(),
        );
        pixmap
            .encode_png()
            .map_err(|error| PlotError::message(error.to_string()))
    }

    /// 将绘图导出为单页 PDF。
    /// 输入：`self`、`width`、`height`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前值转换为目标形式。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    /// 相关：`to_pdf` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `to_pdf` 的实现时请同步检查调用方与回归测试。
    pub fn to_pdf(&self, width: f32, height: f32) -> Result<Vec<u8>, PlotError> {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let svg = self.to_svg(width, height);
        crate::pdf::render_pdf(&svg, width, height)
    }

    /// 是否绘制坐标轴和网格。
    ///
    /// 2D 图绘制通用 X/Y 轴与网格；3D 图绘制投影后的 X/Y/Z 三维坐标轴。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`axes` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `axes` 的实现时请同步检查调用方与回归测试。
    pub fn axes(mut self, show: bool) -> Self {
        self.show_axes = show;
        self
    }

    /// 是否绘制绘图区背景。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`background` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `background` 的实现时请同步检查调用方与回归测试。
    pub fn background(mut self, show: bool) -> Self {
        self.show_background = show;
        self
    }

    /// 设置是否显示悬停 Tooltip。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`tooltips` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `tooltips` 的实现时请同步检查调用方与回归测试。
    pub fn tooltips(mut self, show: bool) -> Self {
        self.show_tooltips = show;
        self
    }

    /// 设置图表标题。
    /// 输入：`self`、`title`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`title` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `title` 的实现时请同步检查调用方与回归测试。
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 设置图表副标题。
    /// 输入：`self`、`subtitle`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`subtitle` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `subtitle` 的实现时请同步检查调用方与回归测试。
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// 设置交互。
    /// 输入：`self`、`interactions`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`interactions` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `interactions` 的实现时请同步检查调用方与回归测试。
    pub fn interactions(mut self, interactions: PlotInteractions) -> Self {
        self.interactions = interactions;
        self
    }

    /// 设置 Shift + 拖动选择时的回调。
    /// 输入：`self`、`callback`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`on_selection` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `on_selection` 的实现时请同步检查调用方与回归测试。
    pub fn on_selection(mut self, callback: impl Fn(PlotBounds) + 'static) -> Self {
        self.on_selection = Some(Arc::new(callback));
        self
    }

    /// 设置图例点击切换系列可见性时的回调。
    /// 输入：`self`、`callback`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`on_legend_toggle` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `on_legend_toggle` 的实现时请同步检查调用方与回归测试。
    pub fn on_legend_toggle(mut self, callback: impl Fn(usize, bool) + 'static) -> Self {
        self.on_legend_toggle = Some(Arc::new(callback));
        self
    }

    /// 设置坐标范围变化时的回调（平移、缩放、重置）。
    /// 输入：`self`、`callback`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`on_bounds_change` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `on_bounds_change` 的实现时请同步检查调用方与回归测试。
    pub fn on_bounds_change(mut self, callback: impl Fn(PlotBounds) + 'static) -> Self {
        self.on_bounds_change = Some(Arc::new(callback));
        self
    }

    /// 叠加一个拥有独立坐标范围的 Plot（可用于双 Y 轴 / 多 Y 轴图层）。
    /// 输入：`self`、`plot`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`overlay` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `overlay` 的实现时请同步检查调用方与回归测试。
    pub fn overlay(mut self, plot: Plot) -> Self {
        self.overlays.push(plot);
        self
    }

    /// 根据数据和显式 bounds 计算初始范围。
    /// 输入：`self`。
    /// 返回：返回 `PlotBounds`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`initial_bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `initial_bounds` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn initial_bounds(&self) -> PlotBounds {
        if let Some(bounds) = self.initial_bounds {
            return bounds;
        }
        let mut bounds: Option<PlotBounds> = None;
        for item in &self.items {
            if let Some(item_bounds) = item.bounds() {
                bounds = Some(match bounds {
                    Some(current) => current.union(item_bounds),
                    None => item_bounds,
                });
            }
        }
        bounds.unwrap_or_default()
    }

    /// 功能：resolved范围（`resolved_bounds`）。
    /// 输入：`self`。
    /// 返回：返回 `PlotBounds`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`resolved_bounds` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `resolved_bounds` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn resolved_bounds(&self) -> PlotBounds {
        let mut bounds = self.initial_bounds();
        if let Some(shared) = &self.shared_x {
            let shared = shared.bounds();
            bounds.min_x = shared.min_x;
            bounds.max_x = shared.max_x;
        }
        if let Some(shared) = &self.shared_y {
            let shared = shared.bounds();
            bounds.min_y = shared.min_y;
            bounds.max_y = shared.max_y;
        }
        bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RightOnly;

    impl PlotItem for RightOnly {
        /// 功能：坐标轴侧（`axis_side`）。
        /// 输入：`self`。
        /// 返回：返回 `AxisSide`。
        /// 行为：执行函数名对应的处理并返回结果。
        /// 约束：调用方需保证输入满足函数签名和上下文约束。
        /// 用途：作为内部实现使用。
        /// 相关：`axis_side` 的结果或状态变化由当前模块的调用方继续处理。
        /// 备注：修改 `axis_side` 的实现时请同步检查调用方与回归测试。
        fn axis_side(&self) -> AxisSide {
            AxisSide::Right
        }

        /// 功能：范围（`bounds`）。
        /// 输入：`self`。
        /// 返回：返回可选值。
        /// 行为：执行函数名对应的处理并返回结果。
        /// 约束：调用方需保证输入满足函数签名和上下文约束。
        /// 用途：作为内部实现使用。
        /// 相关：`bounds` 的结果或状态变化由当前模块的调用方继续处理。
        /// 备注：修改 `bounds` 的实现时请同步检查调用方与回归测试。
        fn bounds(&self) -> Option<PlotBounds> {
            None
        }

        /// 功能：形状集合（`shapes`）。
        /// 输入：`self`、`_transform`、`_shapes`。
        /// 返回：无返回值。
        /// 行为：执行函数名对应的处理并返回结果。
        /// 约束：调用方需保证输入满足函数签名和上下文约束。
        /// 用途：作为内部实现使用。
        /// 相关：`shapes` 的结果或状态变化由当前模块的调用方继续处理。
        /// 备注：修改 `shapes` 的实现时请同步检查调用方与回归测试。
        fn shapes(
            &self,
            _transform: &gpui_plot_core::PlotTransform,
            _shapes: &mut Vec<gpui_plot_core::PlotShape>,
        ) {
        }
    }

    struct TopOnly;

    impl PlotItem for TopOnly {
        /// 功能：坐标轴侧（`axis_side`）。
        /// 输入：`self`。
        /// 返回：返回 `AxisSide`。
        /// 行为：执行函数名对应的处理并返回结果。
        /// 约束：调用方需保证输入满足函数签名和上下文约束。
        /// 用途：作为内部实现使用。
        /// 相关：`axis_side` 的结果或状态变化由当前模块的调用方继续处理。
        /// 备注：修改 `axis_side` 的实现时请同步检查调用方与回归测试。
        fn axis_side(&self) -> AxisSide {
            AxisSide::Top
        }

        /// 功能：范围（`bounds`）。
        /// 输入：`self`。
        /// 返回：返回可选值。
        /// 行为：执行函数名对应的处理并返回结果。
        /// 约束：调用方需保证输入满足函数签名和上下文约束。
        /// 用途：作为内部实现使用。
        /// 相关：`bounds` 的结果或状态变化由当前模块的调用方继续处理。
        /// 备注：修改 `bounds` 的实现时请同步检查调用方与回归测试。
        fn bounds(&self) -> Option<PlotBounds> {
            None
        }

        /// 功能：形状集合（`shapes`）。
        /// 输入：`self`、`_transform`、`_shapes`。
        /// 返回：无返回值。
        /// 行为：执行函数名对应的处理并返回结果。
        /// 约束：调用方需保证输入满足函数签名和上下文约束。
        /// 用途：作为内部实现使用。
        /// 相关：`shapes` 的结果或状态变化由当前模块的调用方继续处理。
        /// 备注：修改 `shapes` 的实现时请同步检查调用方与回归测试。
        fn shapes(
            &self,
            _transform: &gpui_plot_core::PlotTransform,
            _shapes: &mut Vec<gpui_plot_core::PlotShape>,
        ) {
        }
    }

    /// 功能：验证 `overlay_attaches_secondary_plot` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `overlay_attaches_secondary_plot` 对应的行为路径。
    /// 备注：调整 `overlay_attaches_secondary_plot` 的断言时请保持测试意图一致。
    #[test]
    fn overlay_attaches_secondary_plot() {
        let plot = Plot::new("primary").overlay(Plot::new("secondary"));
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].id.as_ref(), "secondary");
    }

    /// 功能：验证 `right_item_creates_right_axis_overlay` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `right_item_creates_right_axis_overlay` 对应的行为路径。
    /// 备注：调整 `right_item_creates_right_axis_overlay` 的断言时请保持测试意图一致。
    #[test]
    fn right_item_creates_right_axis_overlay() {
        let plot = Plot::new("right").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 4.0, 0.0, 4.0));
            ui.item_on_right(Line::new(vec![
                gpui_plot_core::PlotPoint::new(0.0, 1.0),
                gpui_plot_core::PlotPoint::new(4.0, 2.0),
            ]));
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
        assert!(plot.overlays[0].legend.visible);
        assert!(Arc::ptr_eq(
            plot.shared_x.as_ref().unwrap().handle(),
            plot.overlays[0].shared_x.as_ref().unwrap().handle()
        ));
    }

    /// 功能：验证 `item_axis_side_routes_to_right_overlay` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `item_axis_side_routes_to_right_overlay` 对应的行为路径。
    /// 备注：调整 `item_axis_side_routes_to_right_overlay` 的断言时请保持测试意图一致。
    #[test]
    fn item_axis_side_routes_to_right_overlay() {
        let plot = Plot::new("auto-right").build(|ui| {
            ui.item(RightOnly);
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    /// 功能：验证 `plot_item_axis_side_routes_to_right_overlay` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plot_item_axis_side_routes_to_right_overlay` 对应的行为路径。
    /// 备注：调整 `plot_item_axis_side_routes_to_right_overlay` 的断言时请保持测试意图一致。
    #[test]
    fn plot_item_axis_side_routes_to_right_overlay() {
        let plot = Plot::new("auto-builder").item(RightOnly);
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    /// 功能：验证 `item_axis_side_routes_to_top_overlay` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `item_axis_side_routes_to_top_overlay` 对应的行为路径。
    /// 备注：调整 `item_axis_side_routes_to_top_overlay` 的断言时请保持测试意图一致。
    #[test]
    fn item_axis_side_routes_to_top_overlay() {
        let plot = Plot::new("auto-top").build(|ui| {
            ui.item(TopOnly);
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    /// 功能：验证 `plot_item_axis_side_routes_to_top_overlay` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plot_item_axis_side_routes_to_top_overlay` 对应的行为路径。
    /// 备注：调整 `plot_item_axis_side_routes_to_top_overlay` 的断言时请保持测试意图一致。
    #[test]
    fn plot_item_axis_side_routes_to_top_overlay() {
        let plot = Plot::new("auto-top-builder").item(TopOnly);
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    /// 功能：验证 `right_overlay_keeps_its_own_y_bounds` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `right_overlay_keeps_its_own_y_bounds` 对应的行为路径。
    /// 备注：调整 `right_overlay_keeps_its_own_y_bounds` 的断言时请保持测试意图一致。
    #[test]
    fn right_overlay_keeps_its_own_y_bounds() {
        let plot = Plot::new("right-bounds").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 4.0, 0.0, 50.0));
            ui.item_on_right(Violin::new(vec![1.0, 2.0, 3.0]).at(0.0).name("violin"));
        });
        let bounds = plot.overlays[0].initial_bounds();
        assert!(bounds.min_y >= 0.9 && bounds.max_y <= 3.1);
    }

    /// 功能：验证 `top_axis_adds_plot_item` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `top_axis_adds_plot_item` 对应的行为路径。
    /// 备注：调整 `top_axis_adds_plot_item` 的断言时请保持测试意图一致。
    #[test]
    fn top_axis_adds_plot_item() {
        let plot = Plot::new("top").build(|ui| {
            ui.top_axis(TopAxis::new());
        });
        assert_eq!(plot.items.len(), 1);
        let plot = Plot::new("top-builder").top_axis(TopAxis::new());
        assert_eq!(plot.items.len(), 1);
    }

    /// 功能：验证 `item_on_top_creates_top_overlay` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `item_on_top_creates_top_overlay` 对应的行为路径。
    /// 备注：调整 `item_on_top_creates_top_overlay` 的断言时请保持测试意图一致。
    #[test]
    fn item_on_top_creates_top_overlay() {
        let plot = Plot::new("top-overlay").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 4.0, 0.0, 1.0));
            ui.item_on_top(Violin::new(vec![1.0, 2.0, 3.0]).at(0.0));
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
        assert!(Arc::ptr_eq(
            plot.shared_y.as_ref().unwrap().handle(),
            plot.overlays[0].shared_y.as_ref().unwrap().handle()
        ));
    }

    /// 功能：验证 `memory_toggles_hidden_series` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `memory_toggles_hidden_series` 对应的行为路径。
    /// 备注：调整 `memory_toggles_hidden_series` 的断言时请保持测试意图一致。
    #[test]
    fn memory_toggles_hidden_series() {
        let mut memory = PlotMemory::new(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
        assert!(!memory.is_hidden(2));
        memory.toggle_hidden(2);
        assert!(memory.is_hidden(2));
        memory.toggle_hidden(2);
        assert!(!memory.is_hidden(2));
    }

    /// 功能：验证 `legend_toggle_callback_is_registered` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `legend_toggle_callback_is_registered` 对应的行为路径。
    /// 备注：调整 `legend_toggle_callback_is_registered` 的断言时请保持测试意图一致。
    #[test]
    fn legend_toggle_callback_is_registered() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hidden = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let call_counter = calls.clone();
        let hidden_flag = hidden.clone();
        let plot = Plot::new("legend-callback").on_legend_toggle(move |index, state| {
            call_counter.fetch_add(index + 1, std::sync::atomic::Ordering::SeqCst);
            hidden_flag.store(state, std::sync::atomic::Ordering::SeqCst);
        });
        (plot.on_legend_toggle.as_ref().unwrap())(2, true);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert!(hidden.load(std::sync::atomic::Ordering::SeqCst));
    }

    /// 功能：验证 `bounds_change_callback_is_registered` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `bounds_change_callback_is_registered` 对应的行为路径。
    /// 备注：调整 `bounds_change_callback_is_registered` 的断言时请保持测试意图一致。
    #[test]
    fn bounds_change_callback_is_registered() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = calls.clone();
        let plot = Plot::new("bounds-callback").on_bounds_change(move |_| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        (plot.on_bounds_change.as_ref().unwrap())(PlotBounds::new(0.0, 2.0, 0.0, 3.0));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// 功能：验证 `callbacks_accept_ui_thread_state` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `callbacks_accept_ui_thread_state` 对应的行为路径。
    /// 备注：调整 `callbacks_accept_ui_thread_state` 的断言时请保持测试意图一致。
    #[test]
    fn callbacks_accept_ui_thread_state() {
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let counter = calls.clone();
        let plot = Plot::new("ui-callback").on_bounds_change(move |_| {
            counter.set(counter.get() + 1);
        });
        (plot.on_bounds_change.as_ref().unwrap())(PlotBounds::new(0.0, 2.0, 0.0, 3.0));
        assert_eq!(calls.get(), 1);
    }

    /// 功能：验证 `legend_toggle_debounces_duplicate_events` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `legend_toggle_debounces_duplicate_events` 对应的行为路径。
    /// 备注：调整 `legend_toggle_debounces_duplicate_events` 的断言时请保持测试意图一致。
    #[test]
    fn legend_toggle_debounces_duplicate_events() {
        let mut memory = PlotMemory::new(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
        assert!(memory.should_toggle_legend(Pos2::new(1.0, 1.0)));
        assert!(!memory.should_toggle_legend(Pos2::new(1.0, 1.0)));
        assert!(memory.should_toggle_legend(Pos2::new(2.0, 1.0)));
    }

    /// 功能：验证 `tooltips_can_be_disabled` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `tooltips_can_be_disabled` 对应的行为路径。
    /// 备注：调整 `tooltips_can_be_disabled` 的断言时请保持测试意图一致。
    #[test]
    fn tooltips_can_be_disabled() {
        let plot = Plot::new("tooltips-off").tooltips(false);
        assert!(!plot.show_tooltips);
        let plot = Plot::new("tooltips-on").tooltips(true);
        assert!(plot.show_tooltips);
    }

    /// 功能：验证 `title_is_registered` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `title_is_registered` 对应的行为路径。
    /// 备注：调整 `title_is_registered` 的断言时请保持测试意图一致。
    #[test]
    fn title_is_registered() {
        let plot = Plot::new("titled")
            .title("Plot Title")
            .subtitle("Plot Subtitle");
        assert_eq!(plot.title.as_deref(), Some("Plot Title"));
        assert_eq!(plot.subtitle.as_deref(), Some("Plot Subtitle"));
        assert_eq!(plot.id(), "titled");
        assert_eq!(plot.title_text(), Some("Plot Title"));
        assert_eq!(plot.subtitle_text(), Some("Plot Subtitle"));
        assert!(!plot.legend_config().visible);
        assert!(plot.tooltips_enabled());
        assert!(plot.axes_visible());
        assert!(plot.background_visible());
        let plot = Plot::new("untitled");
        assert_eq!(plot.title, None);
        assert_eq!(plot.subtitle, None);
        assert_eq!(plot.title_text(), None);
        assert_eq!(plot.subtitle_text(), None);
    }

    /// 功能：验证 `configuration_getters_reflect_builders` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `configuration_getters_reflect_builders` 对应的行为路径。
    /// 备注：调整 `configuration_getters_reflect_builders` 的断言时请保持测试意图一致。
    #[test]
    fn configuration_getters_reflect_builders() {
        let interactions = PlotInteractions {
            pan: false,
            ..Default::default()
        };
        let plot = Plot::new("configured")
            .size(gpui::px(400.0), gpui::px(300.0))
            .theme(PlotTheme::light())
            .interactions(interactions);
        assert_eq!(
            plot.size_px()
                .map(|size| (size.width.as_f32(), size.height.as_f32())),
            Some((400.0, 300.0))
        );
        assert_eq!(
            plot.theme_config().background,
            PlotTheme::light().background
        );
        assert!(!plot.interactions_config().pan);
    }

    /// 功能：验证 `hit_test_finds_points` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `hit_test_finds_points` 对应的行为路径。
    /// 备注：调整 `hit_test_finds_points` 的断言时请保持测试意图一致。
    #[test]
    fn hit_test_finds_points() {
        let plot = Plot::new("hit").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 10.0));
            ui.points(Points::new(vec![
                gpui_plot_core::PlotPoint::new(5.0, 5.0),
                gpui_plot_core::PlotPoint::new(6.0, 6.0),
            ]));
        });
        let area = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        assert!(
            plot.hit_test(
                Pos2::new(50.0, 50.0),
                PlotBounds::new(0.0, 10.0, 0.0, 10.0),
                area
            )
            .is_some()
        );
    }

    /// 功能：验证 `hit_test_finds_top_and_right_overlay_points` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `hit_test_finds_top_and_right_overlay_points` 对应的行为路径。
    /// 备注：调整 `hit_test_finds_top_and_right_overlay_points` 的断言时请保持测试意图一致。
    #[test]
    fn hit_test_finds_top_and_right_overlay_points() {
        let base = || {
            Plot::new("hit").build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 10.0));
                ui.points(Points::new(vec![
                    gpui_plot_core::PlotPoint::new(5.0, 5.0),
                    gpui_plot_core::PlotPoint::new(6.0, 6.0),
                ]));
            })
        };
        let area = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        let bounds = PlotBounds::new(0.0, 10.0, 0.0, 10.0);
        let top = base().item_on_top(Points::new(vec![
            gpui_plot_core::PlotPoint::new(5.0, 5.0),
            gpui_plot_core::PlotPoint::new(6.0, 6.0),
        ]));
        assert!(top.hit_test(Pos2::new(0.0, 50.0), bounds, area).is_some());
        let right = base().item_on_right(Points::new(vec![
            gpui_plot_core::PlotPoint::new(5.0, 5.0),
            gpui_plot_core::PlotPoint::new(6.0, 6.0),
        ]));
        assert!(
            right
                .hit_test(Pos2::new(50.0, 100.0), bounds, area)
                .is_some()
        );
    }

    /// 功能：验证 `overlay_hit_test_uses_shared_axis_bounds` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `overlay_hit_test_uses_shared_axis_bounds` 对应的行为路径。
    /// 备注：调整 `overlay_hit_test_uses_shared_axis_bounds` 的断言时请保持测试意图一致。
    #[test]
    fn overlay_hit_test_uses_shared_axis_bounds() {
        let area = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        let bounds = PlotBounds::new(0.0, 10.0, 0.0, 10.0);
        let mut right = Plot::new("right-shared").item_on_right(Points::new(vec![
            gpui_plot_core::PlotPoint::new(6.0, 5.0),
            gpui_plot_core::PlotPoint::new(8.0, 6.0),
        ]));
        let shared_x = SharedXAxis::new(bounds);
        right.shared_x = Some(shared_x.clone());
        right.overlays[0].shared_x = Some(shared_x);
        assert!(right.hit_test(Pos2::new(80.0, 0.0), bounds, area).is_some());

        let mut top = Plot::new("top-shared").item_on_top(Points::new(vec![
            gpui_plot_core::PlotPoint::new(6.0, 5.0),
            gpui_plot_core::PlotPoint::new(8.0, 6.0),
        ]));
        let shared_y = SharedYAxis::new(bounds);
        top.shared_y = Some(shared_y.clone());
        top.overlays[0].shared_y = Some(shared_y);
        assert!(top.hit_test(Pos2::new(0.0, 50.0), bounds, area).is_some());
    }

    /// 功能：验证 `plots_can_share_x_axis_handle` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plots_can_share_x_axis_handle` 对应的行为路径。
    /// 备注：调整 `plots_can_share_x_axis_handle` 的断言时请保持测试意图一致。
    #[test]
    fn plots_can_share_x_axis_handle() {
        let handle = Plot::shared_x_handle(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
        let first = Plot::new("first").share_x(handle.clone());
        let second = Plot::new("second").share_x(handle);
        assert!(Arc::ptr_eq(
            first.shared_x.as_ref().unwrap().handle(),
            second.shared_x.as_ref().unwrap().handle()
        ));
    }

    /// 功能：验证 `plots_can_share_y_axis_handle` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plots_can_share_y_axis_handle` 对应的行为路径。
    /// 备注：调整 `plots_can_share_y_axis_handle` 的断言时请保持测试意图一致。
    #[test]
    fn plots_can_share_y_axis_handle() {
        let handle = Plot::shared_y_handle(PlotBounds::new(0.0, 1.0, 0.0, 10.0));
        let first = Plot::new("first").share_y(handle.clone());
        let second = Plot::new("second").share_y(handle);
        assert!(Arc::ptr_eq(
            first.shared_y.as_ref().unwrap().handle(),
            second.shared_y.as_ref().unwrap().handle()
        ));
    }

    /// 功能：验证 `exports_png` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `exports_png` 对应的行为路径。
    /// 备注：调整 `exports_png` 的断言时请保持测试意图一致。
    #[test]
    fn exports_png() {
        let png = Plot::new("png").to_png(320.0, 240.0).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    /// 功能：验证 `exports_pdf` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `exports_pdf` 对应的行为路径。
    /// 备注：调整 `exports_pdf` 的断言时请保持测试意图一致。
    #[test]
    fn exports_pdf() {
        let plot = Plot::new("pdf").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 4.0, 0.0, 4.0));
            ui.line(Line::new(vec![
                gpui_plot_core::PlotPoint::new(0.0, 0.0),
                gpui_plot_core::PlotPoint::new(4.0, 4.0),
            ]));
        });
        let pdf = plot.to_pdf(320.0, 240.0).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
    }

    /// 功能：验证 `legend_visibility_controls_update_all_entries` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `legend_visibility_controls_update_all_entries` 对应的行为路径。
    /// 备注：调整 `legend_visibility_controls_update_all_entries` 的断言时请保持测试意图一致。
    #[test]
    fn legend_visibility_controls_update_all_entries() {
        let mut memory = PlotMemory::new(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
        assert_eq!(
            memory.set_legend_visibility(&[0, 2], true),
            vec![(0, true), (2, true)]
        );
        assert!(memory.is_hidden(0));
        assert!(!memory.is_hidden(1));
        assert!(memory.is_hidden(2));
        assert_eq!(
            memory.set_legend_visibility(&[0, 1, 2], false),
            vec![(0, false), (2, false)]
        );
        assert!(!memory.is_hidden(0));
        assert!(!memory.is_hidden(2));
        assert!(memory.set_legend_visibility(&[0, 1, 2], false).is_empty());
    }

    /// 功能：验证 `plot_area_alignment_uses_max_insets` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `plot_area_alignment_uses_max_insets` 对应的行为路径。
    /// 备注：调整 `plot_area_alignment_uses_max_insets` 的断言时请保持测试意图一致。
    #[test]
    fn plot_area_alignment_uses_max_insets() {
        let alignment = PlotAreaAlignment::new();
        assert_eq!(alignment.update("a", 48.0, 80.0), (48.0, 80.0, true));
        assert_eq!(alignment.update("b", 60.0, 60.0), (60.0, 80.0, true));
        assert_eq!(alignment.update("a", 40.0, 70.0), (60.0, 70.0, true));
        assert_eq!(alignment.left(), 60.0);
        assert_eq!(alignment.right(), 70.0);
        alignment.clear();
        assert_eq!(alignment.left(), 0.0);
        assert_eq!(alignment.right(), 0.0);
    }
}

/// 共享的运行时状态。
pub(crate) type SharedPlotMemory = Rc<RefCell<PlotMemory>>;

/// 创建运行时状态。
/// 输入：`bounds`。
/// 返回：返回 `SharedPlotMemory`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`new_memory` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `new_memory` 的实现时请同步检查调用方与回归测试。
pub(crate) fn new_memory(bounds: PlotBounds) -> SharedPlotMemory {
    Rc::new(RefCell::new(PlotMemory::new(bounds)))
}
