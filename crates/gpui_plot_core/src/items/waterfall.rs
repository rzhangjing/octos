//! 瀑布图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 瀑布图。
pub struct Waterfall {
    values: Vec<f64>,
    name: Option<String>,
    up_color: Color32,
    down_color: Color32,
    width: f64,
    total: bool,
    horizontal: bool,
}

impl Waterfall {
    /// 由增量值创建瀑布图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            name: None,
            up_color: Color32::from_rgb(78, 201, 176),
            down_color: Color32::from_rgb(244, 135, 113),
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

    /// 设置涨跌颜色。
    /// 输入：`self`、`up`、`down`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, up: Color32, down: Color32) -> Self {
        self.up_color = up;
        self.down_color = down;
        self
    }

    /// 是否在末尾显示总值柱。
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

    /// 功能：处理 cumulative 相关逻辑（`cumulative`）。
    /// 输入：`self`。
    /// 返回：返回 `Vec<(f64, f64)>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn cumulative(&self) -> Vec<(f64, f64)> {
        let mut current = 0.0_f64;
        self.values
            .iter()
            .map(|value| {
                let start = current;
                current += value;
                (start, current)
            })
            .collect()
    }
}

impl PlotItem for Waterfall {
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
        Some(self.up_color)
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        if self.values.is_empty() {
            return None;
        }
        let cumulative = self.cumulative();
        let min = cumulative
            .iter()
            .map(|(start, end)| start.min(*end))
            .fold(0.0_f64, f64::min);
        let max = cumulative
            .iter()
            .map(|(start, end)| start.max(*end))
            .fold(0.0_f64, f64::max);
        let width = self.values.len() as f64 + if self.total { 1.0 } else { 0.0 };
        if self.horizontal {
            Some(PlotBounds::new(min, max.max(0.0), 0.0, width))
        } else {
            Some(PlotBounds::new(0.0, width, min, max.max(0.0)))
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
        let point = |category: f64, value: f64| {
            if self.horizontal {
                crate::PlotPoint::new(value, category)
            } else {
                crate::PlotPoint::new(category, value)
            }
        };
        let cumulative = self.cumulative();
        let mut candidates = cumulative
            .iter()
            .enumerate()
            .map(|(index, (start, end))| {
                (
                    index as f64 + 0.5,
                    (*start + *end) * 0.5,
                    format!("{:.2}", end - start),
                )
            })
            .collect::<Vec<_>>();
        if self.total {
            let sum: f64 = self.values.iter().copied().sum();
            candidates.push((
                self.values.len() as f64 + 0.5,
                sum * 0.5,
                format!("{sum:.2}"),
            ));
        }
        candidates
            .into_iter()
            .filter_map(|(category, value, label)| {
                let point = point(category, value);
                let screen = transform.position_from_point(point);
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
        let point = |category: f64, value: f64| {
            if self.horizontal {
                crate::PlotPoint::new(value, category)
            } else {
                crate::PlotPoint::new(category, value)
            }
        };
        for (index, value) in self.values.iter().copied().enumerate() {
            let (start, end) = self.cumulative()[index];
            let x = index as f64 + 0.5;
            let color = if value >= 0.0 {
                self.up_color
            } else {
                self.down_color
            };
            let a = transform.position_from_point(point(x - self.width * 0.5, start));
            let b = transform.position_from_point(point(x + self.width * 0.5, end));
            shapes.push(PlotShape::Rect {
                rect: Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                ),
                radius: 0.0,
                fill: color,
                stroke: Some(PlotStroke::new(0.5, color)),
            });
            if index + 1 < self.values.len() {
                let current = transform
                    .position_from_point(point(index as f64 + 0.5 + self.width * 0.5, end));
                let next = transform
                    .position_from_point(point(index as f64 + 1.0 + 0.5 - self.width * 0.5, end));
                shapes.push(PlotShape::Line {
                    points: vec![current, next],
                    stroke: PlotStroke::new(0.8, Color32::from_rgb(150, 150, 150)),
                });
            }
        }
        if self.total {
            let sum: f64 = self.values.iter().copied().sum();
            let x = self.values.len() as f64 + 0.5;
            let a = transform.position_from_point(point(x - self.width * 0.5, 0.0));
            let b = transform.position_from_point(point(x + self.width * 0.5, sum));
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
