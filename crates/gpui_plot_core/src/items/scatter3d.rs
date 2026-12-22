//! 3D 散点图与共享投影工具。

use ecolor::Color32;
use emath::Rect;

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    matrix::Matrix,
    shape::PlotShape,
    transform::PlotTransform,
};

use super::axes3d::push_matrix_axes_for_item;

/// 投影一个矩阵格点到屏幕空间。
/// 输入：`matrix`、`row`、`column`、`rect`、`scale`、`yaw`、`pitch`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
pub(crate) fn project_matrix_point(
    matrix: &Matrix,
    row: usize,
    column: usize,
    rect: Rect,
    scale: f32,
    yaw: f32,
    pitch: f32,
) -> Option<(f32, f32, f32, f64)> {
    let value = *matrix.z.get(row)?.get(column)?;
    if !value.is_finite() {
        return None;
    }
    let (x, y, depth) = project_value(matrix, row, column, value, rect, scale, yaw, pitch)?;
    Some((x, y, depth, value))
}

/// 投影任意 Z 值到屏幕空间。
/// 输入：`matrix`、`row`、`column`、`value`、`rect`、`scale`、`yaw`、`pitch`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
pub(crate) fn project_value(
    matrix: &Matrix,
    row: usize,
    column: usize,
    value: f64,
    rect: Rect,
    scale: f32,
    yaw: f32,
    pitch: f32,
) -> Option<(f32, f32, f32)> {
    let x = matrix.x.get(column).copied().unwrap_or(column as f64);
    let y = matrix.y.get(row).copied().unwrap_or(row as f64);
    project_xyz(matrix, x, y, value, rect, scale, yaw, pitch)
}

/// 投影任意 XYZ 到屏幕空间。
/// 输入：`matrix`、`x`、`y`、`value`、`rect`、`scale`、`yaw`、`pitch`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
pub(crate) fn project_xyz(
    matrix: &Matrix,
    x: f64,
    y: f64,
    value: f64,
    rect: Rect,
    scale: f32,
    yaw: f32,
    pitch: f32,
) -> Option<(f32, f32, f32)> {
    Some(project_xyz_with_ranges(
        matrix.ranges_3d()?,
        x,
        y,
        value,
        rect,
        scale,
        yaw,
        pitch,
    ))
}

/// 使用已经计算好的 XYZ 范围投影一个点。
pub(crate) fn project_xyz_with_ranges(
    ranges: (f64, f64, f64, f64, f64, f64),
    x: f64,
    y: f64,
    z: f64,
    rect: Rect,
    scale: f32,
    yaw: f32,
    pitch: f32,
) -> (f32, f32, f32) {
    let (min_x, max_x, min_y, max_y, min_z, max_z) = ranges;
    let normalize = |min: f64, max: f64, value: f64| {
        if max > min {
            ((value - min) / (max - min)) as f32 * 2.0 - 1.0
        } else {
            0.0
        }
    };
    let nx = normalize(min_x, max_x, x);
    let ny = normalize(min_y, max_y, y);
    let nz = normalize(min_z, max_z, z);
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    let rx = nx * cos_yaw - ny * sin_yaw;
    let ry = nx * sin_yaw + ny * cos_yaw;
    let ry2 = ry * cos_pitch - nz * sin_pitch;
    let rz2 = ry * sin_pitch + nz * cos_pitch;
    let center = rect.center();
    (center.x + rx * scale, center.y - ry2 * scale, rz2)
}

/// 3D 散点图。
pub struct Scatter3D {
    matrix: Matrix,
    name: Option<String>,
    radius: f32,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    bubble: bool,
    drop_lines: bool,
    error_z: f64,
}

impl Scatter3D {
    /// 创建 3D 散点。
    /// 输入：`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            name: None,
            radius: 3.0,
            low_color: Color32::from_rgb(79, 143, 247),
            high_color: Color32::from_rgb(244, 135, 113),
            yaw: -0.65,
            pitch: 0.55,
            bubble: false,
            drop_lines: false,
            error_z: 0.0,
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

