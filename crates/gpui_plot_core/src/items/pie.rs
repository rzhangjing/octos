//! 饼图和环形图。

use ecolor::Color32;
use emath::pos2;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 饼图 / 环形图。
pub struct Pie {
    values: Vec<f64>,
    inner_radius: f32,
    name: Option<String>,
    colors: Vec<Color32>,
    labels: Vec<String>,
}

impl Pie {
    /// 创建饼图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            inner_radius: 0.0,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            labels: Vec::new(),
        }
    }

    /// 设置内半径比例，0 为饼图，大于 0 为环形图。
    /// 输入：`self`、`inner_radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn inner_radius(mut self, inner_radius: f32) -> Self {
        self.inner_radius = inner_radius.clamp(0.0, 0.95);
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
    /// 输入：`self`、`colors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// 设置扇区标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }
}

impl PlotItem for Pie {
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
        let sum = self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .sum::<f64>();
        if sum <= 0.0 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        if radius <= 0.0 {
            return;
        }
        let inner = radius * self.inner_radius;
        let mut angle = -std::f32::consts::FRAC_PI_2;
        let mut visible = 0usize;
        for value in self.values.iter().copied() {
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let sweep = (value / sum) as f32 * std::f32::consts::TAU;
            let color = self
                .colors
                .get(visible % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            visible += 1;
            let steps = ((sweep / std::f32::consts::TAU) * 64.0).ceil().max(2.0) as usize;
            let mut points = Vec::with_capacity(steps * 2 + 2);
            for step in 0..=steps {
                let a = angle + sweep * step as f32 / steps as f32;
                points.push(pos2(
                    center.x + radius * a.cos(),
                    center.y + radius * a.sin(),
                ));
            }
            if inner > 0.0 {
                for step in (0..=steps).rev() {
                    let a = angle + sweep * step as f32 / steps as f32;
                    points.push(pos2(center.x + inner * a.cos(), center.y + inner * a.sin()));
                }
            } else {
                points.push(center);
            }
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(30, 30, 30))),
            });
            if let Some(label) = self.labels.get(visible - 1) {
                let middle = angle + sweep * 0.5;
                let label_radius = if inner > 0.0 {
                    (radius + inner) * 0.5
                } else {
                    radius * 0.62
                };
                shapes.push(PlotShape::Text {
                    position: pos2(
                        center.x + label_radius * middle.cos(),
                        center.y + label_radius * middle.sin(),
                    ),
                    text: label.clone(),
                    color: Color32::WHITE,
                    size: 11.0,
                    align: TextAlign::Center,
                });
            }
            angle += sweep;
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
        let sum = self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .sum::<f64>();
        if sum <= 0.0 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let inner = radius * self.inner_radius;
        let dx = cursor.x - center.x;
        let dy = cursor.y - center.y;
        let distance = dx.hypot(dy);
        if distance > radius || distance < inner {
            return None;
        }
        let start = -std::f32::consts::FRAC_PI_2;
        let mut angle = dx.atan2(dy) - start;
        angle = angle.rem_euclid(std::f32::consts::TAU);
        let mut sweep = 0.0_f32;
        let mut index = 0usize;
        for value in self.values.iter().copied() {
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let next = sweep + (value / sum) as f32 * std::f32::consts::TAU;
            if angle >= sweep && angle < next {
                let label = self
                    .labels
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("{:.3}", value));
                return Some(PlotHit {
                    point: crate::PlotPoint::new(angle as f64, distance as f64),
                    screen: cursor,
                    label,
                });
            }
            sweep = next;
            index += 1;
        }
        None
    }
}
