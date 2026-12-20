//! 堆叠桥形图（堆叠瀑布）。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 多系列堆叠桥形图。
pub struct StackedBridge {
    series: Vec<Vec<f64>>,
    name: Option<String>,
    colors: Vec<Color32>,
    width: f64,
    total: bool,
    horizontal: bool,
}

impl StackedBridge {
    /// 创建堆叠桥形图。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            width: 0.62,
            total: false,
            horizontal: false,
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

    /// 设置宽度。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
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

    /// 是否显示末端总计柱。
    /// 输入：`self`、`total`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn total(mut self, total: bool) -> Self {
        self.total = total;
        self
    }

    /// 是否水平绘制。
    /// 输入：`self`、`horizontal`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    /// 功能：分类集合（`categories`）。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn categories(&self) -> usize {
        self.series.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// 功能：处理 transitions 相关逻辑（`transitions`）。
    /// 输入：`self`。
    /// 返回：返回 `Vec<(f64, f64)>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn transitions(&self) -> Vec<(f64, f64)> {
        let mut current = 0.0;
        (0..self.categories())
            .map(|index| {
                let start = current;
                for series in &self.series {
                    current += series.get(index).copied().unwrap_or(0.0);
                }
                (start, current)
            })
            .collect()
    }
}

impl PlotItem for StackedBridge {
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
        let categories = self.categories();
        if categories == 0 {
            return None;
        }
        let transitions = self.transitions();
        let mut min = 0.0_f64;
        let mut max = 0.0_f64;
        for (start, end) in &transitions {
            min = min.min(start.min(*end));
            max = max.max(start.max(*end));
        }
        let width = categories as f64 + if self.total { 1.0 } else { 0.0 };
        if self.horizontal {
            Some(PlotBounds::new(min, max, 0.0, width))
        } else {
            Some(PlotBounds::new(0.0, width, min, max))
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
        self.transitions()
            .into_iter()
            .enumerate()
            .filter_map(|(index, (start, end))| {
                let category = index as f64 + 0.5;
                let value = (start + end) * 0.5;
                let point = if self.horizontal {
                    crate::PlotPoint::new(value, category)
                } else {
                    crate::PlotPoint::new(category, value)
                };
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, start, end, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, start, end, point, screen)| PlotHit {
                point,
                screen,
                label: format!("{start:.2} → {end:.2}"),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let categories = self.categories();
        if categories == 0 {
            return;
        }
        let point = |category: f64, value: f64| {
            if self.horizontal {
                crate::PlotPoint::new(value, category)
            } else {
                crate::PlotPoint::new(category, value)
            }
        };
        let transitions = self.transitions();
        for (index, (start, end)) in transitions.iter().copied().enumerate() {
            let mut lower = start;
            for (series_index, series) in self.series.iter().enumerate() {
                let value = series.get(index).copied().unwrap_or(0.0);
                if value == 0.0 {
                    continue;
                }
                let upper = lower + value;
                let x = index as f64 + 0.5;
                let a = transform.position_from_point(point(x - self.width * 0.5, lower));
                let b = transform.position_from_point(point(x + self.width * 0.5, upper));
                let color = self
                    .colors
                    .get(series_index % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247));
                shapes.push(PlotShape::Rect {
                    rect: Rect::from_min_max(
                        pos2(a.x.min(b.x), a.y.min(b.y)),
                        pos2(a.x.max(b.x), a.y.max(b.y)),
                    ),
                    radius: 0.0,
                    fill: color,
                    stroke: Some(PlotStroke::new(0.4, color)),
                });
                lower = upper;
            }
            if index + 1 < transitions.len() {
                let x = index as f64 + 0.5 + self.width * 0.5;
                let next_x = index as f64 + 1.5 - self.width * 0.5;
                shapes.push(PlotShape::Line {
                    points: vec![
                        transform.position_from_point(point(x, end)),
                        transform.position_from_point(point(next_x, end)),
                    ],
                    stroke: PlotStroke::new(0.8, Color32::from_rgb(150, 150, 150)),
                });
            }
        }
        if self.total {
            let total = self
                .series
                .iter()
                .flat_map(|series| series.iter().copied())
                .sum::<f64>();
            let x = categories as f64 + 0.5;
            let a = transform.position_from_point(point(x - self.width * 0.5, 0.0));
            let b = transform.position_from_point(point(x + self.width * 0.5, total));
            shapes.push(PlotShape::Rect {
                rect: Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                ),
                radius: 0.0,
                fill: Color32::from_rgb(79, 143, 247),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(79, 143, 247))),
            });
        }
    }
}
