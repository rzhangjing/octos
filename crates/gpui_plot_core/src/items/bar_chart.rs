//! 柱状图。

use std::sync::Arc;

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 一根柱子。
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    /// 中心 X。
    pub x: f64,
    /// 柱顶 Y。
    pub y: f64,
    /// 数据宽度。
    pub width: f64,
}

impl Bar {
    /// 创建柱子；基线为 0。
    /// 输入：`x`、`y`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(x: f64, y: f64, width: f64) -> Self {
        Self { x, y, width }
    }
}

/// 柱状图。
pub struct BarChart {
    bars: Vec<Bar>,
    name: Option<String>,
    color: Color32,
    labels: Vec<String>,
    errors: Option<Arc<[f64]>>,
    horizontal: bool,
}

impl BarChart {
    /// 创建柱状图。
    /// 输入：`bars`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(bars: impl IntoIterator<Item = Bar>) -> Self {
        Self {
            bars: bars.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
            labels: Vec::new(),
            errors: None,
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

    /// 设置柱顶标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    /// 设置柱子的 Y 误差。
    /// 输入：`self`、`errors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_y(mut self, errors: impl Into<Arc<[f64]>>) -> Self {
        self.errors = Some(errors.into());
        self
    }

    /// 是否绘制水平柱。
    /// 输入：`self`、`horizontal`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }
}

