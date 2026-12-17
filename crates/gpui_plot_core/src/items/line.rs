//! 折线图元。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::PlotItem,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 折线。
pub struct Line {
    points: PlotPoints,
    name: Option<String>,
    stroke: PlotStroke,
}

impl Line {
    /// 创建折线。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            name: None,
            stroke: PlotStroke::default(),
        }
    }

    /// 设置图例名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置描边。
    pub fn stroke(mut self, stroke: PlotStroke) -> Self {
        self.stroke = stroke;
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.stroke.color = color;
        self
    }

    /// 设置线宽。
    pub fn width(mut self, width: f32) -> Self {
        self.stroke.width = width;
        self
    }
}

impl PlotItem for Line {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.stroke.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        self.points.bounds()
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let points = self.points.resolve(range);
        let projected = points
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| transform.position_from_point(point))
            .collect::<Vec<_>>();
        if projected.len() >= 2 {
            shapes.push(PlotShape::Line {
                points: projected,
                stroke: self.stroke,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use emath::{Rect, pos2, vec2};

    use crate::{bounds::PlotBounds, data::PlotPoint, transform::PlotTransform};

    use super::*;

    fn transform() -> PlotTransform {
        PlotTransform::new(
            PlotBounds::new(0.0, 10.0, 0.0, 10.0),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)),
        )
    }

    #[test]
    fn line_projects_points_to_screen() {
        let data: Arc<[PlotPoint]> =
            vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(10.0, 10.0)].into();
        let line = Line::new(data);
        let mut shapes = Vec::new();
        line.shapes(&transform(), &mut shapes);
        match &shapes[0] {
            PlotShape::Line { points, .. } => {
                assert_eq!(points[0], pos2(0.0, 100.0));
                assert_eq!(points[1], pos2(100.0, 0.0));
            }
            _ => panic!("expected line"),
        }
    }

    #[test]
    fn line_bounds_are_data_bounds() {
        let data: Arc<[PlotPoint]> =
            vec![PlotPoint::new(-1.0, 2.0), PlotPoint::new(3.0, 4.0)].into();
        let bounds = Line::new(data).bounds().unwrap();
        assert_eq!(bounds, PlotBounds::new(-1.0, 3.0, 2.0, 4.0));
    }
}
