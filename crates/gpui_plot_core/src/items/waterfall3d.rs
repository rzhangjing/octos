//! 3D 瀑布图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    matrix::Matrix,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

use super::{
    axes3d::push_matrix_axes_for_item,
    scatter3d::{lerp_color, project_value},
};

/// 3D 瀑布图：矩阵每一行是一条从基线升起的带状曲线。
pub struct Waterfall3D {
    matrix: Matrix,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
}

impl Waterfall3D {
    /// 创建 3D 瀑布图。
    /// 输入：`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            name: None,
            low_color: Color32::from_rgb(42, 96, 170),
            high_color: Color32::from_rgb(140, 214, 255),
            yaw: -0.65,
            pitch: 0.55,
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

    /// 设置相机角度。
    /// 输入：`self`、`yaw`、`pitch`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn camera(mut self, yaw: f32, pitch: f32) -> Self {
        self.yaw = yaw;
        self.pitch = pitch;
        self
    }

    /// 功能：Z范围（`z_range`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn z_range(&self) -> Option<(f64, f64)> {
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

impl PlotItem for Waterfall3D {
    fn draw_axes_3d(
        &self,
        transform: &PlotTransform,
        style: Axes3DStyle,
        shapes: &mut Vec<PlotShape>,
    ) {
        push_matrix_axes_for_item(&self.matrix, self.yaw, self.pitch, transform, style, shapes);
    }

    /// 功能：判断是否三维（`is_3d`）。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn is_3d(&self) -> bool {
        true
    }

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
        Some(self.low_color)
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
        self.z_range()?;
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut closest: Option<(f32, usize, usize, f64, crate::PlotPoint, emath::Pos2)> = None;
        for row in 0..self.matrix.rows() {
            for column in 0..self.matrix.columns() {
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
                let Some((x, y, _)) =
                    project_value(&self.matrix, row, column, value, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let screen = emath::pos2(x, y);
                let distance = cursor.distance(screen);
                if distance <= radius && closest.as_ref().is_none_or(|current| distance < current.0)
                {
                    let point = crate::PlotPoint::new(
                        self.matrix.x.get(column).copied().unwrap_or(column as f64),
                        self.matrix.y.get(row).copied().unwrap_or(row as f64),
                    );
                    closest = Some((distance, row, column, value, point, screen));
                }
            }
        }
        closest.map(|(_, row, column, value, point, screen)| PlotHit {
            point,
            screen,
            label: format!("row {} col {}: {:.2}", row + 1, column + 1, value),
        })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min_z, max_z)) = self.z_range() else {
            return;
        };
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows == 0 || columns < 2 {
            return;
        }
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut ribbons = Vec::new();
        for row in 0..rows {
            let mut top = Vec::with_capacity(columns);
            let mut bottom = Vec::with_capacity(columns);
            let mut depths = Vec::with_capacity(columns);
            for column in 0..columns {
                let Some(value) = self
                    .matrix
                    .z
                    .get(row)
                    .and_then(|values| values.get(column))
                    .copied()
                else {
                    continue;
                };
                if !value.is_finite() {
                    continue;
                }
                let Some((tx, ty, td)) =
                    project_value(&self.matrix, row, column, value, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let Some((bx, by, _)) =
                    project_value(&self.matrix, row, column, min_z, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                top.push(emath::pos2(tx, ty));
                bottom.push(emath::pos2(bx, by));
                depths.push(td);
            }
            if top.len() < 2 {
                continue;
            }
            bottom.reverse();
            let mut points = top;
            points.extend(bottom);
            let depth = depths.iter().sum::<f32>() / depths.len() as f32;
            let t = if rows > 1 {
                row as f32 / (rows - 1) as f32
            } else {
                0.0
            };
            ribbons.push((
                depth,
                points,
                lerp_color(self.low_color, self.high_color, t),
            ));
        }
        ribbons.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, points, color) in ribbons {
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(35, 35, 35))),
            });
        }
        let _ = max_z;
    }
}
