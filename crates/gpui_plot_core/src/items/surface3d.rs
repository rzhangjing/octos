//! 3D 彩色曲面图。

use ecolor::Color32;
use emath::pos2;

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    matrix::Matrix,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

use super::{axes3d::push_matrix_axes_for_item, scatter3d::project_xyz};

/// 3D 彩色曲面。
pub struct Surface3D {
    matrix: Matrix,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    wireframe: bool,
    filled: bool,
    projection: bool,
    shaded: bool,
    opacity: f32,
}

impl Surface3D {
    /// 创建 3D 曲面。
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
            yaw: -0.65,
            pitch: 0.55,
            wireframe: true,
            filled: true,
            projection: false,
            shaded: false,
            opacity: 1.0,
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

    /// 是否显示网格线。
    /// 输入：`self`、`wireframe`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn wireframe(mut self, wireframe: bool) -> Self {
        self.wireframe = wireframe;
        self
    }

    /// 是否填充曲面；关闭后得到 3D Wireframe。
    /// 输入：`self`、`filled`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    /// 是否在底面绘制彩色投影。
    /// 输入：`self`、`projection`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn projection(mut self, projection: bool) -> Self {
        self.projection = projection;
        self
    }

    /// 是否启用简单的方向光照。
    /// 输入：`self`、`shaded`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn shaded(mut self, shaded: bool) -> Self {
        self.shaded = shaded;
        self
    }

    /// 设置曲面不透明度。
    /// 输入：`self`、`opacity`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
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

    /// 功能：投影（`project`）。
    /// 输入：`self`、`row`、`column`、`rect`、`scale`、`yaw`、`pitch`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn project(
        &self,
        row: usize,
        column: usize,
        rect: emath::Rect,
        scale: f32,
        yaw: f32,
        pitch: f32,
    ) -> Option<(f32, f32, f32)> {
        let value = *self.matrix.z.get(row)?.get(column)?;
        if !value.is_finite() {
            return None;
        }
        let x = self.matrix.x.get(column).copied().unwrap_or(column as f64);
        let y = self.matrix.y.get(row).copied().unwrap_or(row as f64);
        let (min_x, max_x) = (
            self.matrix.x.iter().copied().fold(f64::INFINITY, f64::min),
            self.matrix
                .x
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max),
        );
        let (min_y, max_y) = (
            self.matrix.y.iter().copied().fold(f64::INFINITY, f64::min),
            self.matrix
                .y
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max),
        );
        let (min_z, max_z) = self.z_range()?;
        let span = |min: f64, max: f64, value: f64| {
            if max > min {
                ((value - min) / (max - min)) as f32 * 2.0 - 1.0
            } else {
                0.0
            }
        };
        let nx = span(min_x, max_x, x);
        let ny = span(min_y, max_y, y);
        let nz = span(min_z, max_z, value);
        let (sin_yaw, cos_yaw) = yaw.sin_cos();
        let (sin_pitch, cos_pitch) = pitch.sin_cos();
        let rx = nx * cos_yaw - ny * sin_yaw;
        let ry = nx * sin_yaw + ny * cos_yaw;
        let ry2 = ry * cos_pitch - nz * sin_pitch;
        let rz2 = ry * sin_pitch + nz * cos_pitch;
        let center = rect.center();
        Some((center.x + rx * scale, center.y - ry2 * scale, rz2))
    }
}

