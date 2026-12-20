//! 热力图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, TextAlign},
    transform::PlotTransform,
};

/// 二维矩阵热力图。
pub struct Heatmap {
    values: Vec<Vec<f64>>,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    labels: bool,
}

impl Heatmap {
    /// 创建热力图；每个矩阵元素是一个单元。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: Vec<Vec<f64>>) -> Self {
        Self {
            values,
            name: None,
            low_color: Color32::from_rgb(30, 52, 88),
            high_color: Color32::from_rgb(79, 143, 247),
            labels: false,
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

    /// 设置低值和高值颜色。
    /// 输入：`self`、`low`、`high`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, low: Color32, high: Color32) -> Self {
        self.low_color = low;
        self.high_color = high;
        self
    }

    /// 是否在单元格中显示数值。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }
}

impl PlotItem for Heatmap {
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
        Some(self.high_color)
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        let rows = self.values.len();
        if rows == 0 {
            return None;
        }
        let cols = self.values.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return None;
        }
        Some(PlotBounds::new(0.0, cols as f64, 0.0, rows as f64))
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let flat = self
            .values
            .iter()
            .flat_map(|row| row.iter().copied())
            .filter(|value| value.is_finite());
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for value in flat {
            min = min.min(value);
            max = max.max(value);
        }
        if !min.is_finite() || !max.is_finite() {
            return;
        }

        for (row, values) in self.values.iter().enumerate() {
            for (col, value) in values.iter().enumerate() {
                if !value.is_finite() {
                    continue;
                }
                let t = if max > min {
                    ((value - min) / (max - min)).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                let a = transform
                    .position_from_point(crate::data::PlotPoint::new(col as f64, (row + 1) as f64));
                let b = transform
                    .position_from_point(crate::data::PlotPoint::new((col + 1) as f64, row as f64));
                let rect = Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                );
                shapes.push(PlotShape::Rect {
                    rect,
                    radius: 0.0,
                    fill: lerp_color(self.low_color, self.high_color, t as f32),
                    stroke: None,
                });
                if self.labels {
                    shapes.push(PlotShape::Text {
                        position: rect.center(),
                        text: format!("{value:.2}"),
                        color: Color32::from_rgb(230, 230, 230),
                        size: 10.0,
                        align: TextAlign::Center,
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
        if data.x < 0.0 || data.y < 0.0 {
            return None;
        }
        let column = data.x.floor() as usize;
        let row = data.y.floor() as usize;
        let value = self.values.get(row)?.get(column).copied()?;
        if !value.is_finite() {
            return None;
        }
        let label = format!(
            "{}: row={row}, col={column}, value={value:.3}",
            self.name.as_deref().unwrap_or("heatmap")
        );
        Some(PlotHit {
            point: crate::PlotPoint::new(column as f64 + 0.5, row as f64 + 0.5),
            screen: cursor,
            label,
        })
    }
}

/// 功能：插值颜色（`lerp_color`）。
/// 输入：`a`、`b`、`t`。
/// 返回：返回 `Color32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let a = a.to_array();
    let b = b.to_array();
    Color32::from_rgba_unmultiplied(
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
        (a[3] as f32 + (b[3] as f32 - a[3] as f32) * t) as u8,
    )
}
