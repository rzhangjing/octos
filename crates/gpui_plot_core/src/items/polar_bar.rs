//! 极坐标柱状图 / 玫瑰图。

use ecolor::Color32;
use emath::pos2;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 极坐标柱状图。
pub struct PolarBar {
    values: Vec<f64>,
    name: Option<String>,
    inner_radius: f32,
    gap: f32,
    colors: Vec<Color32>,
}

impl PolarBar {
    /// 创建极坐标柱状图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            name: None,
            inner_radius: 0.0,
            gap: 0.08,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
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

    /// 设置内半径。
    /// 输入：`self`、`radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn inner_radius(mut self, radius: f32) -> Self {
        self.inner_radius = radius.clamp(0.0, 0.9);
        self
    }

    /// 设置扇区之间的空隙。
    /// 输入：`self`、`gap`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.clamp(0.0, 0.5);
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

    /// 功能：最大值（`max_value`）。
    /// 输入：`self`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn max_value(&self) -> f64 {
        self.values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .fold(0.0_f64, f64::max)
            .max(1e-9)
    }
}

impl PlotItem for PolarBar {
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
        None
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let count = self.values.len();
        if count == 0 {
            return;
        }
        let max_value = self.max_value();
        let step = std::f32::consts::TAU / count as f32;
        let inner = radius * self.inner_radius;
        for (index, value) in self.values.iter().copied().enumerate() {
            if !value.is_finite() {
                continue;
            }
            let start = index as f32 * step + step * self.gap * 0.5;
            let end = (index + 1) as f32 * step - step * self.gap * 0.5;
            let outer = radius * (value / max_value) as f32;
            if outer <= inner {
                continue;
            }
            let segments = 8;
            let mut points = Vec::with_capacity(segments * 2 + 2);
            for segment in 0..=segments {
                let angle = start + (end - start) * segment as f32 / segments as f32;
                points.push(pos2(
                    center.x + outer * angle.cos(),
                    center.y - outer * angle.sin(),
                ));
            }
            for segment in (0..=segments).rev() {
                let angle = start + (end - start) * segment as f32 / segments as f32;
                points.push(pos2(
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
                stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(30, 30, 30))),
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
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.4;
        let count = self.values.len();
        if count == 0 || span <= 0.0 {
            return None;
        }
        let dx = cursor.x - center.x;
        let dy = cursor.y - center.y;
        let distance = dx.hypot(dy);
        if distance > span {
            return None;
        }
        let mut angle = (-dy).atan2(dx);
        if angle < 0.0 {
            angle += std::f32::consts::TAU;
        }
        let step = std::f32::consts::TAU / count as f32;
        let index = (angle / step).floor() as usize;
        let value = self.values.get(index).copied()?;
        if !value.is_finite() {
            return None;
        }
        let inner = span * self.inner_radius;
        let outer = span * (value / self.max_value()) as f32;
        if distance < inner || distance > outer {
            return None;
        }
        let label = format!(
            "{}: index={index}, value={value:.3}",
            self.name.as_deref().unwrap_or("polar bar")
        );
        Some(PlotHit {
            point: crate::PlotPoint::new(index as f64, distance as f64),
            screen: cursor,
            label,
        })
    }
}
