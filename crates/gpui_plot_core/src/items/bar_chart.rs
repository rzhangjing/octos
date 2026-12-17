//! 柱状图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{bounds::PlotBounds, item::PlotItem, shape::PlotShape, transform::PlotTransform};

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
    pub fn new(x: f64, y: f64, width: f64) -> Self {
        Self { x, y, width }
    }
}

/// 柱状图。
pub struct BarChart {
    bars: Vec<Bar>,
    name: Option<String>,
    color: Color32,
}

impl BarChart {
    /// 创建柱状图。
    pub fn new(bars: impl IntoIterator<Item = Bar>) -> Self {
        Self {
            bars: bars.into_iter().collect(),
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

impl PlotItem for BarChart {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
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
        Some(bounds)
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        for bar in &self.bars {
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
        }
    }
}
