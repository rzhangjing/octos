//! 密度点图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::PlotShape,
    transform::PlotTransform,
};

/// 点密度图。
pub struct DensityDots {
    points: PlotPoints,
    radius: f32,
    name: Option<String>,
    color: Color32,
}

impl DensityDots {
    /// 创建密度点图。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            radius: 3.0,
            name: None,
            color: Color32::from_rgba_unmultiplied(79, 143, 247, 150),
        }
    }

    /// 设置点半径。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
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

impl PlotItem for DensityDots {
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
                stroke: None,
            });
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let mut best: Option<(f32, PlotHit)> = None;
        for point in self.points.resolve(range) {
            if !point.is_finite() {
                continue;
            }
            let screen = transform.position_from_point(point);
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = match self.name.as_deref() {
                Some(name) => format!("{name}: x={:.3}, y={:.3}", point.x, point.y),
                None => format!("x={:.3}, y={:.3}", point.x, point.y),
            };
            let hit = PlotHit {
                point,
                screen,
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
