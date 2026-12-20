//! Stiff 水化学图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// Stiff 图；每个样本一条水平多边形。
pub struct Stiff {
    samples: Vec<Vec<f64>>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl Stiff {
    /// 创建 Stiff 图。
    /// 输入：`samples`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(samples: Vec<Vec<f64>>) -> Self {
        Self {
            samples,
            labels: Vec::new(),
            name: None,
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

    /// 设置样本标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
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
}

impl PlotItem for Stiff {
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
        if self.samples.is_empty() {
            return None;
        }
        Some(PlotBounds::new(-4.0, 4.0, 0.0, self.samples.len() as f64))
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
        self.samples
            .iter()
            .enumerate()
            .flat_map(|(sample_index, sample)| {
                let max = sample
                    .iter()
                    .copied()
                    .filter(|value| value.is_finite())
                    .map(f64::abs)
                    .fold(0.0_f64, f64::max)
                    .max(f64::EPSILON);
                let baseline = sample_index as f64 + 0.5;
                let positions = sample.len();
                sample
                    .iter()
                    .copied()
                    .enumerate()
                    .map(move |(index, value)| {
                        let x = if positions == 1 {
                            0.0
                        } else {
                            -4.0 + 8.0 * index as f64 / (positions - 1) as f64
                        };
                        let y = if value.is_finite() {
                            value.abs() / max * 0.42
                        } else {
                            0.0
                        };
                        (
                            sample_index,
                            index,
                            value,
                            crate::PlotPoint::new(x, baseline + y),
                        )
                    })
            })
            .filter_map(|(sample_index, index, value, point)| {
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((
                    distance,
                    sample_index,
                    index,
                    value,
                    point,
                    screen,
                ))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, sample_index, index, value, point, screen)| PlotHit {
                point,
                screen,
                label: format!(
                    "sample {} point {}: {:.2}",
                    sample_index + 1,
                    index + 1,
                    value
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
        for (sample_index, sample) in self.samples.iter().enumerate() {
            if sample.len() < 2 {
                continue;
            }
            let max = sample
                .iter()
                .copied()
                .filter(|value| value.is_finite())
                .map(f64::abs)
                .fold(0.0_f64, f64::max)
                .max(f64::EPSILON);
            let baseline = sample_index as f64 + 0.5;
            let positions = sample.len();
            let mut upper = Vec::new();
            let mut lower = Vec::new();
            for (index, value) in sample.iter().copied().enumerate() {
                let x = if positions == 1 {
                    0.0
                } else {
                    -4.0 + 8.0 * index as f64 / (positions - 1) as f64
                };
                let y = if value.is_finite() {
                    value.abs() / max * 0.42
                } else {
                    0.0
                };
                upper.push(transform.position_from_point(crate::PlotPoint::new(x, baseline + y)));
                lower.push(transform.position_from_point(crate::PlotPoint::new(x, baseline - y)));
            }
            let baseline_start =
                transform.position_from_point(crate::PlotPoint::new(-4.0, baseline));
            let baseline_end = transform.position_from_point(crate::PlotPoint::new(4.0, baseline));
            shapes.push(PlotShape::Line {
                points: vec![baseline_start, baseline_end],
                stroke: PlotStroke::new(0.5, Color32::from_rgb(90, 90, 90)),
            });
            let mut points = upper;
            points.extend(lower.into_iter().rev());
            let color = self
                .colors
                .get(sample_index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(Color32::from_rgba_unmultiplied(
                    color.to_array()[0],
                    color.to_array()[1],
                    color.to_array()[2],
                    180,
                )),
                stroke: Some(PlotStroke::new(0.8, color)),
            });
            if let Some(label) = self.labels.get(sample_index) {
                let position = transform.position_from_point(crate::PlotPoint::new(-4.0, baseline));
                shapes.push(PlotShape::Text {
                    position: emath::pos2(position.x - 6.0, position.y),
                    text: label.clone(),
                    color: Color32::from_rgb(220, 220, 220),
                    size: 10.0,
                    align: TextAlign::Right,
                });
            }
        }
    }
}
