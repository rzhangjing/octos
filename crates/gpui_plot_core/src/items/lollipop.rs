//! Lollipop 图 / 垂直 drop line。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// Lollipop / DropLine。
pub struct Lollipop {
    points: PlotPoints,
    baseline: f64,
    marker_radius: f32,
    name: Option<String>,
    color: Color32,
}

impl Lollipop {
    /// 创建 Lollipop。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            baseline: 0.0,
            marker_radius: 4.0,
            name: None,
            color: Color32::from_rgb(79, 143, 247),
        }
    }

    /// 设置基线。
    pub fn baseline(mut self, baseline: f64) -> Self {
        self.baseline = baseline;
        self
    }

    /// 设置圆点半径；0 表示只画 drop line。
    pub fn marker_radius(mut self, radius: f32) -> Self {
        self.marker_radius = radius.max(0.0);
        self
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
}

impl PlotItem for Lollipop {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let mut bounds = self.points.bounds()?;
        bounds.include(crate::PlotPoint::new(bounds.min_x, self.baseline));
        bounds.include(crate::PlotPoint::new(bounds.max_x, self.baseline));
        Some(bounds)
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        self.points
            .resolve(range)
            .into_iter()
            .filter(|point| point.is_finite())
            .filter_map(|point| {
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, point, screen)| PlotHit {
                point,
                screen,
                label: format!("({:.2}, {:.2})", point.x, point.y),
            })
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        for point in self.points.resolve(range) {
            if !point.is_finite() {
                continue;
            }
            let top = transform.position_from_point(point);
            let base = transform.position_from_point(crate::PlotPoint::new(point.x, self.baseline));
            shapes.push(PlotShape::Line {
                points: vec![base, top],
                stroke: PlotStroke::new(1.0, self.color),
            });
            if self.marker_radius > 0.0 {
                shapes.push(PlotShape::Circle {
                    center: top,
                    radius: self.marker_radius,
                    fill: self.color,
                    stroke: None,
                });
            }
        }
    }
}
