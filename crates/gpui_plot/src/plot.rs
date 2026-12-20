//! Plot 容器、构建上下文和运行时状态。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use emath::{Pos2, Rect};
use gpui::{Pixels, Size};
use gpui_plot_core::{
    AxisSide, PlotBounds, PlotHit, PlotItem, PlotTransform,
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
#[derive(Clone, Debug, Default)]
pub struct PlotAreaAlignment {
    entries: HashMap<String, (f32, f32)>,
    left: f32,
    right: f32,
}

impl PlotAreaAlignment {
    /// 创建对齐状态。
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建可由多个 Plot 共享的对齐状态。
    pub fn shared() -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self::new()))
    }

    /// 当前共享的左侧内边距。
    pub fn left(&self) -> f32 {
        self.left
    }

    /// 当前共享的右侧内边距。
    pub fn right(&self) -> f32 {
        self.right
    }

    pub(crate) fn update(&mut self, id: &str, left: f32, right: f32) -> (f32, f32, bool) {
        self.entries.insert(id.to_owned(), (left, right));
        let mut max_left = 0.0_f32;
        let mut max_right = 0.0_f32;
        for &(entry_left, entry_right) in self.entries.values() {
            max_left = max_left.max(entry_left);
            max_right = max_right.max(entry_right);
        }
        let changed = max_left != self.left || max_right != self.right;
        self.left = max_left;
        self.right = max_right;
        (max_left, max_right, changed)
    }
}

impl Default for PlotInteractions {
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
    pub fn item(&mut self, item: impl PlotItem) {
        let item: Box<dyn PlotItem> = Box::new(item);
        match item.axis_side() {
            AxisSide::Right => self.right_items.push(item),
            AxisSide::Top => self.top_items.push(item),
            AxisSide::Left => self.items.push(item),
        }
    }

    /// 将图元添加到右侧独立 Y 轴。
    pub fn item_on_right(&mut self, item: impl PlotItem) {
        self.right_items.push(Box::new(item));
    }

    /// 将图元添加到顶部独立 X 轴。
    pub fn item_on_top(&mut self, item: impl PlotItem) {
        self.top_items.push(Box::new(item));
    }

    /// 添加独立坐标范围的叠加图层。
    pub fn overlay(&mut self, plot: Plot) {
        self.overlays.push(plot);
    }

    /// 添加折线。
    pub fn line(&mut self, line: Line) {
        self.item(line);
    }

    /// 添加散点。
    pub fn points(&mut self, points: Points) {
        self.item(points);
    }

    /// 添加选择高亮图层。
    pub fn selection_highlight(&mut self, highlight: SelectionHighlight) {
        self.item(highlight);
    }

    /// 添加面积图。
    pub fn area(&mut self, area: Area) {
        self.item(area);
    }

    /// 添加直方图。
    pub fn histogram(&mut self, histogram: Histogram) {
        self.item(histogram);
    }

    /// 添加直方图 + 正态分布。
    pub fn histogram_distribution(&mut self, histogram: HistogramDistribution) {
        self.item(histogram);
    }

    /// 添加饼图。
    pub fn pie(&mut self, pie: Pie) {
        self.item(pie);
    }

    /// 添加 3D 饼图。
    pub fn pie3d(&mut self, pie: Pie3D) {
        self.item(pie);
    }

    /// 添加平行坐标图。
    pub fn parallel(&mut self, parallel: Parallel) {
        self.item(parallel);
    }

    /// 添加 Andrews 曲线。
    pub fn andrews(&mut self, andrews: Andrews) {
        self.item(andrews);
    }

    /// 添加气泡矩阵。
    pub fn bubble_matrix(&mut self, matrix: BubbleMatrix) {
        self.item(matrix);
    }

    /// 添加堆叠直方图。
    pub fn stacked_histogram(&mut self, histogram: StackedHistogram) {
        self.item(histogram);
    }

    /// 添加 3D 堆叠热图。
    pub fn stacked_heatmap3d(&mut self, heatmap: StackedHeatmap3D) {
        self.item(heatmap);
    }

