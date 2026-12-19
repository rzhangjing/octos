//! 小提琴图。

use std::sync::Arc;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 单个小提琴。
pub struct Violin {
    values: Arc<[f64]>,
    x: f64,
    width: f64,
    name: Option<String>,
    color: Color32,
    bandwidth: Option<f64>,
}

impl Violin {
    /// 创建小提琴。
    pub fn new(values: impl Into<Arc<[f64]>>) -> Self {
        Self {
            values: values.into(),
            x: 0.0,
            width: 0.55,
            name: None,
            color: Color32::from_rgba_unmultiplied(79, 143, 247, 90),
            bandwidth: None,
        }
    }

    /// 设置中心 X。
    pub fn at(mut self, x: f64) -> Self {
        self.x = x;
        self
    }

    /// 设置宽度。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// 设置核带宽。
    pub fn bandwidth(mut self, bandwidth: f64) -> Self {
        self.bandwidth = Some(bandwidth);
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

    fn range(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            min = min.min(value);
            max = max.max(value);
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }
}

impl PlotItem for Violin {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let (min, max) = self.range()?;
        Some(PlotBounds::new(
            self.x - self.width * 0.5,
            self.x + self.width * 0.5,
            min,
            max,
        ))
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max)) = self.range() else {
            return;
        };
        let values = self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if values.is_empty() {
            return;
        }
        let mean = values.iter().copied().sum::<f64>() / values.len() as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f64>()
            / values.len() as f64;
        let sd = variance.sqrt();
        let bandwidth = self.bandwidth.unwrap_or_else(|| {
            if sd > 0.0 {
                1.06 * sd * (values.len() as f64).powf(-0.2)
            } else {
                ((max - min) / 10.0).max(1e-6)
            }
        });
        if bandwidth <= 0.0 || max <= min {
            return;
        }

        let samples = 64usize;
        let mut density = vec![0.0_f64; samples + 1];
        let mut maximum = 0.0_f64;
        for (index, density_value) in density.iter_mut().enumerate() {
            let y = min + (max - min) * index as f64 / samples as f64;
            let mut value = 0.0;
            for sample in &values {
                let z = (y - sample) / bandwidth;
                value += (-0.5 * z * z).exp();
            }
            value /= values.len() as f64 * bandwidth * (2.0 * std::f64::consts::PI).sqrt();
            *density_value = value;
            maximum = maximum.max(value);
        }
        if maximum <= 0.0 {
            return;
        }

        let mut points = Vec::with_capacity((samples + 1) * 2);
        for (index, value) in density.iter().enumerate() {
            let y = min + (max - min) * index as f64 / samples as f64;
            let half = self.width * 0.5 * (value / maximum);
            points.push(PlotPoint::new(self.x - half, y));
        }
        for (index, value) in density.iter().enumerate().rev() {
            let y = min + (max - min) * index as f64 / samples as f64;
            let half = self.width * 0.5 * (value / maximum);
            points.push(PlotPoint::new(self.x + half, y));
        }
        let projected = points
            .into_iter()
            .map(|point| transform.position_from_point(point))
            .collect();
        shapes.push(PlotShape::Polygon {
            points: projected,
            fill: Some(self.color),
            stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(79, 143, 247))),
        });
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        _radius: f32,
    ) -> Option<PlotHit> {
        let data = transform.plot_from_screen(cursor);
        let (min, max) = self.range()?;
        if data.x < self.x - self.width * 0.5
            || data.x > self.x + self.width * 0.5
            || data.y < min
            || data.y > max
        {
            return None;
        }
        let label = format!(
            "{}: y={:.3}",
            self.name.as_deref().unwrap_or("violin"),
            data.y
        );
        let point = PlotPoint::new(self.x, data.y);
        Some(PlotHit {
            point,
            screen: cursor,
            label,
        })
    }
}
