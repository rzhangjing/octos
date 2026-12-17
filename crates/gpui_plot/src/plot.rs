//! Plot 容器、构建上下文和运行时状态。

use std::cell::RefCell;
use std::rc::Rc;

use emath::Pos2;
use gpui_plot_core::{
    PlotBounds, PlotItem,
    items::{
        arrows::Arrows,
        bar_chart::BarChart,
        box_plot::BoxPlot,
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

use crate::{axis::Axis, theme::PlotTheme};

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
}

impl Default for PlotInteractions {
    fn default() -> Self {
        Self {
            pan: true,
            scroll_zoom: true,
            box_zoom: true,
            reset: true,
        }
    }
}

/// 图表构建上下文。
#[derive(Default)]
pub struct PlotUi {
    items: Vec<Box<dyn PlotItem>>,
    bounds: Option<PlotBounds>,
}

impl PlotUi {
    /// 添加任意图元。
    pub fn item(&mut self, item: impl PlotItem) {
        self.items.push(Box::new(item));
    }

    /// 添加折线。
    pub fn line(&mut self, line: Line) {
        self.item(line);
    }

    /// 添加散点。
    pub fn points(&mut self, points: Points) {
        self.item(points);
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
}

/// 按 ElementId 持久化的图表运行时状态。
pub struct PlotMemory {
    /// 当前数据范围。
    pub(crate) bounds: PlotBounds,
    /// 重置时恢复的初始范围。
    pub(crate) initial_bounds: PlotBounds,
    /// 当前拖拽。
    pub(crate) drag: Option<DragState>,
}

impl PlotMemory {
    pub(crate) fn new(initial_bounds: PlotBounds) -> Self {
        Self {
            bounds: initial_bounds,
            initial_bounds,
            drag: None,
        }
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
    pub(crate) interactions: PlotInteractions,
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
            interactions: PlotInteractions::default(),
        }
    }

    /// 添加图元。
    pub fn item(mut self, item: impl PlotItem) -> Self {
        self.items.push(Box::new(item));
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

    /// 设置交互。
    pub fn interactions(mut self, interactions: PlotInteractions) -> Self {
        self.interactions = interactions;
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

/// 共享的运行时状态。
pub(crate) type SharedPlotMemory = Rc<RefCell<PlotMemory>>;

/// 创建运行时状态。
pub(crate) fn new_memory(bounds: PlotBounds) -> SharedPlotMemory {
    Rc::new(RefCell::new(PlotMemory::new(bounds)))
}