    /// 添加堆叠桥形图。
    pub fn stacked_bridge(&mut self, bridge: StackedBridge) {
        self.item(bridge);
    }

    /// 添加 3D 堆叠柱形图。
    pub fn stacked_bars3d(&mut self, bars: StackedBars3D) {
        self.item(bars);
    }

    /// 添加 3D 三元散点。
    pub fn ternary3d(&mut self, ternary: Ternary3D) {
        self.item(ternary);
    }

    /// 添加极坐标热图。
    pub fn polar_heatmap(&mut self, heatmap: PolarHeatmap) {
        self.item(heatmap);
    }

    /// 添加极坐标等高线。
    pub fn polar_contour(&mut self, contour: PolarContour) {
        self.item(contour);
    }

    /// 添加风向玫瑰图。
    pub fn windrose(&mut self, windrose: Windrose) {
        self.item(windrose);
    }

    /// 添加行式折线图。
    pub fn row_line(&mut self, row_line: RowLine) {
        self.item(row_line);
    }

    /// 添加 3D 浮动柱。
    pub fn floating_bars3d(&mut self, bars: FloatingBars3D) {
        self.item(bars);
    }

    /// 添加 3D 函数曲面。
    pub fn function3d(&mut self, function: Function3D) {
        self.item(function);
    }

    /// 添加 3D 参数曲面。
    pub fn parametric3d(&mut self, function: Parametric3D) {
        self.item(function);
    }

    /// 添加堆叠柱状图。
    pub fn stacked_bar_chart(&mut self, chart: StackedBarChart) {
        self.item(chart);
    }

    /// 添加小提琴图。
    pub fn violin(&mut self, violin: Violin) {
        self.item(violin);
    }

    /// 添加等高线。
    pub fn contour(&mut self, contour: Contour) {
        self.item(contour);
    }

    /// 添加雷达图。
    pub fn radar(&mut self, radar: Radar) {
        self.item(radar);
    }

    /// 添加 3D 曲面。
    pub fn surface3d(&mut self, surface: Surface3D) {
        self.item(surface);
    }

    /// 添加极坐标折线。
    pub fn polar_line(&mut self, line: PolarLine) {
        self.item(line);
    }

    /// 添加极坐标柱状图。
    pub fn polar_bar(&mut self, bar: PolarBar) {
        self.item(bar);
    }

    /// 添加三元图。
    pub fn ternary(&mut self, ternary: Ternary) {
        self.item(ternary);
    }

    /// 添加堆叠面积图。
    pub fn stacked_area(&mut self, area: StackedArea) {
        self.item(area);
    }

    /// 添加 K 线图。
    pub fn candlestick(&mut self, chart: Candlestick) {
        self.item(chart);
    }

    /// 添加 Bullet 图。
    pub fn bullet(&mut self, bullet: Bullet) {
        self.item(bullet);
    }

    /// 添加 Lollipop / DropLine。
    pub fn lollipop(&mut self, lollipop: Lollipop) {
        self.item(lollipop);
    }

    /// 添加 3D 散点。
    pub fn scatter3d(&mut self, scatter: Scatter3D) {
        self.item(scatter);
    }

    /// 添加 3D 折线。
    pub fn line3d(&mut self, line: Line3D) {
        self.item(line);
    }

    /// 添加 3D 柱状图。
    pub fn bars3d(&mut self, bars: Bars3D) {
        self.item(bars);
    }

    /// 添加瀑布图。
    pub fn waterfall(&mut self, waterfall: Waterfall) {
        self.item(waterfall);
    }

    /// 添加甘特图。
    pub fn gantt(&mut self, gantt: Gantt) {
        self.item(gantt);
    }

    /// 添加分组柱状图。
    pub fn grouped_bar_chart(&mut self, chart: GroupedBarChart) {
        self.item(chart);
    }

    /// 添加 3D 瀑布图。
    pub fn waterfall3d(&mut self, waterfall: Waterfall3D) {
        self.item(waterfall);
    }

