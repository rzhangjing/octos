//! Bullet 图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 垂直 Bullet 图。
pub struct Bullet {
    value: f64,
    target: f64,
    ranges: Vec<f64>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Bullet {
    /// 创建 Bullet 图。
    /// 输入：`value`、`target`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(value: f64, target: f64) -> Self {
        Self {
            value,
            target,
            ranges: vec![
                value.max(target) * 0.7,
                value.max(target) * 0.9,
                value.max(target) * 1.1,
            ],
            name: None,
            colors: vec![
                Color32::from_rgb(45, 45, 45),
                Color32::from_rgb(65, 65, 65),
                Color32::from_rgb(90, 90, 90),
            ],
        }
    }

    /// 设置区间阈值。
    /// 输入：`self`、`ranges`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn ranges(mut self, ranges: impl IntoIterator<Item = f64>) -> Self {
        self.ranges = ranges.into_iter().collect();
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
}

impl PlotItem for Bullet {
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
        Some(Color32::from_rgb(79, 143, 247))
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        let max = self
            .ranges
            .iter()
            .copied()
            .fold(self.value.max(self.target), f64::max);
        Some(PlotBounds::new(-0.5, 0.5, 0.0, max.max(1e-6)))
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
        let point = crate::PlotPoint::new(0.0, self.value);
        let screen = transform.position_from_point(point);
        (cursor.distance(screen) <= radius).then_some(PlotHit {
            point,
            screen,
            label: format!("value {:.2}  target {:.2}", self.value, self.target),
        })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let mut previous = 0.0_f64;
        for (index, limit) in self.ranges.iter().copied().enumerate() {
            let color = self
                .colors
                .get(index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(65, 65, 65));
            let a = transform.position_from_point(crate::PlotPoint::new(-0.35, previous));
            let b = transform.position_from_point(crate::PlotPoint::new(0.35, limit));
            let rect = Rect::from_min_max(
                pos2(a.x.min(b.x), a.y.min(b.y)),
                pos2(a.x.max(b.x), a.y.max(b.y)),
            );
            shapes.push(PlotShape::Rect {
                rect,
                radius: 0.0,
                fill: color,
                stroke: None,
            });
            previous = limit;
        }
        let a = transform.position_from_point(crate::PlotPoint::new(-0.18, 0.0));
        let b = transform.position_from_point(crate::PlotPoint::new(0.18, self.value));
        shapes.push(PlotShape::Rect {
            rect: Rect::from_min_max(
                pos2(a.x.min(b.x), a.y.min(b.y)),
                pos2(a.x.max(b.x), a.y.max(b.y)),
            ),
            radius: 0.0,
            fill: Color32::from_rgb(79, 143, 247),
            stroke: None,
        });
        let y = transform.screen_y(self.target);
        shapes.push(PlotShape::Line {
            points: vec![
                pos2(transform.screen_x(-0.5), y),
                pos2(transform.screen_x(0.5), y),
            ],
            stroke: PlotStroke::new(2.0, Color32::from_rgb(255, 255, 255)),
        });
    }
}
