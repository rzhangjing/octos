//! 金融 K 线 / OHLC。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// OHLC 数据。
#[derive(Clone, Copy, Debug)]
pub struct Ohlc {
    /// X 位置。
    pub x: f64,
    /// 开盘。
    pub open: f64,
    /// 最高。
    pub high: f64,
    /// 最低。
    pub low: f64,
    /// 收盘。
    pub close: f64,
}

impl Ohlc {
    /// 创建 OHLC。
    /// 输入：`x`、`open`、`high`、`low`、`close`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub const fn new(x: f64, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            x,
            open,
            high,
            low,
            close,
        }
    }
}

/// K 线图。
pub struct Candlestick {
    values: Vec<Ohlc>,
    name: Option<String>,
    up_color: Color32,
    down_color: Color32,
    width: f64,
}

impl Candlestick {
    /// 创建 K 线图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl IntoIterator<Item = Ohlc>) -> Self {
        Self {
            values: values.into_iter().collect(),
            name: None,
            up_color: Color32::from_rgb(78, 201, 176),
            down_color: Color32::from_rgb(244, 135, 113),
            width: 0.6,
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
}

impl PlotItem for Candlestick {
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
        let first = *self.values.first()?;
        let mut min_y = first.low;
        let mut max_y = first.high;
        for value in &self.values {
            min_y = min_y.min(value.low);
            max_y = max_y.max(value.high);
        }
        Some(PlotBounds::new(
            first.x - self.width,
            self.values
                .iter()
                .map(|value| value.x)
                .fold(f64::NEG_INFINITY, f64::max)
                + self.width,
            min_y,
            max_y,
        ))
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
        self.values
            .iter()
            .filter_map(|value| {
                let point = crate::PlotPoint::new(value.x, value.close);
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, value, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, value, point, screen)| PlotHit {
                point,
                screen,
                label: format!(
                    "O {:.2}  H {:.2}  L {:.2}  C {:.2}",
                    value.open, value.high, value.low, value.close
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
        for value in &self.values {
            let color = if value.close >= value.open {
                self.up_color
            } else {
                self.down_color
            };
            let high = transform.position_from_point(crate::PlotPoint::new(value.x, value.high));
            let low = transform.position_from_point(crate::PlotPoint::new(value.x, value.low));
            shapes.push(PlotShape::Line {
                points: vec![high, low],
                stroke: PlotStroke::new(1.0, color),
            });
            let open = transform.position_from_point(crate::PlotPoint::new(value.x, value.open));
            let close = transform.position_from_point(crate::PlotPoint::new(value.x, value.close));
            let half = transform.screen_x(value.x + self.width) - transform.screen_x(value.x);
            let rect = Rect::from_min_max(
                pos2(open.x - half, open.y.min(close.y)),
                pos2(open.x + half, open.y.max(close.y)),
            );
            shapes.push(PlotShape::Rect {
                rect,
                radius: 0.0,
                fill: color,
                stroke: Some(PlotStroke::new(0.5, color)),
            });
        }
    }
}
