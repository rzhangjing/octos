//! 箱线图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 一个箱体。
#[derive(Clone, Copy, Debug)]
pub struct BoxElem {
    /// 中心 X。
    pub x: f64,
    /// 下须。
    pub low: f64,
    /// 下四分位。
    pub q1: f64,
    /// 中位数。
    pub median: f64,
    /// 上四分位。
    pub q3: f64,
    /// 上须。
    pub high: f64,
    /// 箱体宽度。
    pub width: f64,
}

impl BoxElem {
    /// 创建箱体。
    /// 输入：`x`、`low`、`q1`、`median`、`q3`、`high`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(x: f64, low: f64, q1: f64, median: f64, q3: f64, high: f64, width: f64) -> Self {
        Self {
            x,
            low,
            q1,
            median,
            q3,
            high,
            width,
        }
    }
}

/// 箱线图。
pub struct BoxPlot {
    boxes: Vec<BoxElem>,
    name: Option<String>,
    color: Color32,
    means: Vec<f64>,
    outliers: Vec<Vec<f64>>,
}

impl BoxPlot {
    /// 创建箱线图。
    /// 输入：`boxes`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(boxes: impl IntoIterator<Item = BoxElem>) -> Self {
        Self {
            boxes: boxes.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
            means: Vec::new(),
            outliers: Vec::new(),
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

    /// 设置每个箱体的均值位置。
    /// 输入：`self`、`means`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn means(mut self, means: impl IntoIterator<Item = f64>) -> Self {
        self.means = means.into_iter().collect();
        self
    }

    /// 设置每个箱体的离群值。
    /// 输入：`self`、`outliers`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn outliers(mut self, outliers: impl IntoIterator<Item = Vec<f64>>) -> Self {
        self.outliers = outliers.into_iter().collect();
        self
    }
}

impl PlotItem for BoxPlot {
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
        let first = *self.boxes.first()?;
        let mut bounds = PlotBounds::new(
            first.x - first.width * 0.5,
            first.x + first.width * 0.5,
            first.low,
            first.high,
        );
        for item in &self.boxes {
            bounds.include(PlotPoint::new(item.x - item.width * 0.5, item.low));
            bounds.include(PlotPoint::new(item.x + item.width * 0.5, item.high));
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
        for (index, item) in self.boxes.iter().enumerate() {
            let x0 = item.x - item.width * 0.5;
            let x1 = item.x + item.width * 0.5;
            let q1 = transform.position_from_point(PlotPoint::new(item.x, item.q1));
            let q3 = transform.position_from_point(PlotPoint::new(item.x, item.q3));
            let rect = Rect::from_min_max(
                pos2(transform.screen_x(x0), q1.y.min(q3.y)),
                pos2(transform.screen_x(x1), q1.y.max(q3.y)),
            );
            shapes.push(PlotShape::Rect {
                rect,
                radius: 2.0,
                fill: Color32::TRANSPARENT,
                stroke: Some(PlotStroke::new(1.5, self.color)),
            });
            let median = transform.screen_y(item.median);
            shapes.push(PlotShape::Line {
                points: vec![
                    pos2(transform.screen_x(x0), median),
                    pos2(transform.screen_x(x1), median),
                ],
                stroke: PlotStroke::new(2.0, self.color),
            });
            for value in [item.low, item.high] {
                let y = transform.screen_y(value);
                shapes.push(PlotShape::Line {
                    points: vec![
                        pos2(transform.screen_x(x0), y),
                        pos2(transform.screen_x(x1), y),
                    ],
                    stroke: PlotStroke::new(1.0, self.color),
                });
            }
            shapes.push(PlotShape::Line {
                points: vec![
                    pos2(transform.screen_x(item.x), transform.screen_y(item.low)),
                    pos2(transform.screen_x(item.x), q1.y),
                ],
                stroke: PlotStroke::new(1.0, self.color),
            });
            shapes.push(PlotShape::Line {
                points: vec![
                    pos2(transform.screen_x(item.x), q3.y),
                    pos2(transform.screen_x(item.x), transform.screen_y(item.high)),
                ],
                stroke: PlotStroke::new(1.0, self.color),
            });
            if let Some(mean) = self
                .means
                .get(index)
                .copied()
                .filter(|mean| mean.is_finite())
            {
                let y = transform.screen_y(mean);
                let x = transform.screen_x(item.x);
                let half = 4.0;
                shapes.push(PlotShape::Polygon {
                    points: vec![
                        pos2(x, y - half),
                        pos2(x + half, y),
                        pos2(x, y + half),
                        pos2(x - half, y),
                    ],
                    fill: Some(Color32::from_rgb(220, 220, 220)),
                    stroke: Some(PlotStroke::new(1.0, self.color)),
                });
            }
            if let Some(outliers) = self.outliers.get(index) {
                for value in outliers.iter().copied() {
                    if !value.is_finite() {
                        continue;
                    }
                    shapes.push(PlotShape::Circle {
                        center: transform.position_from_point(PlotPoint::new(item.x, value)),
                        radius: 3.0,
                        fill: self.color,
                        stroke: None,
                    });
                }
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
        for item in &self.boxes {
            if data.x >= item.x - item.width * 0.5
                && data.x <= item.x + item.width * 0.5
                && data.y >= item.low
                && data.y <= item.high
            {
                let label = format!(
                    "{}: min={:.3}, Q1={:.3}, median={:.3}, Q3={:.3}, max={:.3}",
                    self.name.as_deref().unwrap_or("box"),
                    item.low,
                    item.q1,
                    item.median,
                    item.q3,
                    item.high
                );
                let point = PlotPoint::new(item.x, item.median);
                return Some(PlotHit {
                    point,
                    screen: transform.position_from_point(point),
                    label,
                });
            }
        }
        None
    }
}
