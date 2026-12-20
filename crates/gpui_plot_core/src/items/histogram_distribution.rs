//! 直方图 + 正态分布拟合曲线。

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

/// 直方图叠加正态分布曲线。
pub struct HistogramDistribution {
    values: Arc<[f64]>,
    bins: usize,
    name: Option<String>,
    fill: Color32,
    line_color: Color32,
}

impl HistogramDistribution {
    /// 创建直方图 + 分布图。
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
            fill: Color32::from_rgba_unmultiplied(79, 143, 247, 150),
            line_color: Color32::from_rgb(244, 135, 113),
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

    /// 设置直方图颜色。
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn fill(mut self, color: Color32) -> Self {
        self.fill = color;
        self
    }

    /// 设置分布曲线颜色。
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn line_color(mut self, color: Color32) -> Self {
        self.line_color = color;
        self
    }

    /// 功能：数据（`data`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn data(&self) -> Option<(f64, f64, Vec<usize>, Vec<f64>)> {
        let values = self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if values.is_empty() {
            return None;
        }
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = if max > min { max - min } else { 1.0 };
        let mut counts = vec![0usize; self.bins];
        for value in &values {
            let index = (((value - min) / span) * self.bins as f64)
                .floor()
                .clamp(0.0, (self.bins - 1) as f64) as usize;
            counts[index] += 1;
        }
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f64>()
            / values.len() as f64;
        let sd = variance.sqrt();
        Some((min, max, counts, vec![mean, sd]))
    }
}

impl PlotItem for HistogramDistribution {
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
        let (min, max, counts, _) = self.data()?;
        let max_count = counts.iter().copied().max().unwrap_or(1) as f64;
        Some(PlotBounds::new(min, max, 0.0, max_count))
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
        let (min, max, counts, _) = self.data()?;
        let span = if max > min { max - min } else { 1.0 };
        let bin_width = span / self.bins as f64;
        counts
            .iter()
            .enumerate()
            .filter_map(|(index, count)| {
                if *count == 0 {
                    return None;
                }
                let x = min + bin_width * (index as f64 + 0.5);
                let point = PlotPoint::new(x, *count as f64);
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, index, *count, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, index, count, point, screen)| PlotHit {
                point,
                screen,
                label: format!("bin {}: {}", index + 1, count),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max, counts, stats)) = self.data() else {
            return;
        };
        let span = if max > min { max - min } else { 1.0 };
        let bin_width = span / self.bins as f64;
        let max_count = counts.iter().copied().max().unwrap_or(1) as f64;
        for (index, count) in counts.iter().copied().enumerate() {
            if count == 0 {
                continue;
            }
            let x0 = min + bin_width * index as f64;
            let x1 = x0 + bin_width;
            let a = transform.position_from_point(PlotPoint::new(x0, 0.0));
            let b = transform.position_from_point(PlotPoint::new(x1, count as f64));
            shapes.push(PlotShape::Rect {
                rect: Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                ),
                radius: 0.0,
                fill: self.fill,
                stroke: None,
            });
        }
        let mean = stats[0];
        let sd = stats[1];
        if sd <= 0.0 {
            return;
        }
        let samples = 80usize;
        let points = (0..=samples)
            .map(|index| {
                let x = min + span * index as f64 / samples as f64;
                let z = (x - mean) / sd;
                let density = (-0.5 * z * z).exp() / (sd * (2.0 * std::f64::consts::PI).sqrt());
                let expected = density * self.values.len() as f64 * bin_width;
                transform.position_from_point(PlotPoint::new(x, expected.min(max_count * 1.2)))
            })
            .collect::<Vec<_>>();
        shapes.push(PlotShape::Line {
            points,
            stroke: PlotStroke::new(1.8, self.line_color),
        });
    }
}
