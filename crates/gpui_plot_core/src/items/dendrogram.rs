//! 树状图（Dendrogram）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 树状图；每个 merge 为 (left, right, height)，叶节点索引从 0 开始。
pub struct Dendrogram {
    merges: Vec<(usize, usize, f64)>,
    labels: Vec<String>,
    name: Option<String>,
}

impl Dendrogram {
    /// 创建树状图。
    /// 输入：`merges`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(merges: impl IntoIterator<Item = (usize, usize, f64)>) -> Self {
        Self {
            merges: merges.into_iter().collect(),
            labels: Vec::new(),
            name: None,
        }
    }

    /// 设置叶节点标签。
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

    /// 功能：叶数量（`leaf_count`）。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn leaf_count(&self) -> usize {
        self.merges.len() + 1
    }
}

impl PlotItem for Dendrogram {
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
        Some(Color32::from_rgb(79, 143, 247))
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        if self.merges.is_empty() {
            return None;
        }
        let leaves = self.leaf_count();
        let max_height = self
            .merges
            .iter()
            .map(|(_, _, height)| height.max(0.0))
            .fold(0.0_f64, f64::max)
            .max(1e-12);
        Some(PlotBounds::new(0.0, leaves.max(2) as f64, 0.0, max_height))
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
        self.merges
            .iter()
            .enumerate()
            .filter_map(|(index, (left, right, height))| {
                let point = crate::PlotPoint::new(
                    (*left as f64 + *right as f64) * 0.5 + 0.5,
                    height.max(0.0),
                );
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius)
                    .then_some((distance, index, *left, *right, *height, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, index, left, right, height, point, screen)| PlotHit {
                point,
                screen,
                label: format!("merge {}: {left} ↔ {right}  height {height:.2}", index + 1),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        if self.merges.is_empty() {
            return;
        }
        let leaves = self.leaf_count();
        let mut positions: Vec<(f64, f64)> =
            (0..leaves).map(|index| (index as f64 + 0.5, 0.0)).collect();
        for (merge_index, (left, right, height)) in self.merges.iter().enumerate() {
            let left = *left;
            let right = *right;
            let height = height.max(0.0);
            let left_x = positions
                .get(left)
                .map(|position| position.0)
                .unwrap_or(left as f64 + 0.5);
            let right_x = positions
                .get(right)
                .map(|position| position.0)
                .unwrap_or(right as f64 + 0.5);
            let left_y = positions
                .get(left)
                .map(|position| position.1)
                .unwrap_or(0.0);
            let right_y = positions
                .get(right)
                .map(|position| position.1)
                .unwrap_or(0.0);
            let a = transform.position_from_point(crate::PlotPoint::new(left_x, height));
            let b = transform.position_from_point(crate::PlotPoint::new(right_x, height));
            let c = transform.position_from_point(crate::PlotPoint::new(left_x, left_y));
            let d = transform.position_from_point(crate::PlotPoint::new(right_x, right_y));
            shapes.push(PlotShape::Line {
                points: vec![c, a, b, d],
                stroke: PlotStroke::new(1.0, Color32::from_rgb(79, 143, 247)),
            });
            positions.push(((left_x + right_x) * 0.5, height));
            let _ = merge_index;
        }
        for (index, label) in self.labels.iter().enumerate().take(leaves) {
            let p = transform.position_from_point(crate::PlotPoint::new(index as f64 + 0.5, 0.0));
            shapes.push(PlotShape::Text {
                position: emath::pos2(p.x, p.y + 14.0),
                text: label.clone(),
                color: Color32::from_rgb(220, 220, 220),
                size: 10.0,
                align: TextAlign::Center,
            });
        }
    }
}
