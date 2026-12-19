//! 极坐标气泡图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::PlotShape,
    transform::PlotTransform,
};

/// 极坐标气泡图；X 为角度（弧度），Y 为半径，气泡大小来自 sizes。
pub struct PolarBubble {
    points: PlotPoints,
    sizes: Vec<f64>,
    name: Option<String>,
    color: Color32,
    max_radius: f32,
}

impl PolarBubble {
    /// 创建极坐标气泡图。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            sizes: Vec::new(),
            name: None,
            color: Color32::from_rgba_unmultiplied(79, 143, 247, 170),
            max_radius: 12.0,
        }
    }

    /// 设置气泡大小。
    pub fn sizes(mut self, sizes: impl IntoIterator<Item = f64>) -> Self {
        self.sizes = sizes.into_iter().collect();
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

    /// 设置最大气泡半径。
    pub fn max_radius(mut self, radius: f32) -> Self {
        self.max_radius = radius.max(1.0);
        self
    }

    fn resolved(&self, transform: &PlotTransform) -> Vec<(emath::Pos2, f64, f64)> {
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.4;
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let data = self.points.resolve(range);
        let max_radius = data
            .iter()
            .map(|point| point.y.abs())
            .filter(|value| value.is_finite())
            .fold(0.0_f64, f64::max)
            .max(1e-9);
        data.into_iter()
            .filter_map(|point| {
                if !point.is_finite() {
                    return None;
                }
                let angle = point.x as f32;
                let r = (point.y / max_radius) as f32 * span;
                Some((
                    emath::pos2(center.x + r * angle.cos(), center.y - r * angle.sin()),
                    point.x,
                    point.y,
                ))
            })
            .collect()
    }
}

impl PlotItem for PolarBubble {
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
        let resolved = self.resolved(transform);
        let max_size = self
            .sizes
            .iter()
            .copied()
            .filter(|size| size.is_finite() && *size > 0.0)
            .fold(0.0_f64, f64::max)
            .max(1e-9);
        for (index, (center, _, _)) in resolved.into_iter().enumerate() {
            let size = self
                .sizes
                .get(index)
                .copied()
                .filter(|size| size.is_finite() && *size > 0.0)
                .unwrap_or(max_size);
            let radius = (size / max_size).sqrt() as f32 * self.max_radius;
            shapes.push(PlotShape::Circle {
                center,
                radius: radius.max(2.0),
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
        let resolved = self.resolved(transform);
        let mut best: Option<(f32, PlotHit)> = None;
        for (index, (screen, theta, r)) in resolved.into_iter().enumerate() {
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance > radius {
                continue;
            }
            let size = self.sizes.get(index).copied().unwrap_or(0.0);
            let label = format!(
                "{}: theta={theta:.3}, r={r:.3}, size={size:.3}",
                self.name.as_deref().unwrap_or("polar bubble")
            );
            let hit = PlotHit {
                point: crate::PlotPoint::new(theta, r),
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
