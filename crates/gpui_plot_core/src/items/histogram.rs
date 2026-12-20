//! 直方图图元。

use std::sync::Arc;

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 直方图。
pub struct Histogram {
    values: Arc<[f64]>,
    bins: usize,
    name: Option<String>,
    fill: Color32,
    stroke: Option<PlotStroke>,
}

impl Histogram {
    /// 创建直方图。
    /// 输入：`values`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(values: impl Into<Arc<[f64]>>) -> Self {
        Self {
            values: values.into(),
            bins: 20,
            name: None,
            fill: Color32::from_rgb(79, 143, 247),
            stroke: None,
        }
    }

    /// 设置分箱数量。
    /// 输入：`self`、`bins`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bins(mut self, bins: usize) -> Self {
        self.bins = bins.max(1);
        self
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

    /// 设置填充颜色。
    /// 输入：`self`、`fill`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = fill;
        self
    }

    /// 设置描边。
    /// 输入：`self`、`stroke`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn stroke(mut self, stroke: impl Into<Option<PlotStroke>>) -> Self {
        self.stroke = stroke.into();
        self
    }

    /// 功能：数据范围（`data_range`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn data_range(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            min = min.min(value);
            max = max.max(value);
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }

    /// 功能：处理 counts 相关逻辑（`counts`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn counts(&self) -> Option<(f64, f64, Vec<usize>)> {
        let (min, max) = self.data_range()?;
        let span = if max > min { max - min } else { 1.0 };
        let mut counts = vec![0usize; self.bins];
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            let index = (((value - min) / span) * self.bins as f64)
                .floor()
                .clamp(0.0, (self.bins - 1) as f64) as usize;
            counts[index] += 1;
        }
        Some((min, max, counts))
    }
}

impl PlotItem for Histogram {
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
        Some(self.fill)
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        let (min, max, counts) = self.counts()?;
        let max_count = counts.iter().copied().max().unwrap_or(1) as f64;
        Some(PlotBounds::new(min, max, 0.0, max_count))
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max, counts)) = self.counts() else {
            return;
        };
        let span = if max > min { max - min } else { 1.0 };
        let bin_width = span / self.bins as f64;
        for (index, count) in counts.into_iter().enumerate() {
            if count == 0 {
                continue;
            }
            let x0 = min + bin_width * index as f64;
            let x1 = x0 + bin_width;
            let a = transform.position_from_point(PlotPoint::new(x0, 0.0));
            let b = transform.position_from_point(PlotPoint::new(x1, count as f64));
            let rect = Rect::from_min_max(
                pos2(a.x.min(b.x), a.y.min(b.y)),
                pos2(a.x.max(b.x), a.y.max(b.y)),
            );
            shapes.push(PlotShape::Rect {
                rect,
                radius: 0.0,
                fill: self.fill,
                stroke: self.stroke,
            });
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
        let (min, max, counts) = self.counts()?;
        let span = if max > min { max - min } else { 1.0 };
        if data.x < min || data.x > max || data.y < 0.0 {
            return None;
        }
        let bin_width = span / self.bins as f64;
        let index = (((data.x - min) / span) * self.bins as f64)
            .floor()
            .clamp(0.0, (self.bins - 1) as f64) as usize;
        let count = counts[index] as f64;
        if data.y > count {
            return None;
        }
        let bin_start = min + bin_width * index as f64;
        let bin_end = bin_start + bin_width;
        let label = format!(
            "{}: [{:.3}, {:.3}), count={}",
            self.name.as_deref().unwrap_or("histogram"),
            bin_start,
            bin_end,
            counts[index]
        );
        let point = PlotPoint::new((bin_start + bin_end) * 0.5, count);
        Some(PlotHit {
            point,
            screen: transform.position_from_point(point),
            label,
        })
    }
}
