//! 箭头图元。

use ecolor::Color32;
use emath::Vec2;

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 箭头数据。
#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    /// 起点。
    pub start: PlotPoint,
    /// 终点。
    pub end: PlotPoint,
}

impl Arrow {
    /// 创建箭头。
    pub fn new(start: PlotPoint, end: PlotPoint) -> Self {
        Self { start, end }
    }
}

/// 一组箭头。
pub struct Arrows {
    arrows: Vec<Arrow>,
    name: Option<String>,
    color: Color32,
    width: f32,
    head_size: f32,
}

impl Arrows {
    /// 创建箭头组。
    pub fn new(arrows: impl IntoIterator<Item = Arrow>) -> Self {
        Self {
            arrows: arrows.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
            width: 1.5,
            head_size: 9.0,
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

    /// 设置箭头头部大小。
    pub fn head_size(mut self, head_size: f32) -> Self {
        self.head_size = head_size;
        self
    }
}

impl PlotItem for Arrows {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let mut points = self
            .arrows
            .iter()
            .flat_map(|arrow| [arrow.start, arrow.end]);
        let first = points.next()?;
        let mut bounds = PlotBounds::from_points(first, first);
        for point in points {
            bounds.include(point);
        }
        Some(bounds)
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        for arrow in &self.arrows {
            let start = transform.position_from_point(arrow.start);
            let end = transform.position_from_point(arrow.end);
            let delta = Vec2::new(end.x - start.x, end.y - start.y);
            let length = delta.length();
            shapes.push(PlotShape::Line {
                points: vec![start, end],
                stroke: PlotStroke::new(self.width, self.color),
            });
            if length > 1.0 && self.head_size > 0.0 {
                let direction = delta / length;
                let normal = Vec2::new(-direction.y, direction.x);
                let base = end - direction * self.head_size;
                let half = self.head_size * 0.45;
                shapes.push(PlotShape::Polygon {
                    points: vec![end, base + normal * half, base - normal * half],
                    fill: Some(self.color),
                    stroke: None,
                });
            }
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let mut best: Option<(f32, PlotHit)> = None;
        for arrow in &self.arrows {
            let start = transform.position_from_point(arrow.start);
            let end = transform.position_from_point(arrow.end);
            let midpoint = emath::pos2((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
            let distance = (midpoint.x - cursor.x).hypot(midpoint.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = format!(
                "{}: start=({:.3}, {:.3}), end=({:.3}, {:.3})",
                self.name.as_deref().unwrap_or("arrows"),
                arrow.start.x,
                arrow.start.y,
                arrow.end.x,
                arrow.end.y
            );
            let hit = PlotHit {
                point: crate::PlotPoint::new(
                    (arrow.start.x + arrow.end.x) * 0.5,
                    (arrow.start.y + arrow.end.y) * 0.5,
                ),
                screen: midpoint,
                label,
            };
            if best
                .as_ref()
                .is_none_or(|(best_distance, _)| distance < *best_distance)
            {
                best = Some((distance, hit));
            }
        }
        best.map(|(_, hit)| hit)
    }
}
