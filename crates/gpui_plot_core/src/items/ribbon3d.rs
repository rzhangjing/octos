//! 3D 缎带图。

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
    scatter3d::{lerp_color, project_xyz},
};

/// 3D 缎带图：矩阵每一行沿 X 方向形成一条有宽度的带。
pub struct Ribbon3D {
    matrix: Matrix,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    width: f64,
}

impl Ribbon3D {
    /// 创建 3D 缎带图。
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
            width: 0.35,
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

    /// 设置缎带宽度比例。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width.clamp(0.05, 1.0);
        self
    }
}

impl PlotItem for Ribbon3D {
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
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows == 0 || columns == 0 {
            return None;
        }
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut closest: Option<(f32, usize, usize, f64, crate::PlotPoint, emath::Pos2)> = None;
        for row in 0..rows {
            let y = self.matrix.y.get(row).copied().unwrap_or(row as f64);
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
                let x = self.matrix.x.get(column).copied().unwrap_or(column as f64);
                let Some((sx, sy, _)) =
                    project_xyz(&self.matrix, x, y, value, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let screen = emath::pos2(sx, sy);
                let distance = cursor.distance(screen);
                if distance <= radius && closest.as_ref().is_none_or(|current| distance < current.0)
                {
                    closest = Some((
                        distance,
                        row,
                        column,
                        value,
                        crate::PlotPoint::new(x, y),
                        screen,
                    ));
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
        let y_values = &self.matrix.y;
        let dy = if y_values.len() > 1 {
            let min = y_values.iter().copied().reduce(f64::min).unwrap_or(0.0);
            let max = y_values.iter().copied().reduce(f64::max).unwrap_or(0.0);
            (max - min) / (y_values.len() - 1) as f64
        } else {
            1.0
        };
        let mut quads = Vec::new();
        for row in 0..rows {
            let y = y_values.get(row).copied().unwrap_or(row as f64);
            let half = dy * 0.5 * self.width;
            let t = if rows > 1 {
                row as f32 / (rows - 1) as f32
            } else {
                0.0
            };
            let color = lerp_color(self.low_color, self.high_color, t);
            for column in 0..columns - 1 {
                let Some(z0) = self
                    .matrix
                    .z
                    .get(row)
                    .and_then(|values| values.get(column))
                    .copied()
                else {
                    continue;
                };
                let Some(z1) = self
                    .matrix
                    .z
                    .get(row)
                    .and_then(|values| values.get(column + 1))
                    .copied()
                else {
                    continue;
                };
                let x0 = self.matrix.x.get(column).copied().unwrap_or(column as f64);
                let x1 = self
                    .matrix
                    .x
                    .get(column + 1)
                    .copied()
                    .unwrap_or((column + 1) as f64);
                let Some(a) = project_xyz(&self.matrix, x0, y - half, z0, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let Some(b) = project_xyz(&self.matrix, x0, y + half, z0, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let Some(c) = project_xyz(&self.matrix, x1, y + half, z1, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let Some(d) = project_xyz(&self.matrix, x1, y - half, z1, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let depth = (a.2 + b.2 + c.2 + d.2) * 0.25;
                quads.push((
                    depth,
                    vec![
                        emath::pos2(a.0, a.1),
                        emath::pos2(b.0, b.1),
                        emath::pos2(c.0, c.1),
                        emath::pos2(d.0, d.1),
                    ],
                    color,
                ));
            }
        }
        quads.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, points, color) in quads {
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(35, 35, 35))),
            });
        }
    }
}
