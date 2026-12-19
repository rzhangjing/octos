//! 到基线的面积图元。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 折线到基线之间的填充区域。
pub struct Area {
    points: PlotPoints,
    baseline: f64,
    name: Option<String>,
    fill: Color32,
    stroke: Option<PlotStroke>,
}

impl Area {
    /// 创建面积图。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            baseline: 0.0,
            name: None,
            fill: Color32::from_rgba_unmultiplied(79, 143, 247, 70),
            stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(79, 143, 247))),
        }
    }

    /// 设置基线。
    pub fn baseline(mut self, baseline: f64) -> Self {
        self.baseline = baseline;
        self
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置填充颜色。
    pub fn fill(mut self, color: Color32) -> Self {
        self.fill = color;
        self
    }

    /// 设置描边。
    pub fn stroke(mut self, stroke: impl Into<Option<PlotStroke>>) -> Self {
        self.stroke = stroke.into();
        self
    }
}

impl PlotItem for Area {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.fill)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let mut bounds = self.points.bounds()?;
        bounds.include(crate::PlotPoint::new(bounds.min_x, self.baseline));
        bounds.include(crate::PlotPoint::new(bounds.max_x, self.baseline));
        Some(bounds)
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let points = self.points.resolve(range);
        let mut projected = points
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| transform.position_from_point(point))
            .collect::<Vec<_>>();
        if projected.len() < 2 {
            return;
        }
        let baseline = transform.screen_y(self.baseline);
        let first_x = projected[0].x;
        let last_x = projected[projected.len() - 1].x;
        projected.push(emath::pos2(last_x, baseline));
        projected.push(emath::pos2(first_x, baseline));
        shapes.push(PlotShape::Polygon {
            points: projected,
            fill: Some(self.fill),
            stroke: self.stroke,
        });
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
