//! 三元图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 三元图折线 / 多边形。
pub struct Ternary {
    points: Vec<[f64; 3]>,
    name: Option<String>,
    color: Color32,
    closed: bool,
    show_line: bool,
    show_markers: bool,
    marker_radius: f32,
}

impl Ternary {
    /// 创建三元图；每个点为 [A, B, C]，自动归一化。
    /// 输入：`points`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(points: impl IntoIterator<Item = [f64; 3]>) -> Self {
        Self {
            points: points.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
            closed: true,
            show_line: true,
            show_markers: true,
            marker_radius: 2.5,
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
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 是否闭合折线。
    /// 输入：`self`、`closed`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn closed(mut self, closed: bool) -> Self {
        self.closed = closed;
        self
    }

    /// 是否绘制折线。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn line(mut self, show: bool) -> Self {
        self.show_line = show;
        self
    }

    /// 是否绘制数据点。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn markers(mut self, show: bool) -> Self {
        self.show_markers = show;
        self
    }

    /// 功能：投影（`project`）。
    /// 输入：`self`、`point`、`center`、`radius`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn project(&self, point: [f64; 3], center: emath::Pos2, radius: f32) -> Option<emath::Pos2> {
        let sum = point[0] + point[1] + point[2];
        if !sum.is_finite() || sum == 0.0 {
            return None;
        }
        let a = (point[0] / sum) as f32;
        let b = (point[1] / sum) as f32;
        let c = (point[2] / sum) as f32;
        let x = 0.866_025_4 * (c - b);
        let y = -a + 0.5 * (b + c);
        Some(emath::pos2(center.x + x * radius, center.y + y * radius))
    }
}

impl PlotItem for Ternary {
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
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let top = emath::pos2(center.x, center.y - radius);
        let left = emath::pos2(center.x - 0.866_025_4 * radius, center.y + 0.5 * radius);
        let right = emath::pos2(center.x + 0.866_025_4 * radius, center.y + 0.5 * radius);
        shapes.push(PlotShape::Polygon {
            points: vec![top, right, left],
            fill: None,
            stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(64, 64, 64))),
        });
        for fraction in [0.25_f32, 0.5, 0.75] {
            let inner_top = emath::pos2(
                top.x + (center.x - top.x) * fraction,
                top.y + (center.y - top.y) * fraction,
            );
            let inner_left = emath::pos2(
                left.x + (center.x - left.x) * fraction,
                left.y + (center.y - left.y) * fraction,
            );
            let inner_right = emath::pos2(
                right.x + (center.x - right.x) * fraction,
                right.y + (center.y - right.y) * fraction,
            );
            shapes.push(PlotShape::Polygon {
                points: vec![inner_top, inner_right, inner_left],
                fill: None,
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(48, 48, 48))),
            });
        }
        let mut points = self
            .points
            .iter()
            .filter_map(|point| self.project(*point, center, radius))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return;
        }
        if self.closed {
            points.push(points[0]);
        }
        if self.show_line {
            shapes.push(PlotShape::Line {
                points: points.clone(),
                stroke: PlotStroke::new(1.5, self.color),
            });
        }
        if self.show_markers {
            for point in &points[..points.len().saturating_sub(usize::from(self.closed))] {
                shapes.push(PlotShape::Circle {
                    center: *point,
                    radius: self.marker_radius,
                    fill: self.color,
                    stroke: None,
                });
            }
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
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.4;
        let mut best: Option<(f32, PlotHit)> = None;
        for point in &self.points {
            let Some(screen) = self.project(*point, center, span) else {
                continue;
            };
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = format!(
                "{}: A={:.3}, B={:.3}, C={:.3}",
                self.name.as_deref().unwrap_or("ternary"),
                point[0],
                point[1],
                point[2]
            );
            let hit = PlotHit {
                point: crate::PlotPoint::new(point[0], point[1]),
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
