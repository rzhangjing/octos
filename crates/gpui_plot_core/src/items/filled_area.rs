//! 两条曲线之间的填充区域。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 两条曲线之间的填充。
pub struct FilledArea {
    upper: PlotPoints,
    lower: PlotPoints,
    name: Option<String>,
    fill: Color32,
    stroke: Option<PlotStroke>,
}

impl FilledArea {
    /// 创建填充区域。
    pub fn new(upper: impl Into<PlotPoints>, lower: impl Into<PlotPoints>) -> Self {
        Self {
            upper: upper.into(),
            lower: lower.into(),
            name: None,
            fill: Color32::from_rgba_unmultiplied(79, 143, 247, 70),
            stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(79, 143, 247))),
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置填充色。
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

impl PlotItem for FilledArea {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.fill)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        match (self.upper.bounds(), self.lower.bounds()) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let upper = self.upper.resolve(range.clone());
        let lower = self.lower.resolve(range);
        let mut points = upper
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| transform.position_from_point(point))
            .collect::<Vec<_>>();
        points.extend(
            lower
                .iter()
                .rev()
                .copied()
                .filter(|point| point.is_finite())
                .map(|point| transform.position_from_point(point)),
        );
        if points.len() >= 3 {
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(self.fill),
                stroke: self.stroke,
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
        for (label, points) in [
            ("upper", self.upper.resolve(range.clone())),
            ("lower", self.lower.resolve(range)),
        ] {
            for point in points {
                if !point.is_finite() {
                    continue;
                }
                let screen = transform.position_from_point(point);
                let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
                if distance > radius {
                    continue;
                }
                let text = format!(
                    "{}: {label} x={:.3}, y={:.3}",
                    self.name.as_deref().unwrap_or("filled area"),
                    point.x,
                    point.y
                );
                let hit = PlotHit {
                    point,
                    screen,
                    label: text,
                };
                if best
                    .as_ref()
                    .is_none_or(|(best_distance, _)| distance < *best_distance)
                {
                    best = Some((distance, hit));
                }
            }
        }
        best.map(|(_, hit)| hit)
    }
}
