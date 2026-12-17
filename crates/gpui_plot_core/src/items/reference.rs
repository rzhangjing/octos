//! 参考线、区间和跨整个坐标域的标记。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::PlotItem,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 水平参考线。
pub struct HLine {
    y: f64,
    name: Option<String>,
    color: Color32,
    width: f32,
}

impl HLine {
    /// 创建水平参考线。
    pub fn new(y: f64) -> Self {
        Self {
            y,
            name: None,
            color: Color32::from_rgb(244, 135, 113),
            width: 1.0,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 设置线宽。
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl PlotItem for HLine {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let bounds = transform.bounds();
        shapes.push(PlotShape::Line {
            points: vec![
                transform.position_from_point(PlotPoint::new(bounds.min_x, self.y)),
                transform.position_from_point(PlotPoint::new(bounds.max_x, self.y)),
            ],
            stroke: PlotStroke::new(self.width, self.color),
        });
    }
}

/// 垂直参考线。
pub struct VLine {
    x: f64,
    name: Option<String>,
    color: Color32,
    width: f32,
}

impl VLine {
    /// 创建垂直参考线。
    pub fn new(x: f64) -> Self {
        Self {
            x,
            name: None,
            color: Color32::from_rgb(78, 201, 176),
            width: 1.0,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 设置线宽。
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl PlotItem for VLine {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let bounds = transform.bounds();
        shapes.push(PlotShape::Line {
            points: vec![
                transform.position_from_point(PlotPoint::new(self.x, bounds.min_y)),
                transform.position_from_point(PlotPoint::new(self.x, bounds.max_y)),
            ],
            stroke: PlotStroke::new(self.width, self.color),
        });
    }
}

/// 坐标区间高亮。
#[derive(Default)]
pub struct Span {
    x_range: Option<(f64, f64)>,
    y_range: Option<(f64, f64)>,
    name: Option<String>,
    fill: Option<Color32>,
}

impl Span {
    /// 创建横跨整个绘图区的区间。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置 X 区间。
    pub fn x_range(mut self, min: f64, max: f64) -> Self {
        self.x_range = Some((min, max));
        self
    }

    /// 设置 Y 区间。
    pub fn y_range(mut self, min: f64, max: f64) -> Self {
        self.y_range = Some((min, max));
        self
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置填充色。
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    fn fill_color(&self) -> Color32 {
        self.fill
            .unwrap_or_else(|| Color32::from_rgba_unmultiplied(244, 135, 113, 90))
    }
}

impl PlotItem for Span {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.fill_color())
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let bounds = transform.bounds();
        let x = self
            .x_range
            .map(|(a, b)| (a.min(b), a.max(b)))
            .unwrap_or((bounds.min_x, bounds.max_x));
        let y = self
            .y_range
            .map(|(a, b)| (a.min(b), a.max(b)))
            .unwrap_or((bounds.min_y, bounds.max_y));
        let a = transform.position_from_point(PlotPoint::new(x.0, y.0));
        let b = transform.position_from_point(PlotPoint::new(x.1, y.1));
        let rect = Rect::from_min_max(
            pos2(a.x.min(b.x), a.y.min(b.y)),
            pos2(a.x.max(b.x), a.y.max(b.y)),
        );
        shapes.push(PlotShape::Rect {
            rect,
            radius: 0.0,
            fill: self.fill_color(),
            stroke: None,
        });
    }
}
