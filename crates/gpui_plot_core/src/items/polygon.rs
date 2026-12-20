//! 多边形图元。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::PlotItem,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 多边形。
pub struct Polygon {
    points: Vec<PlotPoint>,
    name: Option<String>,
    fill: Option<Color32>,
    stroke: Option<PlotStroke>,
}

impl Polygon {
    /// 创建多边形。
    /// 输入：`points`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(points: impl IntoIterator<Item = PlotPoint>) -> Self {
        Self {
            points: points.into_iter().collect(),
            name: None,
            fill: Some(Color32::from_rgba_unmultiplied(79, 143, 247, 80)),
            stroke: Some(PlotStroke::new(1.5, Color32::from_rgb(79, 143, 247))),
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

    /// 设置填充。
    /// 输入：`self`、`fill`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn fill(mut self, fill: impl Into<Option<Color32>>) -> Self {
        self.fill = fill.into();
        self
    }

    /// 设置描边。
    /// 输入：`self`、`stroke`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn stroke(mut self, stroke: impl Into<Option<PlotStroke>>) -> Self {
        self.stroke = stroke.into();
        self
    }
}

impl PlotItem for Polygon {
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
        self.fill.or_else(|| self.stroke.map(|stroke| stroke.color))
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        let mut points = self.points.iter().copied();
        let first = points.next()?;
        let mut bounds = PlotBounds::from_points(first, first);
        for point in points {
            bounds.include(point);
        }
        Some(bounds)
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let points = self
            .points
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| transform.position_from_point(point))
            .collect::<Vec<_>>();
        if points.len() >= 3 {
            shapes.push(PlotShape::Polygon {
                points,
                fill: self.fill,
                stroke: self.stroke,
            });
        }
    }
}
