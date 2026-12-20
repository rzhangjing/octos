//! 浮动柱 / 区间条。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 区间条数据。
#[derive(Clone, Copy, Debug)]
pub struct RangeBar {
    /// 位置。
    pub x: f64,
    /// 下限。
    pub low: f64,
    /// 上限。
    pub high: f64,
}

impl RangeBar {
    /// 创建区间条。
    /// 输入：`x`、`low`、`high`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub const fn new(x: f64, low: f64, high: f64) -> Self {
        Self { x, low, high }
    }
}

/// 浮动柱 / 水平区间条。
pub struct FloatingColumn {
    bars: Vec<RangeBar>,
    name: Option<String>,
    width: f64,
    horizontal: bool,
    colors: Vec<Color32>,
    errors: Option<Vec<f64>>,
    labels: Vec<String>,
}

impl FloatingColumn {
    /// 创建浮动柱。
    /// 输入：`bars`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(bars: impl IntoIterator<Item = RangeBar>) -> Self {
        Self {
            bars: bars.into_iter().collect(),
            name: None,
            width: 0.62,
            horizontal: false,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
            ],
            errors: None,
            labels: Vec::new(),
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

    /// 设置条宽。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// 水平绘制区间条。
    /// 输入：`self`、`horizontal`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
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

    /// 设置误差值。
    /// 输入：`self`、`errors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn errors(mut self, errors: impl IntoIterator<Item = f64>) -> Self {
        self.errors = Some(errors.into_iter().collect());
        self
    }

    /// 设置区间条标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }
}

impl PlotItem for FloatingColumn {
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
        if self.bars.is_empty() {
            return None;
        }
        if self.horizontal {
            let min_x = self
                .bars
                .iter()
                .map(|bar| bar.low)
                .fold(f64::INFINITY, f64::min);
            let max_x = self
                .bars
                .iter()
                .map(|bar| bar.high)
                .fold(f64::NEG_INFINITY, f64::max);
            let min_y = self
                .bars
                .iter()
                .map(|bar| bar.x)
                .fold(f64::INFINITY, f64::min);
            let max_y = self
                .bars
                .iter()
                .map(|bar| bar.x)
                .fold(f64::NEG_INFINITY, f64::max);
            Some(PlotBounds::new(min_x, max_x, min_y, max_y))
        } else {
            let min_x = self
                .bars
                .iter()
                .map(|bar| bar.x)
                .fold(f64::INFINITY, f64::min);
            let max_x = self
                .bars
                .iter()
                .map(|bar| bar.x)
                .fold(f64::NEG_INFINITY, f64::max);
            let min_y = self
                .bars
                .iter()
                .map(|bar| bar.low)
                .fold(f64::INFINITY, f64::min);
            let max_y = self
                .bars
                .iter()
                .map(|bar| bar.high)
                .fold(f64::NEG_INFINITY, f64::max);
            Some(PlotBounds::new(min_x, max_x, min_y, max_y))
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
        self.bars
            .iter()
            .filter_map(|bar| {
                let mid = (bar.low + bar.high) * 0.5;
                let point = if self.horizontal {
                    crate::PlotPoint::new(mid, bar.x)
                } else {
                    crate::PlotPoint::new(bar.x, mid)
                };
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, bar, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, bar, point, screen)| PlotHit {
                point,
                screen,
                label: format!("{:.2} – {:.2}", bar.low, bar.high),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        for (index, bar) in self.bars.iter().enumerate() {
            let (a, b) = if self.horizontal {
                (
                    transform.position_from_point(crate::PlotPoint::new(bar.low, bar.x)),
                    transform.position_from_point(crate::PlotPoint::new(bar.high, bar.x)),
                )
            } else {
                (
                    transform.position_from_point(crate::PlotPoint::new(bar.x, bar.low)),
                    transform.position_from_point(crate::PlotPoint::new(bar.x, bar.high)),
                )
            };
            let half = if self.horizontal {
                (transform.screen_y(bar.x + self.width * 0.5)
                    - transform.screen_y(bar.x - self.width * 0.5))
                .abs()
                    * 0.5
            } else {
                (transform.screen_x(bar.x + self.width * 0.5)
                    - transform.screen_x(bar.x - self.width * 0.5))
                .abs()
                    * 0.5
            };
            let rect = if self.horizontal {
                Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y) - half),
                    pos2(a.x.max(b.x), a.y.max(b.y) + half),
                )
            } else {
                Rect::from_min_max(
                    pos2(a.x.min(b.x) - half, a.y.min(b.y)),
                    pos2(a.x.max(b.x) + half, a.y.max(b.y)),
                )
            };
            shapes.push(PlotShape::Rect {
                rect,
                radius: 0.0,
                fill: self
                    .colors
                    .get(index % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247)),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
            });
            if let Some(error) = self
                .errors
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite() && *error > 0.0)
            {
                let mid = (bar.low + bar.high) * 0.5;
                let (a, b) = if self.horizontal {
                    (
                        transform.position_from_point(crate::PlotPoint::new(mid - error, bar.x)),
                        transform.position_from_point(crate::PlotPoint::new(mid + error, bar.x)),
                    )
                } else {
                    (
                        transform.position_from_point(crate::PlotPoint::new(bar.x, mid - error)),
                        transform.position_from_point(crate::PlotPoint::new(bar.x, mid + error)),
                    )
                };
                shapes.push(PlotShape::Line {
                    points: vec![a, b],
                    stroke: PlotStroke::new(1.0, Color32::from_rgb(220, 220, 220)),
                });
                let cap = 3.0;
                if self.horizontal {
                    for y in [a.y, b.y] {
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(a.x, y - cap), pos2(a.x, y + cap)],
                            stroke: PlotStroke::new(1.0, Color32::from_rgb(220, 220, 220)),
                        });
                    }
                } else {
                    for x in [a.x, b.x] {
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(x - cap, a.y), pos2(x + cap, a.y)],
                            stroke: PlotStroke::new(1.0, Color32::from_rgb(220, 220, 220)),
                        });
                    }
                }
            }
            if let Some(label) = self.labels.get(index) {
                let (position, align) = if self.horizontal {
                    (pos2(b.x + 6.0, (a.y + b.y) * 0.5), TextAlign::Left)
                } else {
                    (pos2(a.x, a.y.min(b.y) - 6.0), TextAlign::Center)
                };
                shapes.push(PlotShape::Text {
                    position,
                    text: label.clone(),
                    color: Color32::from_rgb(212, 212, 212),
                    size: 11.0,
                    align,
                });
            }
        }
    }
}
