//! 边缘刻度图 / Rug。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// Rug 所在边。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RugAxis {
    /// 底部。
    #[default]
    Bottom,
    /// 顶部。
    Top,
    /// 左侧。
    Left,
    /// 右侧。
    Right,
}

/// 边缘刻度图。
pub struct Rug {
    values: Vec<f64>,
    axis: RugAxis,
    length: f32,
    offset: f32,
    color: Color32,
    name: Option<String>,
}

impl Rug {
    /// 创建 Rug 图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            axis: RugAxis::Bottom,
            length: 8.0,
            offset: 0.0,
            color: Color32::from_rgb(79, 143, 247),
            name: None,
        }
    }

    /// 设置所在边。
    /// 输入：`self`、`axis`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn axis(mut self, axis: RugAxis) -> Self {
        self.axis = axis;
        self
    }

    /// 设置刻度长度。
    /// 输入：`self`、`length`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// 设置从边缘向内的偏移。
    /// 输入：`self`、`offset`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset.max(0.0);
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
}

impl PlotItem for Rug {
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
        None
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.base_rect();
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            let (a, b) = match self.axis {
                RugAxis::Bottom => {
                    let x = transform.screen_x(value);
                    let edge = rect.max.y - self.offset;
                    (emath::pos2(x, edge), emath::pos2(x, edge - self.length))
                }
                RugAxis::Top => {
                    let x = transform.screen_x(value);
                    let edge = rect.min.y + self.offset;
                    (emath::pos2(x, edge), emath::pos2(x, edge + self.length))
                }
                RugAxis::Left => {
                    let y = transform.screen_y(value);
                    let edge = rect.min.x + self.offset;
                    (emath::pos2(edge, y), emath::pos2(edge + self.length, y))
                }
                RugAxis::Right => {
                    let y = transform.screen_y(value);
                    let edge = rect.max.x - self.offset;
                    (emath::pos2(edge, y), emath::pos2(edge - self.length, y))
                }
            };
            shapes.push(PlotShape::Line {
                points: vec![a, b],
                stroke: PlotStroke::new(1.0, self.color),
            });
        }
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
        let rect = transform.base_rect();
        let mut best: Option<(f32, PlotHit)> = None;
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            let screen = match self.axis {
                RugAxis::Bottom => emath::pos2(transform.screen_x(value), rect.max.y - self.offset),
                RugAxis::Top => emath::pos2(transform.screen_x(value), rect.min.y + self.offset),
                RugAxis::Left => emath::pos2(rect.min.x + self.offset, transform.screen_y(value)),
                RugAxis::Right => emath::pos2(rect.max.x - self.offset, transform.screen_y(value)),
            };
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = format!("{}: {value:.3}", self.name.as_deref().unwrap_or("rug"));
            let hit = PlotHit {
                point: crate::PlotPoint::new(value, value),
                screen,
                label,
            };
            if best
                .as_ref()
                .is_none_or(|(best_distance, _)| distance < *best_distance)
            {
                best = Some((distance, hit));
            }
        }
        best.map(|(_, hit)| hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::PlotShape;
    use crate::{bounds::PlotBounds, item::PlotItem, transform::PlotTransform};
    use emath::{Rect, pos2};

    /// 功能：验证 `offset_moves_ticks_and_hit_targets` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn offset_moves_ticks_and_hit_targets() {
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 10.0, 0.0, 10.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 80.0)),
        );
        let rug = Rug::new([5.0])
            .axis(RugAxis::Bottom)
            .offset(10.0)
            .length(8.0);
        let mut shapes = Vec::new();
        rug.shapes(&transform, &mut shapes);
        match &shapes[0] {
            PlotShape::Line { points, .. } => {
                assert_eq!(points[0].y, 70.0);
                assert_eq!(points[1].y, 62.0);
            }
            _ => panic!("expected rug line shape"),
        }
        let hit = rug
            .find_closest(pos2(transform.screen_x(5.0), 70.0), &transform, 2.0)
            .unwrap();
        assert!(hit.label.contains("5.000"));
        assert!(
            rug.find_closest(pos2(transform.screen_x(5.0), 80.0), &transform, 2.0)
                .is_none()
        );
    }
}
