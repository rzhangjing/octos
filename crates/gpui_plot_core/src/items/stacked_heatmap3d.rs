//! 3D 堆叠热图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    matrix::Matrix,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

use super::{axes3d::push_matrix_axes_for_item, scatter3d::project_xyz};

/// 多个热图平面沿 Z 轴堆叠。
pub struct StackedHeatmap3D {
    layers: Vec<Matrix>,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    surface: bool,
}

impl StackedHeatmap3D {
    /// 创建 3D 堆叠热图。
    /// 输入：`layers`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(layers: Vec<Matrix>) -> Self {
        Self {
            layers,
            name: None,
            low_color: Color32::from_rgb(24, 38, 64),
            high_color: Color32::from_rgb(100, 190, 255),
            yaw: -0.65,
            pitch: 0.55,
            surface: false,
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

    /// 是否以无网格曲面形式显示。
    /// 输入：`self`、`surface`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn surface(mut self, surface: bool) -> Self {
        self.surface = surface;
        self
    }

    /// 功能：范围集合（`ranges`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn ranges(&self) -> Option<(f64, f64, f64, f64, f64, f64)> {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for layer in &self.layers {
            for x in &layer.x {
                min_x = min_x.min(*x);
                max_x = max_x.max(*x);
            }
            for y in &layer.y {
                min_y = min_y.min(*y);
                max_y = max_y.max(*y);
            }
            for row in &layer.z {
                for value in row.iter().copied().filter(|value| value.is_finite()) {
                    min_z = min_z.min(value);
                    max_z = max_z.max(value);
                }
            }
        }
        if min_x.is_finite() && min_y.is_finite() && min_z.is_finite() {
            Some((min_x, max_x, min_y, max_y, min_z, max_z))
        } else {
            None
        }
    }
}

impl PlotItem for StackedHeatmap3D {
    fn draw_axes_3d(
        &self,
        transform: &PlotTransform,
        style: Axes3DStyle,
        shapes: &mut Vec<PlotShape>,
    ) {
        let Some((min_x, max_x, min_y, max_y, _, _)) = self.ranges() else {
            return;
        };
        if self.layers.is_empty() {
            return;
        }
        let matrix = Matrix::with_xy(
            vec![vec![0.0, self.layers.len() as f64]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        push_matrix_axes_for_item(&matrix, self.yaw, self.pitch, transform, style, shapes);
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
        let (min_x, max_x, min_y, max_y, _, _) = self.ranges()?;
        if self.layers.is_empty() {
            return None;
        }
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let matrix = Matrix::with_xy(
            vec![vec![0.0, self.layers.len() as f64]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        let mut closest: Option<(f32, usize, usize, usize, f64, crate::PlotPoint, emath::Pos2)> =
            None;
        for (layer_index, layer) in self.layers.iter().enumerate() {
            for row in 0..layer.rows() {
                for column in 0..layer.columns() {
                    let Some(value) = layer
                        .z
                        .get(row)
                        .and_then(|values| values.get(column))
                        .copied()
                        .filter(|value| value.is_finite())
                    else {
                        continue;
                    };
                    let x = layer.x.get(column).copied().unwrap_or(column as f64);
                    let y = layer.y.get(row).copied().unwrap_or(row as f64);
                    let Some((sx, sy, _)) =
                        project_xyz(&matrix, x, y, layer_index as f64, rect, scale, yaw, pitch)
                    else {
                        continue;
                    };
                    let screen = emath::pos2(sx, sy);
                    let distance = cursor.distance(screen);
                    if distance <= radius
                        && closest.as_ref().is_none_or(|current| distance < current.0)
                    {
                        closest = Some((
                            distance,
                            layer_index,
                            row,
                            column,
                            value,
                            crate::PlotPoint::new(x, y),
                            screen,
                        ));
                    }
                }
            }
        }
        closest.map(|(_, layer, row, column, value, point, screen)| PlotHit {
            point,
            screen,
            label: format!(
                "layer {} row {} col {}: {:.2}",
                layer + 1,
                row + 1,
                column + 1,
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
        let Some((min_x, max_x, min_y, max_y, min_z, max_z)) = self.ranges() else {
            return;
        };
        if self.layers.is_empty() {
            return;
        }
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let matrix = Matrix::with_xy(
            vec![vec![0.0, self.layers.len() as f64]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        let mut faces = Vec::new();
        for (layer_index, layer) in self.layers.iter().enumerate() {
            let z = layer_index as f64;
            for row in 0..layer.rows() {
                for column in 0..layer.columns() {
                    let Some(value) = layer
                        .z
                        .get(row)
                        .and_then(|values| values.get(column))
                        .copied()
                        .filter(|value| value.is_finite())
                    else {
                        continue;
                    };
                    let x0 = layer.x.get(column).copied().unwrap_or(column as f64);
                    let x1 = layer
                        .x
                        .get(column + 1)
                        .copied()
                        .unwrap_or((column + 1) as f64);
                    let y0 = layer.y.get(row).copied().unwrap_or(row as f64);
                    let y1 = layer.y.get(row + 1).copied().unwrap_or((row + 1) as f64);
                    let corners = [
                        project_xyz(&matrix, x0, y0, z, rect, scale, yaw, pitch),
                        project_xyz(&matrix, x1, y0, z, rect, scale, yaw, pitch),
                        project_xyz(&matrix, x1, y1, z, rect, scale, yaw, pitch),
                        project_xyz(&matrix, x0, y1, z, rect, scale, yaw, pitch),
                    ];
                    let Some(points) = corners.into_iter().collect::<Option<Vec<_>>>() else {
                        continue;
                    };
                    let t = if max_z > min_z {
                        ((value - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    let depth = points.iter().map(|(_, _, depth)| *depth).sum::<f32>() * 0.25;
                    faces.push((
                        depth,
                        points
                            .iter()
                            .map(|(x, y, _)| emath::pos2(*x, *y))
                            .collect::<Vec<_>>(),
                        lerp_color(self.low_color, self.high_color, t),
                    ));
                }
            }
        }
        faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, points, color) in faces {
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: if self.surface {
                    None
                } else {
                    Some(PlotStroke::new(0.3, Color32::from_rgb(35, 35, 35)))
                },
            });
        }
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
