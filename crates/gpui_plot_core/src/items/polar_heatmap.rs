//! 极坐标热图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    matrix::Matrix,
    shape::PlotShape,
    transform::PlotTransform,
};

/// 极坐标热图；矩阵行是径向环，列是角度扇区。
pub struct PolarHeatmap {
    matrix: Matrix,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
}

impl PolarHeatmap {
    /// 创建极坐标热图。
    /// 输入：`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            name: None,
            low_color: Color32::from_rgb(24, 38, 64),
            high_color: Color32::from_rgb(100, 190, 255),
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

    /// 功能：范围（`range`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn range(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for row in &self.matrix.z {
            for value in row.iter().copied().filter(|value| value.is_finite()) {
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

impl PlotItem for PolarHeatmap {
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
        None
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max)) = self.range() else {
            return;
        };
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows == 0 || columns == 0 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let step = std::f32::consts::TAU / columns as f32;
        for row in 0..rows {
            let inner = radius * row as f32 / rows as f32;
            let outer = radius * (row + 1) as f32 / rows as f32;
            for column in 0..columns {
                let Some(value) = self
                    .matrix
                    .z
                    .get(row)
                    .and_then(|values| values.get(column))
                    .copied()
                    .filter(|value| value.is_finite())
                else {
                    continue;
                };
                let start = column as f32 * step;
                let end = start + step;
                let t = if max > min {
                    ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                let color = lerp_color(self.low_color, self.high_color, t);
                let segments = 6usize;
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
                    fill: Some(color),
                    stroke: None,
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
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.4;
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows == 0 || columns == 0 || span <= 0.0 {
            return None;
        }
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
        let row = ((distance / span) * rows as f32).floor() as usize;
        let column = ((angle / std::f32::consts::TAU) * columns as f32).floor() as usize;
        let value = self.matrix.z.get(row)?.get(column).copied()?;
        if !value.is_finite() {
            return None;
        }
        let label = format!(
            "{}: row={row}, col={column}, value={value:.3}",
            self.name.as_deref().unwrap_or("polar heatmap")
        );
        Some(PlotHit {
            point: crate::PlotPoint::new(column as f64, row as f64),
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
