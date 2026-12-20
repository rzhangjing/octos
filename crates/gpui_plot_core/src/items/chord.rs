//! 弦图（圆形节点 + 弯曲连线）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 弦图。
pub struct Chord {
    labels: Vec<String>,
    flows: Vec<(usize, usize, f64)>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Chord {
    /// 创建弦图。
    /// 输入：`labels`、`flows`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(
        labels: impl IntoIterator<Item = String>,
        flows: impl IntoIterator<Item = (usize, usize, f64)>,
    ) -> Self {
        Self {
            labels: labels.into_iter().collect(),
            flows: flows.into_iter().collect(),
            name: None,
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
}

impl PlotItem for Chord {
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
        let count = self.labels.len();
        if count == 0 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let orbit = rect.width().min(rect.height()) * 0.36;
        let mut totals = vec![0.0_f64; count];
        for (from, to, value) in &self.flows {
            if *from < count && *to < count && *from != *to && *value > 0.0 {
                totals[*from] += *value;
                totals[*to] += *value;
            }
        }
        (0..count)
            .filter_map(|index| {
                let angle = index as f32 / count as f32 * std::f32::consts::TAU;
                let screen = emath::pos2(
                    center.x + orbit * angle.cos(),
                    center.y - orbit * angle.sin(),
                );
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, index, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, index, screen)| PlotHit {
                point: crate::PlotPoint::new(index as f64, totals[index]),
                screen,
                label: format!("{}: {}", self.labels[index], totals[index]),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let count = self.labels.len();
        if count == 0 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.36;
        let position = |index: usize| {
            let angle = index as f32 / count as f32 * std::f32::consts::TAU;
            emath::pos2(
                center.x + radius * angle.cos(),
                center.y - radius * angle.sin(),
            )
        };
        for (from, to, value) in &self.flows {
            if *from >= count || *to >= count || *from == *to || *value <= 0.0 {
                continue;
            }
            let a = position(*from);
            let b = position(*to);
            let control = center;
            let mut points = Vec::new();
            for step in 0..=24 {
                let t = step as f32 / 24.0;
                let one_minus = 1.0 - t;
                let x = one_minus * one_minus * a.x + 2.0 * one_minus * t * control.x + t * t * b.x;
                let y = one_minus * one_minus * a.y + 2.0 * one_minus * t * control.y + t * t * b.y;
                points.push(emath::pos2(x, y));
            }
            let color = self
                .colors
                .get(*from % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Line {
                points,
                stroke: PlotStroke::new((*value as f32 * 0.5).clamp(0.5, 4.0), color),
            });
        }
        for (index, label) in self.labels.iter().enumerate() {
            let p = position(index);
            shapes.push(PlotShape::Circle {
                center: p,
                radius: 5.0,
                fill: self
                    .colors
                    .get(index % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247)),
                stroke: Some(PlotStroke::new(0.8, Color32::from_rgb(235, 235, 235))),
            });
            shapes.push(PlotShape::Text {
                position: emath::pos2(p.x, p.y - 11.0),
                text: label.clone(),
                color: Color32::from_rgb(225, 225, 225),
                size: 10.0,
                align: TextAlign::Center,
            });
        }
    }
}
