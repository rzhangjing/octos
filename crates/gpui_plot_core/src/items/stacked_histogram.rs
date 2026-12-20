//! 堆叠直方图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::PlotShape,
    transform::PlotTransform,
};

/// 堆叠直方图的数值模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackedHistogramMode {
    /// 原始计数。
    #[default]
    Count,
    /// 每个 bin 归一化为 100%。
    Percent,
}

/// 堆叠直方图。
pub struct StackedHistogram {
    series: Vec<Vec<f64>>,
    bins: usize,
    name: Option<String>,
    mode: StackedHistogramMode,
    colors: Vec<Color32>,
}

impl StackedHistogram {
    /// 创建堆叠直方图。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            bins: 20,
            name: None,
            mode: StackedHistogramMode::Count,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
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

    /// 设置分箱数。
    /// 输入：`self`、`bins`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bins(mut self, bins: usize) -> Self {
        self.bins = bins.clamp(1, 512);
        self
    }

    /// 设置模式。
    /// 输入：`self`、`mode`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn mode(mut self, mode: StackedHistogramMode) -> Self {
        self.mode = mode;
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

    /// 功能：范围（`range`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn range(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for values in &self.series {
            for value in values.iter().copied().filter(|value| value.is_finite()) {
                min = min.min(value);
                max = max.max(value);
            }
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }

    /// 功能：直方图（`histogram`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn histogram(&self) -> Option<(f64, f64, Vec<Vec<f64>>)> {
        let (min, max) = self.range()?;
        let span = if max > min { max - min } else { 1.0 };
        let mut counts = vec![vec![0.0; self.bins]; self.series.len()];
        for (series_index, values) in self.series.iter().enumerate() {
            for value in values.iter().copied().filter(|value| value.is_finite()) {
                let bin = (((value - min) / span * self.bins as f64).floor() as isize)
                    .clamp(0, self.bins as isize - 1) as usize;
                counts[series_index][bin] += 1.0;
            }
        }
        Some((min, max, counts))
    }
}

impl PlotItem for StackedHistogram {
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
        let (min, max, counts) = self.histogram()?;
        let max_total = (0..self.bins)
            .map(|bin| counts.iter().map(|row| row[bin]).sum::<f64>())
            .fold(0.0, f64::max);
        let top = if self.mode == StackedHistogramMode::Percent {
            100.0
        } else {
            max_total.max(1.0)
        };
        Some(PlotBounds::new(min, max, 0.0, top))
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
        let (min, max, counts) = self.histogram()?;
        let span = if max > min { max - min } else { 1.0 };
        let bin_width = span / self.bins as f64;
        (0..self.bins)
            .filter_map(|bin| {
                let total = counts.iter().map(|row| row[bin]).sum::<f64>();
                if total <= 0.0 {
                    return None;
                }
                let center = min + bin_width * (bin as f64 + 0.5);
                let height = if self.mode == StackedHistogramMode::Percent {
                    100.0
                } else {
                    total
                };
                let point = crate::PlotPoint::new(center, height);
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, bin, total, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, bin, total, point, screen)| PlotHit {
                point,
                screen,
                label: format!("bin {}: {:.0}", bin + 1, total),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max, counts)) = self.histogram() else {
            return;
        };
        let total_bins = counts.len();
        for bin in 0..self.bins {
            let total = counts.iter().map(|row| row[bin]).sum::<f64>();
            let scale = if self.mode == StackedHistogramMode::Percent && total > 0.0 {
                100.0 / total
            } else {
                1.0
            };
            let mut base = 0.0;
            for series_index in 0..total_bins {
                let value = counts[series_index][bin] * scale;
                if value <= 0.0 {
                    continue;
                }
                let left = min + (max - min) * bin as f64 / self.bins as f64;
                let right = min + (max - min) * (bin + 1) as f64 / self.bins as f64;
                let a = transform.position_from_point(crate::PlotPoint::new(left, base));
                let b = transform.position_from_point(crate::PlotPoint::new(right, base + value));
                shapes.push(PlotShape::Rect {
                    rect: emath::Rect::from_min_max(
                        emath::pos2(a.x.min(b.x), a.y.min(b.y)),
                        emath::pos2(a.x.max(b.x), a.y.max(b.y)),
                    ),
                    radius: 0.0,
                    fill: self
                        .colors
                        .get(series_index % self.colors.len().max(1))
                        .copied()
                        .unwrap_or(Color32::from_rgb(79, 143, 247)),
                    stroke: None,
                });
                base += value;
            }
        }
    }
}
