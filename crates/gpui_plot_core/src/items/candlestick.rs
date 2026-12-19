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
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置宽度。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// 设置涨跌颜色。
    pub fn colors(mut self, up: Color32, down: Color32) -> Self {
        self.up_color = up;
        self.down_color = down;
        self
    }
}

impl PlotItem for Candlestick {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.up_color)
    }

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
