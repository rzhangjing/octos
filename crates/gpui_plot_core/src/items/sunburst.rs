//! 旭日图（单层环）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, TextAlign},
    transform::PlotTransform,
};

/// 旭日图环。
pub struct Sunburst {
    values: Vec<f64>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
    inner_radius: f32,
}

impl Sunburst {
    /// 创建旭日图。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            labels: Vec::new(),
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            inner_radius: 0.35,
        }
    }

    /// 设置标签。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// 设置内半径比例。
    pub fn inner_radius(mut self, radius: f32) -> Self {
        self.inner_radius = radius.clamp(0.0, 0.95);
        self
    }
}

impl PlotItem for Sunburst {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        self.colors.first().copied()
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let total = self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .sum::<f64>();
        if total <= 0.0 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let outer = rect.width().min(rect.height()) * 0.4;
        let inner = outer * self.inner_radius;
        let middle = (outer + inner) * 0.5;
        let mut start = 0.0_f32;
        for (index, value) in self.values.iter().copied().enumerate() {
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let sweep = (value / total) as f32 * std::f32::consts::TAU;
            let angle = start + sweep * 0.5;
            start += sweep;
            let screen = emath::pos2(
                center.x + middle * angle.cos(),
                center.y - middle * angle.sin(),
            );
            let distance = cursor.distance(screen);
            if distance <= radius {
                return Some(PlotHit {
                    point: crate::PlotPoint::new(
                        (angle as f64).cos() * (value / total),
                        (angle as f64).sin() * (value / total),
                    ),
                    screen,
                    label: format!(
                        "{}: {:.2}",
                        self.labels
                            .get(index)
                            .cloned()
                            .unwrap_or_else(|| format!("item {}", index + 1)),
                        value
                    ),
                });
            }
        }
        None
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let total = self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .sum::<f64>();
        if total <= 0.0 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let inner = radius * self.inner_radius;
        let mut start = 0.0_f32;
        for (index, value) in self.values.iter().copied().enumerate() {
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let sweep = (value / total) as f32 * std::f32::consts::TAU;
            let end = start + sweep;
            let segments = ((sweep * 18.0).ceil() as usize).max(4);
            let mut points = Vec::new();
            for segment in 0..=segments {
                let angle = start + sweep * segment as f32 / segments as f32;
                points.push(emath::pos2(
                    center.x + radius * angle.cos(),
                    center.y - radius * angle.sin(),
                ));
            }
            for segment in (0..=segments).rev() {
                let angle = start + sweep * segment as f32 / segments as f32;
                points.push(emath::pos2(
                    center.x + inner * angle.cos(),
                    center.y - inner * angle.sin(),
                ));
            }
            let color = self
                .colors
                .get(index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: None,
            });
            if sweep > 0.2 {
                let mid = (start + end) * 0.5;
                let label_radius = (radius + inner) * 0.5;
                let label = self
                    .labels
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("{value:.1}"));
                shapes.push(PlotShape::Text {
                    position: emath::pos2(
                        center.x + label_radius * mid.cos(),
                        center.y - label_radius * mid.sin(),
                    ),
                    text: label,
                    color: Color32::from_rgb(245, 245, 245),
                    size: 11.0,
                    align: TextAlign::Center,
                });
            }
            start = end;
        }
    }
}
