//! 堆叠面积图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::PlotShape,
    transform::PlotTransform,
};

/// 多系列堆叠面积图。
pub struct StackedArea {
    series: Vec<Vec<f64>>,
    name: Option<String>,
    colors: Vec<Color32>,
    normalized: bool,
}

impl StackedArea {
    /// 创建堆叠面积图。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            normalized: false,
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
    /// 输入：`self`、`colors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// 是否归一化为 100% 堆叠面积。
    /// 输入：`self`、`normalized`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn normalized(mut self, normalized: bool) -> Self {
        self.normalized = normalized;
        self
    }

    /// 功能：数量（`count`）。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn count(&self) -> usize {
        self.series.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// 功能：处理 cumulative 相关逻辑（`cumulative`）。
    /// 输入：`self`。
    /// 返回：返回 `Vec<Vec<f64>>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn cumulative(&self) -> Vec<Vec<f64>> {
        let count = self.count();
        let mut result = Vec::new();
        let mut lower = vec![0.0; count];
        for series in &self.scaled_series() {
            let mut upper = lower.clone();
            for index in 0..count {
                upper[index] += series.get(index).copied().unwrap_or(0.0);
            }
            result.push(upper.clone());
            lower = upper;
        }
        result
    }

    /// 功能：scaled系列（`scaled_series`）。
    /// 输入：`self`。
    /// 返回：返回 `Vec<Vec<f64>>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn scaled_series(&self) -> Vec<Vec<f64>> {
        if !self.normalized {
            return self.series.clone();
        }
        let count = self.count();
        let totals = (0..count)
            .map(|index| {
                self.series
                    .iter()
                    .map(|series| series.get(index).copied().unwrap_or(0.0))
                    .sum::<f64>()
            })
            .collect::<Vec<_>>();
        self.series
            .iter()
            .map(|series| {
                (0..count)
                    .map(|index| {
                        let total = totals[index];
                        if total.abs() > f64::EPSILON {
                            series.get(index).copied().unwrap_or(0.0) / total * 100.0
                        } else {
                            0.0
                        }
                    })
                    .collect()
            })
            .collect()
    }
}

impl PlotItem for StackedArea {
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
        let count = self.count();
        if count == 0 {
            return None;
        }
        let mut max = 0.0_f64;
        let mut lower = vec![0.0; count];
        for series in &self.scaled_series() {
            for index in 0..count {
                lower[index] += series.get(index).copied().unwrap_or(0.0);
                max = max.max(lower[index]);
            }
        }
        Some(PlotBounds::new(
            0.0,
            (count - 1) as f64,
            0.0,
            if self.normalized { 100.0 } else { max },
        ))
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let count = self.count();
        if count < 2 {
            return;
        }
        let upper = self.cumulative();
        let mut lower = vec![0.0_f64; count];
        for (series_index, upper) in upper.iter().enumerate() {
            let mut points = Vec::with_capacity(count * 2);
            for index in 0..count {
                let x = index as f64;
                let p = transform.position_from_point(crate::PlotPoint::new(x, lower[index]));
                points.push(p);
            }
            for index in (0..count).rev() {
                let x = index as f64;
                let p = transform.position_from_point(crate::PlotPoint::new(x, upper[index]));
                points.push(p);
            }
            let color = self
                .colors
                .get(series_index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: None,
            });
            lower.clone_from(upper);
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
        let count = self.count();
        if count == 0 {
            return None;
        }
        let index = data.x.round().clamp(0.0, (count - 1) as f64) as usize;
        let upper = self.cumulative();
        let mut lower = 0.0;
        for (series_index, upper) in upper.iter().enumerate() {
            let low = lower;
            let high = upper.get(index).copied().unwrap_or(lower);
            if data.y >= low && data.y <= high {
                let label = format!(
                    "{}: series={series_index}, x={}, y={:.3}",
                    self.name.as_deref().unwrap_or("stacked area"),
                    index,
                    high
                );
                let point = crate::PlotPoint::new(index as f64, (low + high) * 0.5);
                return Some(PlotHit {
                    point,
                    screen: transform.position_from_point(point),
                    label,
                });
            }
            lower = high;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `normalized_area_uses_percent_scale` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn normalized_area_uses_percent_scale() {
        let area = StackedArea::new(vec![vec![1.0, 2.0], vec![1.0, 2.0]]).normalized(true);
        let bounds = area.bounds().unwrap();
        assert_eq!(bounds.max_y, 100.0);
        assert_eq!(
            area.scaled_series(),
            vec![vec![50.0, 50.0], vec![50.0, 50.0]]
        );
    }
}