    /// 添加浮动柱 / 区间条。
    pub fn floating_column(&mut self, column: FloatingColumn) {
        self.item(column);
    }

    /// 添加正态 Q-Q 图。
    pub fn qq_plot(&mut self, plot: QQPlot) {
        self.item(plot);
    }

    /// 添加山脊图。
    pub fn ridgeline(&mut self, ridgeline: Ridgeline) {
        self.item(ridgeline);
    }

    /// 添加 3D 向量图。
    pub fn vector3d(&mut self, vectors: Vector3D) {
        self.item(vectors);
    }

    /// 添加 3D 缎带图。
    pub fn ribbon3d(&mut self, ribbon: Ribbon3D) {
        self.item(ribbon);
    }

    /// 添加密度点图。
    pub fn density_dots(&mut self, dots: DensityDots) {
        self.item(dots);
    }

    /// 添加边缘刻度图。
    pub fn rug(&mut self, rug: Rug) {
        self.item(rug);
    }

    /// 添加右侧 Y 轴。
    pub fn right_axis(&mut self, axis: RightAxis) {
        self.item(axis);
    }

    /// 添加顶部 X 轴。
    pub fn top_axis(&mut self, axis: TopAxis) {
        self.item(axis);
    }

    /// 添加箭头。
    pub fn arrows(&mut self, arrows: Arrows) {
        self.item(arrows);
    }

    /// 添加柱状图。
    pub fn bar_chart(&mut self, chart: BarChart) {
        self.item(chart);
    }

    /// 添加箱线图。
    pub fn box_plot(&mut self, plot: BoxPlot) {
        self.item(plot);
    }

    /// 添加热力图。
    pub fn heatmap(&mut self, heatmap: Heatmap) {
        self.item(heatmap);
    }

    /// 添加图像占位图元。
    pub fn image(&mut self, image: PlotImage) {
        self.item(image);
    }

    /// 添加多边形。
    pub fn polygon(&mut self, polygon: Polygon) {
        self.item(polygon);
    }

    /// 添加文本。
    pub fn text(&mut self, text: Text) {
        self.item(text);
    }

    /// 添加矩形树图。
    pub fn treemap(&mut self, treemap: Treemap) {
        self.item(treemap);
    }

    /// 添加旭日图。
    pub fn sunburst(&mut self, sunburst: Sunburst) {
        self.item(sunburst);
    }

    /// 添加桑基图。
    pub fn sankey(&mut self, sankey: Sankey) {
        self.item(sankey);
    }

    /// 添加风筝图。
    pub fn kite_diagram(&mut self, kite: KiteDiagram) {
        self.item(kite);
    }

    /// 添加网络图。
    pub fn network(&mut self, network: Network) {
        self.item(network);
    }

    /// 添加弦图。
    pub fn chord(&mut self, chord: Chord) {
        self.item(chord);
    }

    /// 添加 Stiff 图。
    pub fn stiff(&mut self, stiff: Stiff) {
        self.item(stiff);
    }

    /// 添加聚类图。
    pub fn cluster_plot(&mut self, cluster: ClusterPlot) {
        self.item(cluster);
    }

    /// 添加树状图。
    pub fn dendrogram(&mut self, dendrogram: Dendrogram) {
        self.item(dendrogram);
    }

    /// 添加冲积图。
    pub fn alluvial(&mut self, alluvial: Alluvial) {
        self.item(alluvial);
    }

    /// 添加 Piper 图。
    pub fn piper(&mut self, piper: Piper) {
        self.item(piper);
    }

    /// 添加 Smith 圆图。
    pub fn smith_chart(&mut self, chart: SmithChart) {
        self.item(chart);
    }

    /// 添加 Durov 图。
    pub fn durov(&mut self, durov: Durov) {
        self.item(durov);
    }

    /// 添加两条曲线之间的填充。
    pub fn filled_area(&mut self, area: FilledArea) {
        self.item(area);
    }