    /// 设置点半径。
    /// 输入：`self`、`radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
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

    /// 按 Z 值缩放气泡大小。
    /// 输入：`self`、`bubble`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bubble(mut self, bubble: bool) -> Self {
        self.bubble = bubble;
        self
    }

    /// 是否绘制到 Z 最小值的垂线。
    /// 输入：`self`、`drop_lines`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn drop_lines(mut self, drop_lines: bool) -> Self {
        self.drop_lines = drop_lines;
        self
    }

    /// 设置每个点的 Z 误差。
    /// 输入：`self`、`error`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_z(mut self, error: f64) -> Self {
        self.error_z = error.abs();
        self
    }
}

impl PlotItem for Scatter3D {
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

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut points = Vec::new();
        let mut drops = Vec::new();
        let mut errors = Vec::new();
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for row_values in &self.matrix.z {
            for value in row_values.iter().copied().filter(|value| value.is_finite()) {
                min_z = min_z.min(value);
                max_z = max_z.max(value);
            }
        }
        for row in 0..self.matrix.rows() {
            for column in 0..self.matrix.columns() {
                if let Some((x, y, depth, value)) =
                    project_matrix_point(&self.matrix, row, column, rect, scale, yaw, pitch)
                {
                    let t = if max_z > min_z {
                        ((value - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    points.push((depth, x, y, t));
                    if self.drop_lines {
                        if let Some((base_x, base_y, _)) =
                            project_value(&self.matrix, row, column, min_z, rect, scale, yaw, pitch)
                        {
                            drops.push((base_x, base_y, x, y));
                        }
                    }
                    if self.error_z > 0.0 {
                        if let (Some((x, y, _)), Some((x2, y2, _))) = (
                            project_value(
                                &self.matrix,
                                row,
                                column,
                                value + self.error_z,
                                rect,
                                scale,
                                yaw,
                                pitch,
                            ),
                            project_value(
                                &self.matrix,
                                row,
                                column,
                                value - self.error_z,
                                rect,
                                scale,
                                yaw,
                                pitch,
                            ),
                        ) {
                            errors.push((x, y, x2, y2));
                        }
                    }
                }
            }
        }
        points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, x, y, t) in points {
            shapes.push(PlotShape::Circle {
                center: emath::pos2(x, y),
                radius: if self.bubble {
                    self.radius * (0.5 + 1.5 * t)
                } else {
                    self.radius
                },
                fill: lerp_color(self.low_color, self.high_color, t),
                stroke: None,
            });
        }
        for (base_x, base_y, x, y) in drops {
            shapes.push(PlotShape::Line {
                points: vec![emath::pos2(base_x, base_y), emath::pos2(x, y)],
                stroke: crate::shape::PlotStroke::new(0.8, Color32::from_rgb(80, 80, 80)),
            });
        }
        for (top_x, top_y, bottom_x, bottom_y) in errors {
            shapes.push(PlotShape::Line {
                points: vec![emath::pos2(top_x, top_y), emath::pos2(bottom_x, bottom_y)],
                stroke: crate::shape::PlotStroke::new(1.0, self.low_color),
            });
            let cap = 2.5;
            for y in [top_y, bottom_y] {
                shapes.push(PlotShape::Line {
                    points: vec![emath::pos2(top_x - cap, y), emath::pos2(top_x + cap, y)],
                    stroke: crate::shape::PlotStroke::new(1.0, self.low_color),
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
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut best: Option<(f32, PlotHit)> = None;
        for row in 0..self.matrix.rows() {
            for column in 0..self.matrix.columns() {
                let Some((x, y, _, value)) =
                    project_matrix_point(&self.matrix, row, column, rect, scale, yaw, pitch)
                else {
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
pub(crate) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let a = a.to_array();
    let b = b.to_array();
    Color32::from_rgba_unmultiplied(
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
        (a[3] as f32 + (b[3] as f32 - a[3] as f32) * t) as u8,
    )
}
