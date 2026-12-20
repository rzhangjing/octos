//! 矩形树图（Treemap）。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, TextAlign},
    transform::PlotTransform,
};

/// 矩形树图。
pub struct Treemap {
    values: Vec<f64>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Treemap {
    /// 创建矩形树图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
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

    /// 设置标签。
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

impl PlotItem for Treemap {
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
        Some(PlotBounds::new(0.0, 1.0, 0.0, 1.0))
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
        let positive = self
            .values
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                (value.is_finite() && *value > 0.0).then_some((index, *value))
            })
            .collect::<Vec<_>>();
        if positive.is_empty() {
            return None;
        }
        let total = positive.iter().map(|(_, value)| *value).sum::<f64>();
        if total <= 0.0 {
            return None;
        }
        let mut output = Vec::new();
        layout(
            &positive.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            &self.values,
            0.0,
            0.0,
            1.0,
            1.0,
            &mut output,
        );
        output
            .into_iter()
            .filter_map(|(rect, index)| {
                let point = crate::PlotPoint::new(rect.center().x as f64, rect.center().y as f64);
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, index, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, index, point, screen)| PlotHit {
                point,
                screen,
                label: format!(
                    "{}: {:.2}",
                    self.labels
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| format!("item {}", index + 1)),
                    self.values[index]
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
        let positive = self
            .values
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                (value.is_finite() && *value > 0.0).then_some((index, *value))
            })
            .collect::<Vec<_>>();
        if positive.is_empty() {
            return;
        }
        let total = positive.iter().map(|(_, value)| *value).sum::<f64>();
        if total <= 0.0 {
            return;
        }
        let mut output = Vec::new();
        layout(
            &positive.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            &self.values,
            0.0,
            0.0,
            1.0,
            1.0,
            &mut output,
        );
        for (rect, index) in output {
            let a = transform
                .position_from_point(crate::PlotPoint::new(rect.min.x as f64, rect.min.y as f64));
            let b = transform
                .position_from_point(crate::PlotPoint::new(rect.max.x as f64, rect.max.y as f64));
            let screen = Rect::from_min_max(
                pos2(a.x.min(b.x), a.y.min(b.y)),
                pos2(a.x.max(b.x), a.y.max(b.y)),
            );
            let color = self
                .colors
                .get(index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Rect {
                rect: screen,
                radius: 0.0,
                fill: color,
                stroke: Some(crate::shape::PlotStroke::new(
                    1.0,
                    Color32::from_rgb(30, 30, 30),
                )),
            });
            if screen.width() > 40.0 && screen.height() > 18.0 {
                let label = self
                    .labels
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("{:.2}", self.values[index]));
                shapes.push(PlotShape::Text {
                    position: screen.center(),
                    text: label,
                    color: Color32::from_rgb(245, 245, 245),
                    size: 11.0,
                    align: TextAlign::Center,
                });
            }
        }
    }
}

/// 功能：布局（`layout`）。
/// 输入：`indices`、`values`、`min_x`、`min_y`、`max_x`、`max_y`、`output`。
/// 返回：无返回值。
/// 行为：根据当前尺寸和配置计算布局。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn layout(
    indices: &[usize],
    values: &[f64],
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    output: &mut Vec<(Rect, usize)>,
) {
    if indices.is_empty() || max_x <= min_x || max_y <= min_y {
        return;
    }
    if indices.len() == 1 {
        output.push((
            Rect::from_min_max(
                pos2(min_x as f32, min_y as f32),
                pos2(max_x as f32, max_y as f32),
            ),
            indices[0],
        ));
        return;
    }
    let total = indices
        .iter()
        .map(|index| values.get(*index).copied().unwrap_or(0.0).max(0.0))
        .sum::<f64>();
    if total <= 0.0 {
        return;
    }
    let mut accumulated = 0.0;
    let mut split = 1;
    for (position, index) in indices.iter().enumerate().skip(1) {
        accumulated += values
            .get(indices[position - 1])
            .copied()
            .unwrap_or(0.0)
            .max(0.0);
        if accumulated >= total * 0.5 {
            split = position;
            break;
        }
        if position + 1 == indices.len() {
            split = position;
        }
        let _ = index;
    }
    let left_total = indices[..split]
        .iter()
        .map(|index| values.get(*index).copied().unwrap_or(0.0).max(0.0))
        .sum::<f64>();
    let fraction = (left_total / total).clamp(0.0, 1.0);
    if max_x - min_x >= max_y - min_y {
        let split_x = min_x + (max_x - min_x) * fraction;
        layout(
            indices[..split].as_ref(),
            values,
            min_x,
            min_y,
            split_x,
            max_y,
            output,
        );
        layout(
            indices[split..].as_ref(),
            values,
            split_x,
            min_y,
            max_x,
            max_y,
            output,
        );
    } else {
        let split_y = min_y + (max_y - min_y) * fraction;
        layout(
            indices[..split].as_ref(),
            values,
            min_x,
            min_y,
            max_x,
            split_y,
            output,
        );
        layout(
            indices[split..].as_ref(),
            values,
            min_x,
            split_y,
            max_x,
            max_y,
            output,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use emath::{Rect, pos2, vec2};

    /// 功能：验证 `treemap_draws_multiple_cells` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn treemap_draws_multiple_cells() {
        let treemap = Treemap::new([40.0, 30.0, 20.0, 10.0, 6.0, 4.0]);
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 1.0, 0.0, 1.0),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)),
        );
        let mut shapes = Vec::new();
        treemap.shapes(&transform, &mut shapes);
        let cells = shapes
            .iter()
            .filter(|shape| matches!(shape, PlotShape::Rect { .. }))
            .count();
        for shape in &shapes {
            if let PlotShape::Rect { rect, .. } = shape {
                println!("{rect:?}");
            }
        }
        assert_eq!(cells, 6);
    }
}