impl PlotItem for Surface3D {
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
        let Some((min_z, max_z)) = self.z_range() else {
            return;
        };
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows < 2 || columns < 2 {
            return;
        }
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        if self.projection {
            for row in 0..rows - 1 {
                for column in 0..columns - 1 {
                    let x0 = self.matrix.x.get(column).copied().unwrap_or(column as f64);
                    let x1 = self
                        .matrix
                        .x
                        .get(column + 1)
                        .copied()
                        .unwrap_or((column + 1) as f64);
                    let y0 = self.matrix.y.get(row).copied().unwrap_or(row as f64);
                    let y1 = self
                        .matrix
                        .y
                        .get(row + 1)
                        .copied()
                        .unwrap_or((row + 1) as f64);
                    let Some(a) = project_xyz(&self.matrix, x0, y0, min_z, rect, scale, yaw, pitch)
                    else {
                        continue;
                    };
                    let Some(b) = project_xyz(&self.matrix, x1, y0, min_z, rect, scale, yaw, pitch)
                    else {
                        continue;
                    };
                    let Some(c) = project_xyz(&self.matrix, x1, y1, min_z, rect, scale, yaw, pitch)
                    else {
                        continue;
                    };
                    let Some(d) = project_xyz(&self.matrix, x0, y1, min_z, rect, scale, yaw, pitch)
                    else {
                        continue;
                    };
                    let value = *self
                        .matrix
                        .z
                        .get(row)
                        .and_then(|values| values.get(column))
                        .unwrap_or(&min_z);
                    let t = if max_z > min_z {
                        ((value - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    let color = lerp_color(self.low_color, self.high_color, t);
                    shapes.push(PlotShape::Polygon {
                        points: vec![
                            pos2(a.0, a.1),
                            pos2(b.0, b.1),
                            pos2(c.0, c.1),
                            pos2(d.0, d.1),
                        ],
                        fill: Some(Color32::from_rgba_unmultiplied(
                            color.r(),
                            color.g(),
                            color.b(),
                            110,
                        )),
                        stroke: None,
                    });
                }
            }
        }
        let mut quads = Vec::new();
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let Some(a) = self.project(row, column, rect, scale, yaw, pitch) else {
                    continue;
                };
                let Some(b) = self.project(row, column + 1, rect, scale, yaw, pitch) else {
                    continue;
                };
                let Some(c) = self.project(row + 1, column + 1, rect, scale, yaw, pitch) else {
                    continue;
                };
                let Some(d) = self.project(row + 1, column, rect, scale, yaw, pitch) else {
                    continue;
                };
                let value = *self
                    .matrix
                    .z
                    .get(row)
                    .and_then(|values| values.get(column))
                    .unwrap_or(&min_z);
                let t = if max_z > min_z {
                    ((value - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                let mut color = lerp_color(self.low_color, self.high_color, t);
                if self.shaded {
                    let z00 = *self
                        .matrix
                        .z
                        .get(row)
                        .and_then(|values| values.get(column))
                        .unwrap_or(&min_z);
                    let z10 = *self
                        .matrix
                        .z
                        .get(row)
                        .and_then(|values| values.get(column + 1))
                        .unwrap_or(&min_z);
                    let z01 = *self
                        .matrix
                        .z
                        .get(row + 1)
                        .and_then(|values| values.get(column))
                        .unwrap_or(&min_z);
                    let scale_z = (max_z - min_z).max(1e-9);
                    let dzdx = (z10 - z00) / scale_z;
                    let dzdy = (z01 - z00) / scale_z;
                    let length = (dzdx * dzdx + dzdy * dzdy + 1.0).sqrt();
                    let light = (-dzdx * 0.35 - dzdy * 0.25 + 0.9) / length;
                    color = shade_color(color, (0.55 + 0.45 * light.clamp(0.0, 1.0)) as f32);
                }
                if self.opacity < 1.0 {
                    let [r, g, b, _] = color.to_array();
                    color = Color32::from_rgba_unmultiplied(
                        r,
                        g,
                        b,
                        (self.opacity * 255.0).round() as u8,
                    );
                }
                let depth = (a.2 + b.2 + c.2 + d.2) * 0.25;
                quads.push((
                    depth,
                    vec![
                        pos2(a.0, a.1),
                        pos2(b.0, b.1),
                        pos2(c.0, c.1),
                        pos2(d.0, d.1),
                    ],
                    color,
                ));
            }
        }
        quads.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, points, color) in quads {
            shapes.push(PlotShape::Polygon {
                points,
                fill: self.filled.then_some(color),
                stroke: self
                    .wireframe
                    .then_some(PlotStroke::new(0.5, Color32::from_rgb(40, 40, 40))),
            });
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
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut best: Option<(f32, PlotHit)> = None;
        for row in 0..self.matrix.rows() {
            for column in 0..self.matrix.columns() {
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
                let Some((x, y, _)) = project_xyz(
                    &self.matrix,
                    self.matrix.x.get(column).copied().unwrap_or(column as f64),
                    self.matrix.y.get(row).copied().unwrap_or(row as f64),
                    value,
                    rect,
                    scale,
                    yaw,
                    pitch,
                ) else {
                    continue;
                };
                let distance = (x - cursor.x).hypot(y - cursor.y);
                if distance > radius {
                    continue;
                }
                let label = match &self.name {
                    Some(name) => format!("{name}: z={value:.3}"),
                    None => format!("z={value:.3}"),
                };
                let hit = PlotHit {
                    point: crate::PlotPoint::new(
                        self.matrix.x.get(column).copied().unwrap_or(column as f64),
                        self.matrix.y.get(row).copied().unwrap_or(row as f64),
                    ),
                    screen: emath::pos2(x, y),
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

/// 功能：shade颜色（`shade_color`）。
/// 输入：`color`、`factor`。
/// 返回：返回 `Color32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn shade_color(color: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    Color32::from_rgba_unmultiplied(
        (r as f32 * factor).round().clamp(0.0, 255.0) as u8,
        (g as f32 * factor).round().clamp(0.0, 255.0) as u8,
        (b as f32 * factor).round().clamp(0.0, 255.0) as u8,
        a,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Matrix, PlotBounds};
    use emath::{Rect, pos2, vec2};

    /// 功能：形状集合（`shapes`）。
    /// 输入：`camera_yaw`。
    /// 返回：返回 `Vec<PlotShape>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(camera_yaw: f32) -> Vec<PlotShape> {
        let matrix = Matrix::new(vec![
            vec![0.0, 1.0, 2.0],
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
        ]);
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 1.0, 0.0, 1.0),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)),
        )
        .with_camera(camera_yaw, 0.0);
        let mut shapes = Vec::new();
        Surface3D::new(matrix).shapes(&transform, &mut shapes);
        shapes
    }

    /// 功能：验证 `camera_changes_surface_projection` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn camera_changes_surface_projection() {
        assert_ne!(format!("{:?}", shapes(0.0)), format!("{:?}", shapes(0.8)));
    }
}
