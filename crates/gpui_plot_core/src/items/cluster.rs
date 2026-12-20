//! 聚类图（Cluster Plot）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 聚类图；每个点属于一个组，组内绘制凸包。
pub struct ClusterPlot {
    points: Vec<crate::PlotPoint>,
    groups: Vec<usize>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl ClusterPlot {
    /// 创建聚类图。
    /// 输入：`points`、`groups`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(points: Vec<crate::PlotPoint>, groups: Vec<usize>) -> Self {
        Self {
            points,
            groups,
            labels: Vec::new(),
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

    /// 设置组标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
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

    /// 功能：分组数量（`group_count`）。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn group_count(&self) -> usize {
        self.groups
            .iter()
            .copied()
            .max()
            .map(|maximum| maximum + 1)
            .unwrap_or(0)
    }
}

impl PlotItem for ClusterPlot {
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
        let first = *self.points.first()?;
        let mut bounds = PlotBounds::from_points(first, first);
        for point in &self.points {
            bounds.include(*point);
        }
        Some(bounds)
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
            .zip(self.groups.iter())
            .filter_map(|(point, group)| {
                let screen = transform.position_from_point(*point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, *point, *group, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, point, group, screen)| PlotHit {
                point,
                screen,
                label: format!(
                    "group {} ({:.2}, {:.2})",
                    self.labels
                        .get(group)
                        .cloned()
                        .unwrap_or_else(|| group.to_string()),
                    point.x,
                    point.y
                ),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let group_count = self.group_count();
        for group in 0..group_count {
            let color = self
                .colors
                .get(group % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            let group_points = self
                .points
                .iter()
                .zip(self.groups.iter())
                .filter(|(_, value)| **value == group)
                .map(|(point, _)| *point)
                .collect::<Vec<_>>();
            if group_points.is_empty() {
                continue;
            }
            let hull = convex_hull(group_points.clone());
            if hull.len() >= 3 {
                let points = hull
                    .iter()
                    .map(|point| transform.position_from_point(*point))
                    .collect::<Vec<_>>();
                shapes.push(PlotShape::Polygon {
                    points,
                    fill: Some(Color32::from_rgba_unmultiplied(
                        color.to_array()[0],
                        color.to_array()[1],
                        color.to_array()[2],
                        45,
                    )),
                    stroke: Some(PlotStroke::new(1.0, color)),
                });
            }
            if let Some(label) = self.labels.get(group) {
                let mean = group_points
                    .iter()
                    .fold((0.0, 0.0), |sum, point| (sum.0 + point.x, sum.1 + point.y));
                let mean = crate::PlotPoint::new(
                    mean.0 / group_points.len() as f64,
                    mean.1 / group_points.len() as f64,
                );
                let position = transform.position_from_point(mean);
                shapes.push(PlotShape::Text {
                    position,
                    text: label.clone(),
                    color,
                    size: 11.0,
                    align: TextAlign::Center,
                });
            }
        }
        let group_count = group_count.max(1);
        for (point, group) in self.points.iter().zip(self.groups.iter()) {
            let color = self
                .colors
                .get(*group % self.colors.len().max(1) % group_count)
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Circle {
                center: transform.position_from_point(*point),
                radius: 3.5,
                fill: color,
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
            });
        }
    }
}

/// 功能：处理 convex_hull 相关逻辑（`convex_hull`）。
/// 输入：`points`。
/// 返回：返回 `Vec<crate::PlotPoint>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn convex_hull(mut points: Vec<crate::PlotPoint>) -> Vec<crate::PlotPoint> {
    points.sort_by(|a, b| {
        a.x.partial_cmp(&b.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
    });
    points.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    if points.len() <= 2 {
        return points;
    }
    let cross = |a: crate::PlotPoint, b: crate::PlotPoint, c: crate::PlotPoint| {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    };
    let mut lower: Vec<crate::PlotPoint> = Vec::new();
    for point in &points {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper: Vec<crate::PlotPoint> = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}
