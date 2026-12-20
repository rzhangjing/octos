//! 平行坐标图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 平行坐标图。
pub struct Parallel {
    series: Vec<Vec<f64>>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Parallel {
    /// 创建平行坐标图。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            labels: Vec::new(),
            name: None,
            colors: vec![
                Color32::from_rgba_unmultiplied(79, 143, 247, 140),
                Color32::from_rgba_unmultiplied(78, 201, 176, 140),
                Color32::from_rgba_unmultiplied(206, 145, 120, 140),
                Color32::from_rgba_unmultiplied(197, 134, 192, 140),
                Color32::from_rgba_unmultiplied(220, 220, 170, 140),
                Color32::from_rgba_unmultiplied(244, 135, 113, 140),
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

    /// 设置轴标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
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

    /// 轴数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn axis_count(&self) -> usize {
        self.series.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// Y 范围。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn y_range(&self) -> Option<(f64, f64)> {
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
}

impl PlotItem for Parallel {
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
        let axes = self.axis_count();
        if axes < 2 {
            return None;
        }
        let (min, max) = self.y_range()?;
        Some(PlotBounds::new(0.0, (axes - 1) as f64, min, max))
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let axes = self.axis_count();
        if axes < 2 {
            return;
        }
        for axis in 0..axes {
            let x = axis as f64;
            let top =
                transform.position_from_point(crate::PlotPoint::new(x, transform.bounds().max_y));
            let bottom =
                transform.position_from_point(crate::PlotPoint::new(x, transform.bounds().min_y));
            shapes.push(PlotShape::Line {
                points: vec![top, bottom],
                stroke: PlotStroke::new(1.0, Color32::from_rgb(70, 70, 70)),
            });
            if let Some(label) = self.labels.get(axis) {
                shapes.push(PlotShape::Text {
                    position: emath::pos2(top.x, top.y - 6.0),
                    text: label.clone(),
                    color: Color32::from_rgb(212, 212, 212),
                    size: 11.0,
                    align: TextAlign::Center,
                });
            }
        }
        for (series_index, values) in self.series.iter().enumerate() {
            let color = self
                .colors
                .get(series_index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgba_unmultiplied(79, 143, 247, 140));
            let points = values
                .iter()
                .enumerate()
                .filter(|(_, value)| value.is_finite())
                .map(|(axis, value)| {
                    transform.position_from_point(crate::PlotPoint::new(axis as f64, *value))
                })
                .collect::<Vec<_>>();
            if points.len() >= 2 {
                shapes.push(PlotShape::Line {
                    points,
                    stroke: PlotStroke::new(1.0, color),
                });
            }
        }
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
        let mut best: Option<(f32, PlotHit)> = None;
        for (series_index, values) in self.series.iter().enumerate() {
            for (axis, value) in values.iter().copied().enumerate() {
                if !value.is_finite() {
                    continue;
                }
                let point = crate::PlotPoint::new(axis as f64, value);
                let screen = transform.position_from_point(point);
                let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
                if distance > radius {
                    continue;
                }
                let label = format!(
                    "{}: series={series_index}, axis={axis}, value={value:.3}",
                    self.name.as_deref().unwrap_or("parallel")
                );
                let hit = PlotHit {
                    point,
                    screen,
                    label,
                };
                if best
                    .as_ref()
                    .is_none_or(|(best_distance, _)| distance < *best_distance)
                {
                    best = Some((distance, hit));
                }
            }
        }
        best.map(|(_, hit)| hit)
    }
}
