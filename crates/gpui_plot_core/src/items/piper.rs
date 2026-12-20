//! Piper 三线图（简化版：两个三元三角形 + 中间菱形）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// Piper 图；每行 6 个离子值：Ca, Mg, NaK, HCO3, SO4, Cl。
pub struct Piper {
    samples: Vec<Vec<f64>>,
    name: Option<String>,
    color: Color32,
}

impl Piper {
    /// 创建 Piper 图。
    /// 输入：`samples`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(samples: Vec<Vec<f64>>) -> Self {
        Self {
            samples,
            name: None,
            color: Color32::from_rgb(79, 143, 247),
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

    /// 设置样本颜色。
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }
}

impl PlotItem for Piper {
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
        Some(self.color)
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        Some(PlotBounds::new(0.0, 2.0, 0.0, 1.9))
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
        let mut candidates = Vec::new();
        for (index, sample) in self.samples.iter().enumerate() {
            if sample.len() < 6 {
                continue;
            }
            let cations = sample[0] + sample[1] + sample[2];
            if cations > f64::EPSILON {
                let weights = [
                    sample[0] / cations,
                    sample[1] / cations,
                    sample[2] / cations,
                ];
                let point = barycentric(
                    crate::PlotPoint::new(0.0, 0.0),
                    crate::PlotPoint::new(1.0, 0.0),
                    crate::PlotPoint::new(0.5, 0.866),
                    weights,
                );
                candidates.push((index, point));
            }
            let anions = sample[3] + sample[4] + sample[5];
            if anions > f64::EPSILON {
                let weights = [sample[3] / anions, sample[4] / anions, sample[5] / anions];
                let point = barycentric(
                    crate::PlotPoint::new(2.0, 0.0),
                    crate::PlotPoint::new(1.0, 0.0),
                    crate::PlotPoint::new(1.5, 0.866),
                    weights,
                );
                candidates.push((index, point));
            }
            let total = cations + anions;
            if total > f64::EPSILON {
                let u = (sample[0] + sample[1]) / total;
                let v = (sample[3] + sample[4]) / total;
                candidates.push((
                    index,
                    crate::PlotPoint::new(1.0 + (u - 0.5) * 0.8, 0.866 + v * 0.8),
                ));
            }
        }
        candidates
            .into_iter()
            .filter_map(|(index, point)| {
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, index, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, index, point, screen)| {
                let sample = &self.samples[index];
                PlotHit {
                    point,
                    screen,
                    label: format!(
                        "sample {}: Ca {:.1} Mg {:.1} NaK {:.1} / HCO3 {:.1} SO4 {:.1} Cl {:.1}",
                        index + 1,
                        sample[0],
                        sample[1],
                        sample[2],
                        sample[3],
                        sample[4],
                        sample[5]
                    ),
                }
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let outline = Color32::from_rgb(120, 120, 130);
        let left = [
            crate::PlotPoint::new(0.0, 0.0),
            crate::PlotPoint::new(1.0, 0.0),
            crate::PlotPoint::new(0.5, 0.866),
            crate::PlotPoint::new(0.0, 0.0),
        ];
        let right = [
            crate::PlotPoint::new(2.0, 0.0),
            crate::PlotPoint::new(1.0, 0.0),
            crate::PlotPoint::new(1.5, 0.866),
            crate::PlotPoint::new(2.0, 0.0),
        ];
        let diamond = [
            crate::PlotPoint::new(1.0, 0.866),
            crate::PlotPoint::new(0.5, 1.366),
            crate::PlotPoint::new(1.0, 1.866),
            crate::PlotPoint::new(1.5, 1.366),
            crate::PlotPoint::new(1.0, 0.866),
        ];
        for points in [left.as_slice(), right.as_slice(), diamond.as_slice()] {
            shapes.push(PlotShape::Line {
                points: points
                    .iter()
                    .map(|point| transform.position_from_point(*point))
                    .collect(),
                stroke: PlotStroke::new(1.0, outline),
            });
        }
        for (index, label) in ["Ca", "Mg", "NaK"].iter().enumerate() {
            let position =
                transform.position_from_point(crate::PlotPoint::new(0.0 + index as f64 * 0.5, 0.0));
            shapes.push(PlotShape::Text {
                position,
                text: (*label).to_owned(),
                color: Color32::from_rgb(210, 210, 210),
                size: 10.0,
                align: TextAlign::Center,
            });
        }
        for (index, label) in ["HCO3", "SO4", "Cl"].iter().enumerate() {
            let position =
                transform.position_from_point(crate::PlotPoint::new(2.0 - index as f64 * 0.5, 0.0));
            shapes.push(PlotShape::Text {
                position,
                text: (*label).to_owned(),
                color: Color32::from_rgb(210, 210, 210),
                size: 10.0,
                align: TextAlign::Center,
            });
        }
        for sample in &self.samples {
            if sample.len() < 6 {
                continue;
            }
            let cations = sample[0] + sample[1] + sample[2];
            if cations > f64::EPSILON {
                let weights = [
                    sample[0] / cations,
                    sample[1] / cations,
                    sample[2] / cations,
                ];
                let point = barycentric(
                    crate::PlotPoint::new(0.0, 0.0),
                    crate::PlotPoint::new(1.0, 0.0),
                    crate::PlotPoint::new(0.5, 0.866),
                    weights,
                );
                shapes.push(PlotShape::Circle {
                    center: transform.position_from_point(point),
                    radius: 3.0,
                    fill: self.color,
                    stroke: None,
                });
            }
            let anions = sample[3] + sample[4] + sample[5];
            if anions > f64::EPSILON {
                let weights = [sample[3] / anions, sample[4] / anions, sample[5] / anions];
                let point = barycentric(
                    crate::PlotPoint::new(2.0, 0.0),
                    crate::PlotPoint::new(1.0, 0.0),
                    crate::PlotPoint::new(1.5, 0.866),
                    weights,
                );
                shapes.push(PlotShape::Circle {
                    center: transform.position_from_point(point),
                    radius: 3.0,
                    fill: self.color,
                    stroke: None,
                });
            }
            let total = cations + anions;
            if total > f64::EPSILON {
                let u = (sample[0] + sample[1]) / total;
                let v = (sample[3] + sample[4]) / total;
                let point = crate::PlotPoint::new(1.0 + (u - 0.5) * 0.8, 0.866 + v * 0.8);
                shapes.push(PlotShape::Circle {
                    center: transform.position_from_point(point),
                    radius: 3.0,
                    fill: self.color,
                    stroke: None,
                });
            }
        }
    }
}

/// 功能：处理 barycentric 相关逻辑（`barycentric`）。
/// 输入：无。
/// 返回：无返回值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn barycentric(
    a: crate::PlotPoint,
    b: crate::PlotPoint,
    c: crate::PlotPoint,
    weights: [f64; 3],
) -> crate::PlotPoint {
    crate::PlotPoint::new(
        a.x * weights[0] + b.x * weights[1] + c.x * weights[2],
        a.y * weights[0] + b.y * weights[1] + c.y * weights[2],
    )
}