impl PlotItem for BarChart {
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
        if self.horizontal {
            let first = *self.bars.first()?;
            let mut bounds = PlotBounds::new(
                0.0,
                first.y,
                first.x - first.width * 0.5,
                first.x + first.width * 0.5,
            );
            for bar in &self.bars {
                bounds.include(crate::data::PlotPoint::new(0.0, bar.x));
                bounds.include(crate::data::PlotPoint::new(bar.y, bar.x - bar.width * 0.5));
                bounds.include(crate::data::PlotPoint::new(bar.y, bar.x + bar.width * 0.5));
            }
            for (index, bar) in self.bars.iter().enumerate() {
                if let Some(error) = self
                    .errors
                    .as_ref()
                    .and_then(|errors| errors.get(index))
                    .copied()
                    .filter(|error| error.is_finite())
                {
                    bounds.include(crate::data::PlotPoint::new(bar.y + error, bar.x));
                    bounds.include(crate::data::PlotPoint::new(bar.y - error, bar.x));
                }
            }
            return Some(bounds);
        }
        let first = *self.bars.first()?;
        let mut bounds = PlotBounds::new(
            first.x - first.width * 0.5,
            first.x + first.width * 0.5,
            0.0,
            first.y,
        );
        for bar in &self.bars {
            bounds.include(crate::data::PlotPoint::new(bar.x - bar.width * 0.5, bar.y));
            bounds.include(crate::data::PlotPoint::new(bar.x + bar.width * 0.5, bar.y));
            bounds.include(crate::data::PlotPoint::new(bar.x, 0.0));
        }
        for (index, bar) in self.bars.iter().enumerate() {
            if let Some(error) = self
                .errors
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite())
            {
                bounds.include(crate::data::PlotPoint::new(bar.x, bar.y + error));
                bounds.include(crate::data::PlotPoint::new(bar.x, bar.y - error));
            }
        }
        Some(bounds)
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        if self.horizontal {
            for (index, bar) in self.bars.iter().enumerate() {
                let a = transform
                    .position_from_point(crate::data::PlotPoint::new(0.0, bar.x - bar.width * 0.5));
                let b = transform.position_from_point(crate::data::PlotPoint::new(
                    bar.y,
                    bar.x + bar.width * 0.5,
                ));
                shapes.push(PlotShape::Rect {
                    rect: Rect::from_min_max(
                        pos2(a.x.min(b.x), a.y.min(b.y)),
                        pos2(a.x.max(b.x), a.y.max(b.y)),
                    ),
                    radius: 0.0,
                    fill: self.color,
                    stroke: None,
                });
                if let Some(error) = self
                    .errors
                    .as_ref()
                    .and_then(|errors| errors.get(index))
                    .copied()
                    .filter(|error| error.is_finite())
                {
                    let left = transform
                        .position_from_point(crate::data::PlotPoint::new(bar.y - error, bar.x));
                    let right = transform
                        .position_from_point(crate::data::PlotPoint::new(bar.y + error, bar.x));
                    shapes.push(PlotShape::Line {
                        points: vec![left, right],
                        stroke: PlotStroke::new(1.0, self.color),
                    });
                    let cap = 3.0;
                    for x in [left.x, right.x] {
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(x, left.y - cap), pos2(x, left.y + cap)],
                            stroke: PlotStroke::new(1.0, self.color),
                        });
                    }
                }
                if let Some(label) = self.labels.get(index) {
                    shapes.push(PlotShape::Text {
                        position: pos2(b.x + 6.0, (a.y + b.y) * 0.5),
                        text: label.clone(),
                        color: Color32::from_rgb(212, 212, 212),
                        size: 11.0,
                        align: TextAlign::Left,
                    });
                }
            }
            return;
        }
        for (index, bar) in self.bars.iter().enumerate() {
            let left = transform
                .position_from_point(crate::data::PlotPoint::new(bar.x - bar.width * 0.5, 0.0));
            let right = transform
                .position_from_point(crate::data::PlotPoint::new(bar.x + bar.width * 0.5, bar.y));
            let rect = Rect::from_min_max(
                pos2(left.x.min(right.x), left.y.min(right.y)),
                pos2(left.x.max(right.x), left.y.max(right.y)),
            );
            shapes.push(PlotShape::Rect {
                rect,
                radius: 0.0,
                fill: self.color,
                stroke: None,
            });
            if let Some(error) = self
                .errors
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite())
            {
                let top = transform
                    .position_from_point(crate::data::PlotPoint::new(bar.x, bar.y + error));
                let bottom = transform
                    .position_from_point(crate::data::PlotPoint::new(bar.x, bar.y - error));
                shapes.push(PlotShape::Line {
                    points: vec![top, bottom],
                    stroke: PlotStroke::new(1.0, self.color),
                });
                let cap = 3.0;
                shapes.push(PlotShape::Line {
                    points: vec![pos2(top.x - cap, top.y), pos2(top.x + cap, top.y)],
                    stroke: PlotStroke::new(1.0, self.color),
                });
                shapes.push(PlotShape::Line {
                    points: vec![
                        pos2(bottom.x - cap, bottom.y),
                        pos2(bottom.x + cap, bottom.y),
                    ],
                    stroke: PlotStroke::new(1.0, self.color),
                });
            }
            if let Some(label) = self.labels.get(index) {
                let top = transform.position_from_point(crate::data::PlotPoint::new(bar.x, bar.y));
                shapes.push(PlotShape::Text {
                    position: pos2(top.x, top.y - 6.0),
                    text: label.clone(),
                    color: Color32::from_rgb(212, 212, 212),
                    size: 11.0,
                    align: TextAlign::Center,
                });
            }
        }
    }

    /// 功能：查找最近（`find_closest`）。
    /// 输入：`self`、`cursor`、`transform`、`_radius`。
    /// 返回：返回可选值。
    /// 行为：在候选集合中查找匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        _radius: f32,
    ) -> Option<PlotHit> {
        let data = transform.plot_from_screen(cursor);
        for (index, bar) in self.bars.iter().enumerate() {
            let inside = if self.horizontal {
                data.y >= bar.x - bar.width * 0.5
                    && data.y <= bar.x + bar.width * 0.5
                    && data.x >= 0.0f64.min(bar.y)
                    && data.x <= 0.0f64.max(bar.y)
            } else {
                data.x >= bar.x - bar.width * 0.5
                    && data.x <= bar.x + bar.width * 0.5
                    && data.y >= 0.0f64.min(bar.y)
                    && data.y <= 0.0f64.max(bar.y)
            };
            if !inside {
                continue;
            }
            let label = self
                .labels
                .get(index)
                .cloned()
                .unwrap_or_else(|| match &self.name {
                    Some(name) => format!("{name}: x={:.3}, y={:.3}", bar.x, bar.y),
                    None => format!("x={:.3}, y={:.3}", bar.x, bar.y),
                });
            let screen = if self.horizontal {
                transform.position_from_point(crate::data::PlotPoint::new(bar.y, bar.x))
            } else {
                transform.position_from_point(crate::data::PlotPoint::new(bar.x, bar.y))
            };
            return Some(PlotHit {
                point: if self.horizontal {
                    crate::data::PlotPoint::new(bar.y, bar.x)
                } else {
                    crate::data::PlotPoint::new(bar.x, bar.y)
                },
                screen,
                label,
            });
        }
        None
    }
}
