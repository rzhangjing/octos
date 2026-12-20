//! Smith 圆图（简化网格）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// Smith 圆图；输入为电阻 / 电抗。
pub struct SmithChart {
    points: Vec<(f64, f64)>,
    name: Option<String>,
    color: Color32,
}

impl SmithChart {
    /// 创建 Smith 圆图。
    /// 输入：`points`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        Self {
            points: points.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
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

    /// 设置样本颜色。
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 功能：伽马（`gamma`）。
    /// 输入：`point`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn gamma(point: (f64, f64)) -> Option<(f64, f64)> {
        let (r, x) = point;
        if !(r.is_finite() && x.is_finite()) {
            return None;
        }
        let denominator = (r + 1.0) * (r + 1.0) + x * x;
        if denominator <= f64::EPSILON {
            return None;
        }
        Some(((r * r - 1.0 + x * x) / denominator, 2.0 * x / denominator))
    }
}

impl PlotItem for SmithChart {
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
        Some(PlotBounds::new(-1.05, 1.05, -1.05, 1.05))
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
        self.points
            .iter()
            .filter_map(|(resistance, reactance)| {
                let (gamma_r, gamma_i) = Self::gamma((*resistance, *reactance))?;
                let point = crate::PlotPoint::new(gamma_r, gamma_i);
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, *resistance, *reactance, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, resistance, reactance, point, screen)| PlotHit {
                point,
                screen,
                label: format!("R {resistance:.2}  X {reactance:.2}"),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let grid = Color32::from_rgb(90, 90, 100);
        let mut unit = Vec::new();
        for step in 0..=64 {
            let angle = step as f64 / 64.0 * std::f64::consts::TAU;
            unit.push(
                transform.position_from_point(crate::PlotPoint::new(angle.cos(), angle.sin())),
            );
        }
        shapes.push(PlotShape::Line {
            points: unit,
            stroke: PlotStroke::new(1.0, grid),
        });
        for resistance in [0.2_f64, 0.5, 1.0, 2.0, 5.0] {
            let center = resistance / (resistance + 1.0);
            let radius = 1.0 / (resistance + 1.0);
            let a = transform.position_from_point(crate::PlotPoint::new(center + radius, 0.0));
            let b = transform.position_from_point(crate::PlotPoint::new(center - radius, 0.0));
            shapes.push(PlotShape::Circle {
                center: transform.position_from_point(crate::PlotPoint::new(center, 0.0)),
                radius: ((a.x - b.x) * 0.5).abs(),
                fill: Color32::TRANSPARENT,
                stroke: Some(PlotStroke::new(0.7, grid)),
            });
        }
        for (r, x) in &self.points {
            let Some((gamma_r, gamma_i)) = Self::gamma((*r, *x)) else {
                continue;
            };
            shapes.push(PlotShape::Circle {
                center: transform.position_from_point(crate::PlotPoint::new(gamma_r, gamma_i)),
                radius: 4.0,
                fill: self.color,
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(240, 240, 240))),
            });
        }
    }
}
