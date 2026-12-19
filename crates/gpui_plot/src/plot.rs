//! Plot 容器、构建上下文和运行时状态。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use emath::{Pos2, Rect};
use gpui::{Pixels, Size};
use gpui_plot_core::{
    PlotBounds, PlotItem,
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
    bounds: Option<PlotBounds>,
    overlays: Vec<Plot>,
}

impl PlotUi {
    /// 添加任意图元。
    pub fn item(&mut self, item: impl PlotItem) {
        self.items.push(Box::new(item));
    }

    /// 将图元添加到右侧独立 Y 轴。
    pub fn item_on_right(&mut self, item: impl PlotItem) {
        self.right_items.push(Box::new(item));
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
    /// 3D 相机附加旋转。
    pub(crate) camera_yaw: f32,
    pub(crate) camera_pitch: f32,
    pub(crate) selection: Option<PlotBounds>,
    pub(crate) cursor: Option<Pos2>,
}

impl PlotMemory {
    pub(crate) fn new(initial_bounds: PlotBounds) -> Self {
        Self {
            bounds: initial_bounds,
            initial_bounds,
            drag: None,
            hidden: Vec::new(),
            legend_hits: Vec::new(),
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            selection: None,
            cursor: None,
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
    pub(crate) on_selection: Option<Arc<dyn Fn(PlotBounds) + Send + Sync>>,
    pub(crate) overlays: Vec<Plot>,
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
            on_selection: None,
            overlays: Vec::new(),
        }
    }

    /// 添加图元。
    pub fn item(mut self, item: impl PlotItem) -> Self {
        self.items.push(Box::new(item));
        self
    }

    /// 将图元添加到右侧独立 Y 轴。
    pub fn item_on_right(mut self, item: impl PlotItem) -> Self {
        let mut overlay = Plot::new(format!("{}::right", self.id));
        overlay.items.push(Box::new(item));
        overlay.items.push(Box::new(RightAxis::new()));
        overlay.legend = Legend::top_right();
        self.overlays.push(overlay);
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
            overlay.legend = Legend::top_right();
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

/// 共享的运行时状态。
pub(crate) type SharedPlotMemory = Rc<RefCell<PlotMemory>>;

/// 创建运行时状态。
pub(crate) fn new_memory(bounds: PlotBounds) -> SharedPlotMemory {
    Rc::new(RefCell::new(PlotMemory::new(bounds)))
}
