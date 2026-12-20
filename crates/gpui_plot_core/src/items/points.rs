//! 散点图元。

use std::sync::Arc;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 散点。
pub struct Points {
    points: PlotPoints,
    name: Option<String>,
    color: Color32,
    radius: f32,
    sizes: Option<Arc<[f32]>>,
    error_y: Option<Arc<[f64]>>,
    error_x: Option<Arc<[f64]>>,
    colors: Option<Arc<[Color32]>>,
}

impl Points {
    /// 创建散点。
    /// 输入：`points`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
            radius: 3.0,
            sizes: None,
            error_y: None,
            error_x: None,
            colors: None,
        }
    }

    /// 设置图例名称。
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

    /// 设置点半径。
    /// 输入：`self`、`radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// 为每个点设置独立半径，用于 Bubble 图。
    /// 输入：`self`、`sizes`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn sizes(mut self, sizes: impl Into<Arc<[f32]>>) -> Self {
        self.sizes = Some(sizes.into());
        self
    }

    /// 为每个点设置 Y 误差。
    /// 输入：`self`、`errors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_y(mut self, errors: impl Into<Arc<[f64]>>) -> Self {
        self.error_y = Some(errors.into());
        self
    }

    /// 为每个点设置 X 误差。
    /// 输入：`self`、`errors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_x(mut self, errors: impl Into<Arc<[f64]>>) -> Self {
        self.error_x = Some(errors.into());
        self
    }

    /// 为每个点设置独立颜色。
    /// 输入：`self`、`colors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, colors: impl Into<Arc<[Color32]>>) -> Self {
        self.colors = Some(colors.into());
        self
    }
}

impl PlotItem for Points {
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
        self.points.bounds()
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        for (index, point) in self.points.resolve(range).into_iter().enumerate() {
            if !point.is_finite() {
                continue;
            }
            let center = transform.position_from_point(point);
            let color = self
                .colors
                .as_ref()
                .and_then(|colors| colors.get(index))
                .copied()
                .unwrap_or(self.color);
            let radius = self
                .sizes
                .as_ref()
                .and_then(|sizes| sizes.get(index))
                .copied()
                .unwrap_or(self.radius);
            if let Some(error) = self
                .error_y
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite())
            {
                let top =
                    transform.position_from_point(crate::PlotPoint::new(point.x, point.y + error));
                let bottom =
                    transform.position_from_point(crate::PlotPoint::new(point.x, point.y - error));
                shapes.push(PlotShape::Line {
                    points: vec![top, bottom],
                    stroke: PlotStroke::new(1.0, color),
                });
                let cap = 3.0;
                shapes.push(PlotShape::Line {
                    points: vec![
                        emath::pos2(top.x - cap, top.y),
                        emath::pos2(top.x + cap, top.y),
                    ],
                    stroke: PlotStroke::new(1.0, color),
                });
                shapes.push(PlotShape::Line {
                    points: vec![
                        emath::pos2(bottom.x - cap, bottom.y),
                        emath::pos2(bottom.x + cap, bottom.y),
                    ],
                    stroke: PlotStroke::new(1.0, color),
                });
            }
            if let Some(error) = self
                .error_x
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite())
            {
                let left =
                    transform.position_from_point(crate::PlotPoint::new(point.x - error, point.y));
                let right =
                    transform.position_from_point(crate::PlotPoint::new(point.x + error, point.y));
                shapes.push(PlotShape::Line {
                    points: vec![left, right],
                    stroke: PlotStroke::new(1.0, color),
                });
                let cap = 3.0;
                shapes.push(PlotShape::Line {
                    points: vec![
                        emath::pos2(left.x, left.y - cap),
                        emath::pos2(left.x, left.y + cap),
                    ],
                    stroke: PlotStroke::new(1.0, color),
                });
                shapes.push(PlotShape::Line {
                    points: vec![
                        emath::pos2(right.x, right.y - cap),
                        emath::pos2(right.x, right.y + cap),
                    ],
                    stroke: PlotStroke::new(1.0, color),
                });
            }
            shapes.push(PlotShape::Circle {
                center,
                radius,
                fill: color,
                stroke: None::<PlotStroke>,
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
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let mut best: Option<(f32, PlotHit)> = None;
        for point in self.points.resolve(range) {
            if !point.is_finite() {
                continue;
            }
            let screen = transform.position_from_point(point);
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance <= radius {
                let label = match self.name.as_deref() {
                    Some(name) => format!("{name}: x={:.3}, y={:.3}", point.x, point.y),
                    None => format!("x={:.3}, y={:.3}", point.x, point.y),
                };
                let hit = PlotHit {
                    point,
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
        }
        best.map(|(_, hit)| hit)
    }
}
