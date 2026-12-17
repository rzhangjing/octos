//! 多边形图元。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::PlotItem,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 多边形。
pub struct Polygon {
    points: Vec<PlotPoint>,
    name: Option<String>,
    fill: Option<Color32>,
    stroke: Option<PlotStroke>,
}

impl Polygon {
    /// 创建多边形。
    pub fn new(points: impl IntoIterator<Item = PlotPoint>) -> Self {
        Self {
            points: points.into_iter().collect(),
            name: None,
            fill: Some(Color32::from_rgba_unmultiplied(79, 143, 247, 80)),
            stroke: Some(PlotStroke::new(1.5, Color32::from_rgb(79, 143, 247))),
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置填充。
    pub fn fill(mut self, fill: impl Into<Option<Color32>>) -> Self {
        self.fill = fill.into();
        self
    }

    /// 设置描边。
    pub fn stroke(mut self, stroke: impl Into<Option<PlotStroke>>) -> Self {
        self.stroke = stroke.into();
        self
    }
}

impl PlotItem for Polygon {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        self.fill.or_else(|| self.stroke.map(|stroke| stroke.color))
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let mut points = self.points.iter().copied();
        let first = points.next()?;
        let mut bounds = PlotBounds::from_points(first, first);
        for point in points {
            bounds.include(point);
        }
        Some(bounds)
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let points = self
            .points
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| transform.position_from_point(point))
            .collect::<Vec<_>>();
        if points.len() >= 3 {
            shapes.push(PlotShape::Polygon {
                points,
                fill: self.fill,
                stroke: self.stroke,
            });
        }
    }
}