    /// 添加水平参考线。
    pub fn hline(&mut self, line: HLine) {
        self.item(line);
    }

    /// 添加垂直参考线。
    pub fn vline(&mut self, line: VLine) {
        self.item(line);
    }

    /// 添加区间高亮。
    pub fn span(&mut self, span: Span) {
        self.item(span);
    }

    /// 设置初始数据范围。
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
    pub(crate) fn is_hidden(&self, index: usize) -> bool {
        self.hidden.get(index).copied().unwrap_or(false)
    }

    /// 切换系列隐藏状态。
    pub(crate) fn toggle_hidden(&mut self, index: usize) {
        if self.hidden.len() <= index {
            self.hidden.resize(index + 1, false);
        }
        self.hidden[index] = !self.hidden[index];
    }

    /// 设置某个系列是否隐藏。
    pub(crate) fn set_hidden(&mut self, index: usize, hidden: bool) {
        if self.hidden.len() <= index {
            self.hidden.resize(index + 1, false);
        }
        self.hidden[index] = hidden;
    }

    /// 批量设置图例条目可见性，返回实际发生变化的条目。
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
    pub(crate) on_selection: Option<Arc<dyn Fn(PlotBounds) + Send + Sync>>,
    pub(crate) on_legend_toggle: Option<Arc<dyn Fn(usize, bool) + Send + Sync>>,
    pub(crate) on_bounds_change: Option<Arc<dyn Fn(PlotBounds) + Send + Sync>>,
    pub(crate) overlays: Vec<Plot>,
    pub(crate) shared_x: Option<Arc<Mutex<PlotBounds>>>,
    pub(crate) shared_y: Option<Arc<Mutex<PlotBounds>>>,
    pub(crate) area_alignment: Option<Arc<Mutex<PlotAreaAlignment>>>,
}

impl Plot {
    /// 创建 Plot；`id` 用于在 GPUI 中持久化交互状态。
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
    pub fn id(&self) -> &str {
        &self.id
    }

