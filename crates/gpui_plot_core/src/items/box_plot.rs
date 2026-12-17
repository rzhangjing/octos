//! 箱线图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::PlotItem,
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
}

impl BoxPlot {
    /// 创建箱线图。
    pub fn new(boxes: impl IntoIterator<Item = BoxElem>) -> Self {
        Self {
            boxes: boxes.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }
}

impl PlotItem for BoxPlot {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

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

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        for item in &self.boxes {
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
        }
    }
}
