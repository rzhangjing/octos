//! 冲积图（Alluvial Diagram）。

use std::collections::BTreeMap;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 冲积图；stages 的每一项是一列阶段标签。
pub struct Alluvial {
    stages: Vec<Vec<String>>,
    values: Vec<f64>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Alluvial {
    /// 创建冲积图。
    /// 输入：`stages`、`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(stages: Vec<Vec<String>>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            stages,
            values: values.into_iter().collect(),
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

    /// 功能：总计（`total`）。
    /// 输入：`self`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn total(&self) -> f64 {
        self.values
            .iter()
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .sum()
    }
}

struct NodeLayout {
    y: f32,
    height: f32,
    total: f64,
}

impl PlotItem for Alluvial {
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
        let total = self.total();
        if total <= 0.0 || self.stages.is_empty() {
            return None;
        }
        let count = self
            .values
            .len()
            .min(self.stages.iter().map(Vec::len).min().unwrap_or(0));
        if count == 0 {
            return None;
        }
        let rect = transform.rect();
        let margin = 12.0_f32;
        let top = rect.min.y + margin;
        let height = (rect.max.y - rect.min.y - margin * 2.0).max(1.0);
        let stage_count = self.stages.len();
        let left = rect.min.x + margin + 4.0;
        let right = rect.max.x - margin - 4.0;
        let stage_x = |stage: usize| {
            if stage_count <= 1 {
                (left + right) * 0.5
            } else {
                left + (right - left) * stage as f32 / (stage_count - 1) as f32
            }
        };
        let mut candidates = Vec::new();
        for (stage, _) in self.stages.iter().enumerate() {
            let mut totals = BTreeMap::<String, f64>::new();
            for row in 0..count {
                let label = self.stages[stage].get(row).cloned().unwrap_or_default();
                *totals.entry(label).or_default() += self.values[row].max(0.0);
            }
            let mut y = top;
            for (label, flow) in totals {
                let node_height = height * (flow / total) as f32;
                let screen = emath::pos2(stage_x(stage), y + node_height * 0.5);
                candidates.push((
                    screen,
                    flow,
                    format!("stage {}: {} ({:.2})", stage + 1, label, flow),
                ));
                y += node_height;
            }
        }
        candidates
            .into_iter()
            .filter_map(|(screen, flow, label)| {
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, flow, label, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, flow, label, screen)| PlotHit {
                point: crate::PlotPoint::new(flow, 0.0),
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
        let total = self.total();
        if total <= 0.0 || self.stages.is_empty() {
            return;
        }
        let count = self
            .values
            .len()
            .min(self.stages.iter().map(Vec::len).min().unwrap_or(0));
        if count == 0 {
            return;
        }
        let rect = transform.rect();
        let margin = 12.0_f32;
        let top = rect.min.y + margin;
        let height = (rect.max.y - rect.min.y - margin * 2.0).max(1.0);
        let stage_count = self.stages.len();
        let node_width = (rect.width() * 0.08).clamp(10.0, 30.0);
        let left = rect.min.x + margin + 4.0;
        let right = rect.max.x - margin - 4.0;
        let stage_x = |stage: usize| {
            if stage_count <= 1 {
                (left + right) * 0.5
            } else {
                left + (right - left) * stage as f32 / (stage_count - 1) as f32
            }
        };
        let mut layouts: Vec<BTreeMap<String, NodeLayout>> = Vec::new();
        for stage in 0..stage_count {
            let mut totals = BTreeMap::<String, f64>::new();
            for row in 0..count {
                let label = self.stages[stage].get(row).cloned().unwrap_or_default();
                let value = self.values[row].max(0.0);
                *totals.entry(label).or_default() += value;
            }
            let mut y = top;
            let mut nodes = BTreeMap::new();
            for (label, flow) in totals {
                let node_height = height * (flow / total) as f32;
                nodes.insert(
                    label,
                    NodeLayout {
                        y,
                        height: node_height,
                        total: flow,
                    },
                );
                y += node_height;
            }
            layouts.push(nodes);
        }
        for stage in 0..stage_count.saturating_sub(1) {
            let mut source_offsets = BTreeMap::<String, f32>::new();
            let mut target_offsets = BTreeMap::<String, f32>::new();
            let mut flows = BTreeMap::<(String, String), f64>::new();
            for row in 0..count {
                let from = self.stages[stage].get(row).cloned().unwrap_or_default();
                let to = self.stages[stage + 1].get(row).cloned().unwrap_or_default();
                *flows.entry((from, to)).or_default() += self.values[row].max(0.0);
            }
            for ((from, to), value) in flows {
                let Some(source) = layouts[stage].get(&from) else {
                    continue;
                };
                let Some(target) = layouts[stage + 1].get(&to) else {
                    continue;
                };
                let source_used = source_offsets.entry(from.clone()).or_insert(0.0);
                let target_used = target_offsets.entry(to.clone()).or_insert(0.0);
                let source_height = source.height * (value / source.total.max(f64::EPSILON)) as f32;
                let target_height = target.height * (value / target.total.max(f64::EPSILON)) as f32;
                let x0 = stage_x(stage) + node_width * 0.5;
                let x1 = stage_x(stage + 1) - node_width * 0.5;
                let y0 = source.y + *source_used;
                let y1 = target.y + *target_used;
                *source_used += source_height;
                *target_used += target_height;
                let middle = (x0 + x1) * 0.5;
                let points = vec![
                    emath::pos2(x0, y0),
                    emath::pos2(middle, y0),
                    emath::pos2(middle, y1),
                    emath::pos2(x1, y1),
                    emath::pos2(x1, y1 + target_height),
                    emath::pos2(middle, y1 + target_height),
                    emath::pos2(middle, y0 + source_height),
                    emath::pos2(x0, y0 + source_height),
                ];
                shapes.push(PlotShape::Polygon {
                    points,
                    fill: Some(Color32::from_rgba_unmultiplied(
                        self.colors[stage % self.colors.len().max(1)].to_array()[0],
                        self.colors[stage % self.colors.len().max(1)].to_array()[1],
                        self.colors[stage % self.colors.len().max(1)].to_array()[2],
                        100,
                    )),
                    stroke: None,
                });
            }
        }
        for (stage, nodes) in layouts.iter().enumerate() {
            let x = stage_x(stage);
            for (label, node) in nodes {
                shapes.push(PlotShape::Rect {
                    rect: emath::Rect::from_min_size(
                        emath::pos2(x - node_width * 0.5, node.y),
                        emath::vec2(node_width, node.height),
                    ),
                    radius: 0.0,
                    fill: self.colors[stage % self.colors.len().max(1)],
                    stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(40, 40, 40))),
                });
                shapes.push(PlotShape::Text {
                    position: emath::pos2(x, node.y - 3.0),
                    text: label.clone(),
                    color: Color32::from_rgb(225, 225, 225),
                    size: 9.0,
                    align: TextAlign::Center,
                });
            }
        }
    }
}
