//! 散点图元。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::PlotItem,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 散点。
pub struct Points {
    points: PlotPoints,
    name: Option<String>,
    color: Color32,
    radius: f32,
}

impl Points {
    /// 创建散点。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
            radius: 3.0,
        }
    }

    /// 设置图例名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 设置点半径。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl PlotItem for Points {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        self.points.bounds()
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        for point in self.points.resolve(range) {
            if !point.is_finite() {
                continue;
            }
            shapes.push(PlotShape::Circle {
                center: transform.position_from_point(point),
                radius: self.radius,
                fill: self.color,
                stroke: None::<PlotStroke>,
            });
        }
    }
}
