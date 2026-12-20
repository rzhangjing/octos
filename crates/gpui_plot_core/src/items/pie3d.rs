//! 3D 饼图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 3D 饼图。
pub struct Pie3D {
    values: Vec<f64>,
    name: Option<String>,
    colors: Vec<Color32>,
    depth: f32,
    inner_radius: f32,
}

impl Pie3D {
    /// 创建 3D 饼图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            depth: 0.3,
            inner_radius: 0.0,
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

    /// 设置厚度。
    /// 输入：`self`、`depth`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn depth(mut self, depth: f32) -> Self {
        self.depth = depth.clamp(0.0, 1.0);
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

    /// 功能：总计（`total`）。
    /// 输入：`self`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn total(&self) -> f64 {
        self.values
            .iter()
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .sum()
    }
}

impl PlotItem for Pie3D {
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

    /// 功能：查找最近（`find_closest`）。
    /// 输入：`self`、`cursor`、`transform`、`radius`。
    /// 返回：返回可选值。
    /// 行为：在候选集合中查找匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let total = self.total();
        if total <= 0.0 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let outer = rect.width().min(rect.height()) * 0.38;
        let top_y = center.y - outer * self.depth * 0.5;
        let inner = outer * self.inner_radius;
        let middle = (outer + inner) * 0.5;
        let mut angle = -std::f32::consts::FRAC_PI_2;
        for (index, value) in self.values.iter().copied().enumerate() {
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let sweep = std::f32::consts::TAU * (value / total) as f32;
            let mid = angle + sweep * 0.5;
            angle += sweep;
            let screen = emath::pos2(center.x + middle * mid.cos(), top_y + middle * mid.sin());
            let distance = cursor.distance(screen);
            if distance <= radius {
                return Some(PlotHit {
                    point: crate::PlotPoint::new(
                        (mid as f64).cos() * (value / total),
                        (mid as f64).sin() * (value / total),
                    ),
                    screen,
                    label: format!("slice {}: {:.2}", index + 1, value),
                });
            }
        }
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
        let radius = rect.width().min(rect.height()) * 0.38;
        let total = self.total();
        if total <= 0.0 || radius <= 0.0 {
            return;
        }
        let top_y = center.y - radius * self.depth * 0.5;
        let bottom_y = center.y + radius * self.depth * 0.5;
        let inner = radius * self.inner_radius;
        let mut angle = -std::f32::consts::FRAC_PI_2;
        for (index, value) in self.values.iter().copied().enumerate() {
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let sweep = std::f32::consts::TAU * (value / total) as f32;
            let end = angle + sweep;
            let color = self
                .colors
                .get(index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            let segments = 24usize;
            let mut side = Vec::with_capacity(segments * 2);
            for segment in 0..=segments {
                let a = angle + (end - angle) * segment as f32 / segments as f32;
                side.push(emath::pos2(
                    center.x + radius * a.cos(),
                    top_y + radius * a.sin(),
                ));
            }
            for segment in (0..=segments).rev() {
                let a = angle + (end - angle) * segment as f32 / segments as f32;
                side.push(emath::pos2(
                    center.x + radius * a.cos(),
                    bottom_y + radius * a.sin(),
                ));
            }
            shapes.push(PlotShape::Polygon {
                points: side,
                fill: Some(Color32::from_rgb(
                    color.r().saturating_sub(40),
                    color.g().saturating_sub(40),
                    color.b().saturating_sub(40),
                )),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
            });
            if inner > 0.0 {
                let mut inner_side = Vec::with_capacity(segments * 2);
                for segment in 0..=segments {
                    let a = angle + (end - angle) * segment as f32 / segments as f32;
                    inner_side.push(emath::pos2(
                        center.x + inner * a.cos(),
                        top_y + inner * a.sin(),
                    ));
                }
                for segment in (0..=segments).rev() {
                    let a = angle + (end - angle) * segment as f32 / segments as f32;
                    inner_side.push(emath::pos2(
                        center.x + inner * a.cos(),
                        bottom_y + inner * a.sin(),
                    ));
                }
                shapes.push(PlotShape::Polygon {
                    points: inner_side,
                    fill: Some(Color32::from_rgb(
                        color.r().saturating_sub(60),
                        color.g().saturating_sub(60),
                        color.b().saturating_sub(60),
                    )),
                    stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
                });
            }

            let mut top = Vec::with_capacity(segments + 2);
            if inner <= 0.0 {
                top.push(emath::pos2(center.x, top_y));
            }
            for segment in 0..=segments {
                let a = angle + (end - angle) * segment as f32 / segments as f32;
                top.push(emath::pos2(
                    center.x + radius * a.cos(),
                    top_y + radius * a.sin(),
                ));
            }
            if inner > 0.0 {
                for segment in (0..=segments).rev() {
                    let a = angle + (end - angle) * segment as f32 / segments as f32;
                    top.push(emath::pos2(
                        center.x + inner * a.cos(),
                        top_y + inner * a.sin(),
                    ));
                }
            }
            shapes.push(PlotShape::Polygon {
                points: top,
                fill: Some(color),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
            });
            angle = end;
        }
    }
}