    /// 图表标题。
    pub fn title_text(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// 图表副标题。
    pub fn subtitle_text(&self) -> Option<&str> {
        self.subtitle.as_deref()
    }

    /// 图例配置。
    pub fn legend_config(&self) -> &Legend {
        &self.legend
    }

    /// 是否显示 tooltip。
    pub fn tooltips_enabled(&self) -> bool {
        self.show_tooltips
    }

    /// 是否显示坐标轴。
    pub fn axes_visible(&self) -> bool {
        self.show_axes
    }

    /// 是否显示背景。
    pub fn background_visible(&self) -> bool {
        self.show_background
    }

    /// 显式尺寸。
    pub fn size_px(&self) -> Option<Size<Pixels>> {
        self.size
    }

    /// 配色配置。
    pub fn theme_config(&self) -> PlotTheme {
        self.theme
    }

    /// 交互配置。
    pub fn interactions_config(&self) -> PlotInteractions {
        self.interactions
    }

    /// 是否包含 3D 图元。
    pub(crate) fn has_3d(&self) -> bool {
        self.items.iter().any(|item| item.is_3d())
            || self
                .overlays
                .iter()
                .any(|overlay| overlay.items.iter().any(|item| item.is_3d()))
    }

    /// 是否使用数据范围进行缩放/平移。
    pub(crate) fn uses_data_bounds(&self) -> bool {
        self.items.iter().any(|item| item.bounds().is_some())
            || self
                .overlays
                .iter()
                .any(|overlay| overlay.items.iter().any(|item| item.bounds().is_some()))
    }

    /// 具有图例条目的系列索引。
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
    pub fn top_axis(mut self, axis: TopAxis) -> Self {
        self.items.push(Box::new(axis));
        self
    }

    /// 添加折线。
    pub fn line(self, line: Line) -> Self {
        self.item(line)
    }

    /// 添加散点。
    pub fn points(self, points: Points) -> Self {
        self.item(points)
    }

    /// 使用构建上下文添加图元和初始范围。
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
    pub fn x_axis(mut self, axis: Axis) -> Self {
        self.x_axis = axis;
        self
    }

    /// 设置 Y 轴。
    pub fn y_axis(mut self, axis: Axis) -> Self {
        self.y_axis = axis;
        self
    }

    /// 创建共享 X 轴状态。
    pub fn shared_x_handle(initial: PlotBounds) -> Arc<Mutex<PlotBounds>> {
        Arc::new(Mutex::new(initial))
    }

    /// 与其它 Plot 共享 X 轴范围。
    pub fn share_x(mut self, handle: Arc<Mutex<PlotBounds>>) -> Self {
        self.shared_x = Some(handle);
        self
    }

    /// 与其它 Plot 对齐图显区域（左/右留白取组内最大值）。
    pub fn align_plot_area(mut self, handle: Arc<Mutex<PlotAreaAlignment>>) -> Self {
        self.area_alignment = Some(handle);
        self
    }

    /// 创建共享 Y 轴状态。
    pub fn shared_y_handle(initial: PlotBounds) -> Arc<Mutex<PlotBounds>> {
        Arc::new(Mutex::new(initial))
    }

    /// 与其它 Plot 共享 Y 轴范围。
    pub fn share_y(mut self, handle: Arc<Mutex<PlotBounds>>) -> Self {
        self.shared_y = Some(handle);
        self
    }

    /// 设置主题。
    pub fn theme(mut self, theme: PlotTheme) -> Self {
        self.theme = theme;
        self
    }

    /// 设置图例。
    pub fn legend(mut self, legend: Legend) -> Self {
        self.legend = legend;
        self
    }

    /// 显式指定元素尺寸，供 GraphPage 多面板布局使用。
    pub fn size(mut self, width: Pixels, height: Pixels) -> Self {
        self.size = Some(gpui::size(width, height));
        self
    }

    /// 导出 SVG 字符串。
    pub fn to_svg(&self, width: f32, height: f32) -> String {
        crate::export::svg(self, width, height)
    }

    /// 导出 PNG 字节。
    pub fn to_png(&self, width: f32, height: f32) -> Result<Vec<u8>, String> {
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
        pixmap.encode_png().map_err(|error| error.to_string())
    }

    /// 将绘图导出为单页 PDF。
    pub fn to_pdf(&self, width: f32, height: f32) -> Result<Vec<u8>, String> {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let svg = self.to_svg(width, height);
        crate::pdf::render_pdf(&svg, width, height)
    }

    /// 是否绘制 2D 坐标轴和网格。
    pub fn axes(mut self, show: bool) -> Self {
        self.show_axes = show;
        self
    }

    /// 是否绘制绘图区背景。
    pub fn background(mut self, show: bool) -> Self {
        self.show_background = show;
        self
    }

    /// 设置是否显示悬停 Tooltip。
    pub fn tooltips(mut self, show: bool) -> Self {
        self.show_tooltips = show;
        self
    }

    /// 设置图表标题。
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 设置图表副标题。
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// 设置交互。
    pub fn interactions(mut self, interactions: PlotInteractions) -> Self {
        self.interactions = interactions;
        self
    }

    /// 设置 Shift + 拖动选择时的回调。
    pub fn on_selection(mut self, callback: impl Fn(PlotBounds) + Send + Sync + 'static) -> Self {
        self.on_selection = Some(Arc::new(callback));
        self
    }

    /// 设置图例点击切换系列可见性时的回调。
    pub fn on_legend_toggle(
        mut self,
        callback: impl Fn(usize, bool) + Send + Sync + 'static,
    ) -> Self {
        self.on_legend_toggle = Some(Arc::new(callback));
        self
    }

    /// 设置坐标范围变化时的回调（平移、缩放、重置）。
    pub fn on_bounds_change(
        mut self,
        callback: impl Fn(PlotBounds) + Send + Sync + 'static,
    ) -> Self {
        self.on_bounds_change = Some(Arc::new(callback));
        self
    }

    /// 叠加一个拥有独立坐标范围的 Plot（可用于双 Y 轴 / 多 Y 轴图层）。
    pub fn overlay(mut self, plot: Plot) -> Self {
        self.overlays.push(plot);
        self
    }

    /// 根据数据和显式 bounds 计算初始范围。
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

    pub(crate) fn resolved_bounds(&self) -> PlotBounds {
        let mut bounds = self.initial_bounds();
        if let Some(shared) = &self.shared_x {
            if let Ok(shared) = shared.lock() {
                bounds.min_x = shared.min_x;
                bounds.max_x = shared.max_x;
            }
        }
        if let Some(shared) = &self.shared_y {
            if let Ok(shared) = shared.lock() {
                bounds.min_y = shared.min_y;
                bounds.max_y = shared.max_y;
            }
        }
        bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RightOnly;

    impl PlotItem for RightOnly {
        fn axis_side(&self) -> AxisSide {
            AxisSide::Right
        }

        fn bounds(&self) -> Option<PlotBounds> {
            None
        }

        fn shapes(
            &self,
            _transform: &gpui_plot_core::PlotTransform,
            _shapes: &mut Vec<gpui_plot_core::PlotShape>,
        ) {
        }
    }

    struct TopOnly;

    impl PlotItem for TopOnly {
        fn axis_side(&self) -> AxisSide {
            AxisSide::Top
        }

        fn bounds(&self) -> Option<PlotBounds> {
            None
        }

        fn shapes(
            &self,
            _transform: &gpui_plot_core::PlotTransform,
            _shapes: &mut Vec<gpui_plot_core::PlotShape>,
        ) {
        }
    }

    #[test]
    fn overlay_attaches_secondary_plot() {
        let plot = Plot::new("primary").overlay(Plot::new("secondary"));
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].id.as_ref(), "secondary");
    }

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
            plot.shared_x.as_ref().unwrap(),
            plot.overlays[0].shared_x.as_ref().unwrap()
        ));
    }

    #[test]
    fn item_axis_side_routes_to_right_overlay() {
        let plot = Plot::new("auto-right").build(|ui| {
            ui.item(RightOnly);
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    #[test]
    fn plot_item_axis_side_routes_to_right_overlay() {
        let plot = Plot::new("auto-builder").item(RightOnly);
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    #[test]
    fn item_axis_side_routes_to_top_overlay() {
        let plot = Plot::new("auto-top").build(|ui| {
            ui.item(TopOnly);
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    #[test]
    fn plot_item_axis_side_routes_to_top_overlay() {
        let plot = Plot::new("auto-top-builder").item(TopOnly);
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
    }

    #[test]
    fn right_overlay_keeps_its_own_y_bounds() {
        let plot = Plot::new("right-bounds").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 4.0, 0.0, 50.0));
            ui.item_on_right(Violin::new(vec![1.0, 2.0, 3.0]).at(0.0).name("violin"));
        });
        let bounds = plot.overlays[0].initial_bounds();
        assert!(bounds.min_y >= 0.9 && bounds.max_y <= 3.1);
    }

    #[test]
    fn top_axis_adds_plot_item() {
        let plot = Plot::new("top").build(|ui| {
            ui.top_axis(TopAxis::new());
        });
        assert_eq!(plot.items.len(), 1);
        let plot = Plot::new("top-builder").top_axis(TopAxis::new());
        assert_eq!(plot.items.len(), 1);
    }

    #[test]
    fn item_on_top_creates_top_overlay() {
        let plot = Plot::new("top-overlay").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 4.0, 0.0, 1.0));
            ui.item_on_top(Violin::new(vec![1.0, 2.0, 3.0]).at(0.0));
        });
        assert_eq!(plot.overlays.len(), 1);
        assert_eq!(plot.overlays[0].items.len(), 2);
        assert!(Arc::ptr_eq(
            plot.shared_y.as_ref().unwrap(),
            plot.overlays[0].shared_y.as_ref().unwrap()
        ));
    }

    #[test]
    fn memory_toggles_hidden_series() {
        let mut memory = PlotMemory::new(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
        assert!(!memory.is_hidden(2));
        memory.toggle_hidden(2);
        assert!(memory.is_hidden(2));
        memory.toggle_hidden(2);
        assert!(!memory.is_hidden(2));
    }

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

    #[test]
    fn legend_toggle_debounces_duplicate_events() {
        let mut memory = PlotMemory::new(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
        assert!(memory.should_toggle_legend(Pos2::new(1.0, 1.0)));
        assert!(!memory.should_toggle_legend(Pos2::new(1.0, 1.0)));
        assert!(memory.should_toggle_legend(Pos2::new(2.0, 1.0)));
    }

    #[test]
    fn tooltips_can_be_disabled() {
        let plot = Plot::new("tooltips-off").tooltips(false);
        assert!(!plot.show_tooltips);
        let plot = Plot::new("tooltips-on").tooltips(true);
        assert!(plot.show_tooltips);
    }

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

    #[test]
    fn overlay_hit_test_uses_shared_axis_bounds() {
        let area = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        let bounds = PlotBounds::new(0.0, 10.0, 0.0, 10.0);
        let mut right = Plot::new("right-shared").item_on_right(Points::new(vec![
            gpui_plot_core::PlotPoint::new(6.0, 5.0),
            gpui_plot_core::PlotPoint::new(8.0, 6.0),
        ]));
        let shared_x = Arc::new(Mutex::new(bounds));
        right.shared_x = Some(shared_x.clone());
        right.overlays[0].shared_x = Some(shared_x);
        assert!(right.hit_test(Pos2::new(80.0, 0.0), bounds, area).is_some());

        let mut top = Plot::new("top-shared").item_on_top(Points::new(vec![
            gpui_plot_core::PlotPoint::new(6.0, 5.0),
            gpui_plot_core::PlotPoint::new(8.0, 6.0),
        ]));
        let shared_y = Arc::new(Mutex::new(bounds));
        top.shared_y = Some(shared_y.clone());
        top.overlays[0].shared_y = Some(shared_y);
        assert!(top.hit_test(Pos2::new(0.0, 50.0), bounds, area).is_some());
    }

    #[test]
    fn plots_can_share_x_axis_handle() {
        let handle = Plot::shared_x_handle(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
        let first = Plot::new("first").share_x(handle.clone());
        let second = Plot::new("second").share_x(handle);
        assert!(Arc::ptr_eq(
            first.shared_x.as_ref().unwrap(),
            second.shared_x.as_ref().unwrap()
        ));
    }

    #[test]
    fn plots_can_share_y_axis_handle() {
        let handle = Plot::shared_y_handle(PlotBounds::new(0.0, 1.0, 0.0, 10.0));
        let first = Plot::new("first").share_y(handle.clone());
        let second = Plot::new("second").share_y(handle);
        assert!(Arc::ptr_eq(
            first.shared_y.as_ref().unwrap(),
            second.shared_y.as_ref().unwrap()
        ));
    }

    #[test]
    fn exports_png() {
        let png = Plot::new("png").to_png(320.0, 240.0).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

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

    #[test]
    fn plot_area_alignment_uses_max_insets() {
        let mut alignment = PlotAreaAlignment::new();
        assert_eq!(alignment.update("a", 48.0, 80.0), (48.0, 80.0, true));
        assert_eq!(alignment.update("b", 60.0, 60.0), (60.0, 80.0, true));
        assert_eq!(alignment.update("a", 40.0, 70.0), (60.0, 70.0, true));
        assert_eq!(alignment.left(), 60.0);
        assert_eq!(alignment.right(), 70.0);
    }
}

/// 共享的运行时状态。
pub(crate) type SharedPlotMemory = Rc<RefCell<PlotMemory>>;

/// 创建运行时状态。
pub(crate) fn new_memory(bounds: PlotBounds) -> SharedPlotMemory {
    Rc::new(RefCell::new(PlotMemory::new(bounds)))
}
