//! 山脊图 / Ridgeline。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 多分布山脊图。
pub struct Ridgeline {
    series: Vec<Vec<f64>>,
    name: Option<String>,
    colors: Vec<Color32>,
    bandwidth: Option<f64>,
    height: f64,
}

impl Ridgeline {
    /// 创建山脊图。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            bandwidth: None,
            height: 0.85,
        }
    }

    /// 设置名称。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    /// 输入：`self`、`colors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// 设置核带宽。
    /// 输入：`self`、`bandwidth`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bandwidth(mut self, bandwidth: f64) -> Self {
        self.bandwidth = Some(bandwidth);
        self
    }

    /// 设置单个山脊高度。
    /// 输入：`self`、`height`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn height(mut self, height: f64) -> Self {
        self.height = height.max(0.0);
        self
    }

    /// 功能：范围（`range`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn range(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for series in &self.series {
            for value in series.iter().copied().filter(|value| value.is_finite()) {
                min = min.min(value);
                max = max.max(value);
            }
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }
}

impl PlotItem for Ridgeline {
    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// 功能：返回颜色（`color`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn color(&self) -> Option<Color32> {
        self.colors.first().copied()
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        let (min, max) = self.range()?;
        Some(PlotBounds::new(
            min,
            max,
            0.0,
            self.series.len() as f64 + self.height,
        ))
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max)) = self.range() else {
            return;
        };
        if max <= min {
            return;
        }
        let samples = 64usize;
        for (series_index, series) in self.series.iter().enumerate() {
            let values = series
                .iter()
                .copied()
                .filter(|value| value.is_finite())
                .collect::<Vec<_>>();
            if values.len() < 2 {
                continue;
            }
            let mean = values.iter().sum::<f64>() / values.len() as f64;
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
            if bandwidth <= 0.0 {
                continue;
            }
            let baseline = series_index as f64;
            let mut density = vec![0.0_f64; samples + 1];
            let mut maximum = 0.0_f64;
            for (index, density_value) in density.iter_mut().enumerate() {
                let x = min + (max - min) * index as f64 / samples as f64;
                let mut value = 0.0;
                for sample in &values {
                    let z = (x - sample) / bandwidth;
                    value += (-0.5 * z * z).exp();
                }
                value /= values.len() as f64 * bandwidth * (2.0 * std::f64::consts::PI).sqrt();
                *density_value = value;
                maximum = maximum.max(value);
            }
            if maximum <= 0.0 {
                continue;
            }
            let color = self
                .colors
                .get(series_index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            let mut points = Vec::with_capacity((samples + 1) * 2);
            for (index, value) in density.iter().enumerate() {
                let x = min + (max - min) * index as f64 / samples as f64;
                let y = baseline + self.height * value / maximum;
                points.push(transform.position_from_point(crate::PlotPoint::new(x, y)));
            }
            for index in (0..=samples).rev() {
                let x = min + (max - min) * index as f64 / samples as f64;
                points.push(transform.position_from_point(crate::PlotPoint::new(x, baseline)));
            }
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: Some(PlotStroke::new(1.0, color)),
            });
        }
    }

    /// 功能：查找最近（`find_closest`）。
    /// 输入：`self`、`cursor`、`transform`、`_radius`。
    /// 返回：返回可选值。
    /// 行为：在候选集合中查找匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        _radius: f32,
    ) -> Option<PlotHit> {
        let data = transform.plot_from_screen(cursor);
        let (min, max) = self.range()?;
        if max <= min {
            return None;
        }
        for (series_index, series) in self.series.iter().enumerate() {
            let values = series
                .iter()
                .copied()
                .filter(|value| value.is_finite())
                .collect::<Vec<_>>();
            if values.len() < 2 {
                continue;
            }
            let mean = values.iter().sum::<f64>() / values.len() as f64;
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
            if bandwidth <= 0.0 {
                continue;
            }
            let mut maximum = 0.0_f64;
            let samples = 64usize;
            let mut density_at_cursor = 0.0;
            for index in 0..=samples {
                let x = min + (max - min) * index as f64 / samples as f64;
                let mut value = 0.0;
                for sample in &values {
                    let z = (x - sample) / bandwidth;
                    value += (-0.5 * z * z).exp();
                }
                value /= values.len() as f64 * bandwidth * (2.0 * std::f64::consts::PI).sqrt();
                maximum = maximum.max(value);
                if index == samples {
                    let mut cursor_value = 0.0;
                    for sample in &values {
                        let z = (data.x - sample) / bandwidth;
                        cursor_value += (-0.5 * z * z).exp();
                    }
                    density_at_cursor = cursor_value
                        / (values.len() as f64 * bandwidth * (2.0 * std::f64::consts::PI).sqrt());
                }
            }
            if maximum <= 0.0 {
                continue;
            }
            let baseline = series_index as f64;
            let top = baseline + self.height * density_at_cursor / maximum;
            if data.x >= min && data.x <= max && data.y >= baseline && data.y <= top {
                let label = format!(
                    "{}: series={series_index}, x={:.3}",
                    self.name.as_deref().unwrap_or("ridgeline"),
                    data.x
                );
                return Some(PlotHit {
                    point: crate::PlotPoint::new(data.x, baseline),
                    screen: cursor,
                    label,
                });
            }
        }
        None
    }
}
