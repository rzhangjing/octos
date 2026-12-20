//! 风向玫瑰图 / Windrose。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    matrix::Matrix,
    shape::PlotShape,
    transform::PlotTransform,
};

/// 风向玫瑰图；矩阵列是方向，行是速度分段。
pub struct Windrose {
    matrix: Matrix,
    name: Option<String>,
    colors: Vec<Color32>,
    gap: f32,
}

impl Windrose {
    /// 创建风向玫瑰图。
    /// 输入：`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            gap: 0.05,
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

    /// 设置方向扇区之间的间隙。
    /// 输入：`self`、`gap`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.clamp(0.0, 0.5);
        self
    }

    /// 功能：最大总计（`max_total`）。
    /// 输入：`self`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn max_total(&self) -> f64 {
        let columns = self.matrix.columns();
        (0..columns)
            .map(|column| {
                (0..self.matrix.rows())
                    .filter_map(|row| {
                        self.matrix
                            .z
                            .get(row)
                            .and_then(|values| values.get(column))
                            .copied()
                            .filter(|value| value.is_finite() && *value > 0.0)
                    })
                    .sum::<f64>()
            })
            .fold(0.0_f64, f64::max)
    }
}

impl PlotItem for Windrose {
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
        None
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let columns = self.matrix.columns();
        let rows = self.matrix.rows();
        if columns == 0 || rows == 0 {
            return;
        }
        let max_total = self.max_total();
        if max_total <= 0.0 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let step = std::f32::consts::TAU / columns as f32;
        for column in 0..columns {
            let start = column as f32 * step + step * self.gap * 0.5;
            let end = (column + 1) as f32 * step - step * self.gap * 0.5;
            let mut base = 0.0;
            for row in 0..rows {
                let Some(value) = self
                    .matrix
                    .z
                    .get(row)
                    .and_then(|values| values.get(column))
                    .copied()
                    .filter(|value| value.is_finite() && *value > 0.0)
                else {
                    continue;
                };
                let inner = radius * (base / max_total) as f32;
                let outer = radius * ((base + value) / max_total) as f32;
                base += value;
                let segments = 8usize;
                let mut points = Vec::with_capacity(segments * 2 + 2);
                for segment in 0..=segments {
                    let angle = start + (end - start) * segment as f32 / segments as f32;
                    points.push(emath::pos2(
                        center.x + outer * angle.cos(),
                        center.y - outer * angle.sin(),
                    ));
                }
                for segment in (0..=segments).rev() {
                    let angle = start + (end - start) * segment as f32 / segments as f32;
                    points.push(emath::pos2(
                        center.x + inner * angle.cos(),
                        center.y - inner * angle.sin(),
                    ));
                }
                shapes.push(PlotShape::Polygon {
                    points,
                    fill: Some(
                        self.colors
                            .get(row % self.colors.len().max(1))
                            .copied()
                            .unwrap_or(Color32::from_rgb(79, 143, 247)),
                    ),
                    stroke: Some(crate::shape::PlotStroke::new(
                        0.5,
                        Color32::from_rgb(40, 40, 40),
                    )),
                });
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
        let columns = self.matrix.columns();
        let rows = self.matrix.rows();
        let max_total = self.max_total();
        if columns == 0 || rows == 0 || max_total <= 0.0 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.4;
        let dx = cursor.x - center.x;
        let dy = cursor.y - center.y;
        let distance = dx.hypot(dy);
        if distance > span {
            return None;
        }
        let mut angle = (-dy).atan2(dx);
        if angle < 0.0 {
            angle += std::f32::consts::TAU;
        }
        let step = std::f32::consts::TAU / columns as f32;
        let column = (angle / step).floor() as usize;
        let column = column.min(columns - 1);
        let mut base = 0.0;
        for row in 0..rows {
            let Some(value) = self
                .matrix
                .z
                .get(row)
                .and_then(|values| values.get(column))
                .copied()
                .filter(|value| value.is_finite() && *value > 0.0)
            else {
                continue;
            };
            let inner = span * (base / max_total) as f32;
            let outer = span * ((base + value) / max_total) as f32;
            if distance >= inner && distance <= outer {
                let label = format!(
                    "{}: direction={column}, bin={row}, value={value:.3}",
                    self.name.as_deref().unwrap_or("windrose")
                );
                return Some(PlotHit {
                    point: crate::PlotPoint::new(column as f64, row as f64),
                    screen: cursor,
                    label,
                });
            }
            base += value;
        }
        None
    }
}
