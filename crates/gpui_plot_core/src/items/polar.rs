//! 极坐标折线图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 极坐标折线。
pub struct PolarLine {
    points: PlotPoints,
    name: Option<String>,
    color: Color32,
    show_line: bool,
    show_markers: bool,
    marker_radius: f32,
    filled: bool,
}

impl PolarLine {
    /// 创建极坐标折线；数据点 X 为角度（弧度），Y 为半径。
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
            show_line: true,
            show_markers: false,
            marker_radius: 3.0,
            filled: false,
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

    /// 是否绘制连接线。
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

    /// 设置数据点半径。
    /// 输入：`self`、`radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn marker_radius(mut self, radius: f32) -> Self {
        self.marker_radius = radius;
        self
    }

    /// 是否填充极坐标区域。
    /// 输入：`self`、`filled`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }
}

impl PlotItem for PolarLine {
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
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let data = self.points.resolve(range);
        let max_radius = data
            .iter()
            .map(|point| point.y.abs())
            .filter(|value| value.is_finite())
            .fold(0.0_f64, f64::max)
            .max(1e-9);
        let points = data
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| {
                let angle = point.x as f32;
                let r = (point.y / max_radius) as f32 * radius;
                emath::pos2(center.x + r * angle.cos(), center.y - r * angle.sin())
            })
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return;
        }
        for level in 1..=4 {
            let r = radius * level as f32 / 4.0;
            shapes.push(PlotShape::Circle {
                center,
                radius: r,
                fill: Color32::TRANSPARENT,
                stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(64, 64, 64))),
            });
        }
        for spoke in 0..6 {
            let angle = std::f32::consts::TAU * spoke as f32 / 6.0;
            shapes.push(PlotShape::Line {
                points: vec![
                    center,
                    emath::pos2(
                        center.x + radius * angle.cos(),
                        center.y - radius * angle.sin(),
                    ),
                ],
                stroke: PlotStroke::new(1.0, Color32::from_rgb(64, 64, 64)),
            });
        }
        if self.filled {
            let [r, g, b, _] = self.color.to_array();
            let mut area = vec![center];
            area.extend(points.iter().copied());
            shapes.push(PlotShape::Polygon {
                points: area,
                fill: Some(Color32::from_rgba_unmultiplied(r, g, b, 80)),
                stroke: None,
            });
        }
        if self.show_line {
            shapes.push(PlotShape::Line {
                points: points.clone(),
                stroke: PlotStroke::new(1.5, self.color),
            });
        }
        if self.show_markers {
            for point in points {
                shapes.push(PlotShape::Circle {
                    center: point,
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
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let data = self.points.resolve(range);
        let max_radius = data
            .iter()
            .map(|point| point.y.abs())
            .filter(|value| value.is_finite())
            .fold(0.0_f64, f64::max)
            .max(1e-9);
        let mut best: Option<(f32, PlotHit)> = None;
        for point in data {
            if !point.is_finite() {
                continue;
            }
            let angle = point.x as f32;
            let r = (point.y / max_radius) as f32 * span;
            let screen = emath::pos2(center.x + r * angle.cos(), center.y - r * angle.sin());
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = format!(
                "{}: theta={:.3}, r={:.3}",
                self.name.as_deref().unwrap_or("polar"),
                point.x,
                point.y
            );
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
        best.map(|(_, hit)| hit)
    }
}
