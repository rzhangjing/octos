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
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`self`、`x`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn at(mut self, x: f64) -> Self {
        self.x = x;
        self
    }

    /// 设置宽度。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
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
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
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
        Some(self.color)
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
            self.x - self.width * 0.5,
            self.x + self.width * 0.5,
            min,
            max,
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
