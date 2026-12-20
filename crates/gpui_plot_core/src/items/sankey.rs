//! 桑基图（两层节点）。

use std::collections::BTreeMap;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, TextAlign},
    transform::PlotTransform,
};

/// 桑基图。
pub struct Sankey {
    flows: Vec<(usize, usize, f64)>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Sankey {
    /// 创建桑基图；flow 为 (source, target, value)。
    /// 输入：`flows`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(flows: impl IntoIterator<Item = (usize, usize, f64)>) -> Self {
        Self {
            flows: flows.into_iter().collect(),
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

    /// 设置节点标签。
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
}

impl PlotItem for Sankey {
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
        let total = self
            .flows
            .iter()
            .map(|(_, _, value)| value.max(0.0))
            .sum::<f64>();
        if total <= 0.0 {
            return None;
        }
        let rect = transform.rect();
        let margin = 8.0_f32;
        let top = rect.min.y + margin;
        let bottom = rect.max.y - margin;
        let height = (bottom - top).max(1.0);
        let left_x = rect.min.x + margin;
        let right_x = rect.max.x - margin;
        let node_width = (rect.width() * 0.06).clamp(6.0, 24.0);
        let mut sources = BTreeMap::<usize, f64>::new();
        let mut targets = BTreeMap::<usize, f64>::new();
        for (from, to, value) in &self.flows {
            if *value <= 0.0 {
                continue;
            }
            *sources.entry(*from).or_default() += *value;
            *targets.entry(*to).or_default() += *value;
        }
        let mut candidates = Vec::new();
        let mut source_y = top;
        for (node, flow) in &sources {
            let h = height * (*flow / total) as f32;
            let screen = emath::pos2(left_x + node_width * 0.5, source_y + h * 0.5);
            candidates.push((
                screen,
                crate::PlotPoint::new(*node as f64, *flow),
                format!(
                    "source {}: {:.2}",
                    self.labels
                        .get(*node)
                        .cloned()
                        .unwrap_or_else(|| node.to_string()),
                    flow
                ),
            ));
            source_y += h;
        }
        let mut target_y = top;
        for (node, flow) in &targets {
            let h = height * (*flow / total) as f32;
            let screen = emath::pos2(right_x - node_width * 0.5, target_y + h * 0.5);
            candidates.push((
                screen,
                crate::PlotPoint::new(*node as f64, *flow),
                format!(
                    "target {}: {:.2}",
                    self.labels
                        .get(*node)
                        .cloned()
                        .unwrap_or_else(|| node.to_string()),
                    flow
                ),
            ));
            target_y += h;
        }
        candidates
            .into_iter()
            .filter_map(|(screen, point, label)| {
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, point, screen, label))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, point, screen, label)| PlotHit {
                point,
                screen,
                label,
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let total = self
            .flows
            .iter()
            .map(|(_, _, value)| value.max(0.0))
            .sum::<f64>();
        if total <= 0.0 {
            return;
        }
        let rect = transform.rect();
        let margin = 8.0_f32;
        let top = rect.min.y + margin;
        let bottom = rect.max.y - margin;
        let height = (bottom - top).max(1.0);
        let left_x = rect.min.x + margin;
        let right_x = rect.max.x - margin;
        let node_width = (rect.width() * 0.06).clamp(6.0, 24.0);
        let mut sources = BTreeMap::<usize, f64>::new();
        let mut targets = BTreeMap::<usize, f64>::new();
        for (from, to, value) in &self.flows {
            if *value <= 0.0 {
                continue;
            }
            *sources.entry(*from).or_default() += *value;
            *targets.entry(*to).or_default() += *value;
        }
        let mut source_y = top;
        let mut source_pos = BTreeMap::new();
        for (node, flow) in &sources {
            let h = height * (*flow / total) as f32;
            source_pos.insert(*node, (source_y, h, *flow));
            shapes.push(PlotShape::Rect {
                rect: emath::Rect::from_min_size(
                    emath::pos2(left_x, source_y),
                    emath::vec2(node_width, h),
                ),
                radius: 0.0,
                fill: self
                    .colors
                    .get(*node % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247)),
                stroke: None,
            });
            let label = self
                .labels
                .get(*node)
                .cloned()
                .unwrap_or_else(|| format!("{node}"));
            shapes.push(PlotShape::Text {
                position: emath::pos2(left_x - 4.0, source_y + h * 0.5),
                text: label,
                color: Color32::from_rgb(220, 220, 220),
                size: 10.0,
                align: TextAlign::Right,
            });
            source_y += h;
        }
        let mut target_y = top;
        let mut target_pos = BTreeMap::new();
        for (node, flow) in &targets {
            let h = height * (*flow / total) as f32;
            target_pos.insert(*node, (target_y, h, *flow));
            shapes.push(PlotShape::Rect {
                rect: emath::Rect::from_min_size(
                    emath::pos2(right_x - node_width, target_y),
                    emath::vec2(node_width, h),
                ),
                radius: 0.0,
                fill: self
                    .colors
                    .get(*node % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247)),
                stroke: None,
            });
            let label = self
                .labels
                .get(*node)
                .cloned()
                .unwrap_or_else(|| format!("{node}"));
            shapes.push(PlotShape::Text {
                position: emath::pos2(right_x + 4.0, target_y + h * 0.5),
                text: label,
                color: Color32::from_rgb(220, 220, 220),
                size: 10.0,
                align: TextAlign::Left,
            });
            target_y += h;
        }
        let mut source_offsets = BTreeMap::<usize, f32>::new();
        let mut target_offsets = BTreeMap::<usize, f32>::new();
        for (from, to, value) in &self.flows {
            if *value <= 0.0 {
                continue;
            }
            let Some(&(sy, sh, sf)) = source_pos.get(from) else {
                continue;
            };
            let Some(&(ty, th, tf)) = target_pos.get(to) else {
                continue;
            };
            let source_offset = source_offsets.entry(*from).or_insert(0.0);
            let target_offset = target_offsets.entry(*to).or_insert(0.0);
            let source_h = sh * (*value / sf) as f32;
            let target_h = th * (*value / tf) as f32;
            let left_top = sy + *source_offset;
            let left_bottom = left_top + source_h;
            let right_top = ty + *target_offset;
            let right_bottom = right_top + target_h;
            *source_offset += source_h;
            *target_offset += target_h;
            let bend = (left_x + node_width + right_x - node_width) * 0.5;
            let points = vec![
                emath::pos2(left_x + node_width, left_top),
                emath::pos2(bend, left_top),
                emath::pos2(right_x - node_width, right_top),
                emath::pos2(right_x - node_width, right_bottom),
                emath::pos2(bend, left_bottom),
                emath::pos2(left_x + node_width, left_bottom),
            ];
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(
                    self.colors
                        .get(from % self.colors.len().max(1))
                        .copied()
                        .unwrap_or(Color32::from_rgb(79, 143, 247)),
                ),
                stroke: None,
            });
        }
    }
}
