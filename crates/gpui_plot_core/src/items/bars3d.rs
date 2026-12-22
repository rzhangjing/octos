//! 3D 柱状图。

use ecolor::Color32;
use emath::pos2;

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

/// 3D 柱状图。
pub struct Bars3D {
    matrix: Matrix,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    bar_width: f64,
    error: f64,
    drop_lines: bool,
}

impl Bars3D {
    /// 创建 3D 柱状图。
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
            bar_width: 0.65,
            error: 0.0,
            drop_lines: false,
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

    /// 设置柱子宽度比例。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bar_width(mut self, width: f64) -> Self {
        self.bar_width = width.clamp(0.1, 1.0);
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

    /// 设置柱顶的 Z 误差。
    /// 输入：`self`、`error`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_z(mut self, error: f64) -> Self {
        self.error = error.abs();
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

impl PlotItem for Bars3D {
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
        if rows == 0 || columns == 0 {
            return;
        }
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let min_x = self
            .matrix
            .x
            .iter()
            .copied()
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_x = self
            .matrix
            .x
            .iter()
            .copied()
            .reduce(f64::max)
            .unwrap_or(0.0);
        let min_y = self
            .matrix
            .y
            .iter()
            .copied()
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_y = self
            .matrix
            .y
            .iter()
            .copied()
            .reduce(f64::max)
            .unwrap_or(0.0);
        let dx = if columns > 1 {
            (max_x - min_x) / (columns - 1) as f64
        } else {
            1.0
        };
        let dy = if rows > 1 {
            (max_y - min_y) / (rows - 1) as f64
        } else {
            1.0
        };
        let half_x = dx * 0.5 * self.bar_width;
        let half_y = dy * 0.5 * self.bar_width;
        let mut faces = Vec::new();
        let mut error_lines = Vec::new();
        let mut drop_lines = Vec::new();
        for row in 0..rows {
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
                let x = self.matrix.x.get(column).copied().unwrap_or(column as f64);
                let y = self.matrix.y.get(row).copied().unwrap_or(row as f64);
                let base = min_z;
                // 投影到屏幕时会按矩阵格点计算 X/Y 范围；这里用格点坐标替换。
                let project_xy = |px: f64, py: f64, pz: f64| -> Option<(emath::Pos2, f32)> {
                    let matrix = &self.matrix;
                    let (min_x, max_x) = (
                        matrix.x.iter().copied().reduce(f64::min)?,
                        matrix.x.iter().copied().reduce(f64::max)?,
                    );
                    let (min_y, max_y) = (
                        matrix.y.iter().copied().reduce(f64::min)?,
                        matrix.y.iter().copied().reduce(f64::max)?,
                    );
                    let norm = |min: f64, max: f64, value: f64| {
                        if max > min {
                            ((value - min) / (max - min)) as f32 * 2.0 - 1.0
                        } else {
                            0.0
                        }
                    };
                    let nx = norm(min_x, max_x, px);
                    let ny = norm(min_y, max_y, py);
                    let nz = norm(min_z, max_z, pz);
                    let (sin_yaw, cos_yaw) = yaw.sin_cos();
                    let (sin_pitch, cos_pitch) = pitch.sin_cos();
                    let rx = nx * cos_yaw - ny * sin_yaw;
                    let ry = nx * sin_yaw + ny * cos_yaw;
                    let ry2 = ry * cos_pitch - nz * sin_pitch;
                    let rz2 = ry * sin_pitch + nz * cos_pitch;
                    let center = rect.center();
                    Some((pos2(center.x + rx * scale, center.y - ry2 * scale), rz2))
                };
                let Some((t00, d00)) = project_xy(x - half_x, y - half_y, value) else {
                    continue;
                };
                let Some((t10, d10)) = project_xy(x + half_x, y - half_y, value) else {
                    continue;
                };
                let Some((t11, d11)) = project_xy(x + half_x, y + half_y, value) else {
                    continue;
                };
                let Some((t01, d01)) = project_xy(x - half_x, y + half_y, value) else {
                    continue;
                };
                let top_error = if self.error > 0.0 {
                    project_xy(x, y, value + self.error)
                } else {
                    None
                };
                let Some((b00, db00)) = project_xy(x - half_x, y - half_y, base) else {
                    continue;
                };
                let Some((b10, db10)) = project_xy(x + half_x, y - half_y, base) else {
                    continue;
                };
                let Some((b11, db11)) = project_xy(x + half_x, y + half_y, base) else {
                    continue;
                };
                let Some((b01, db01)) = project_xy(x - half_x, y + half_y, base) else {
                    continue;
                };
                let t = if max_z > min_z {
                    ((value - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                let color = lerp_color(self.low_color, self.high_color, t);
                if let Some((top_error, _)) = top_error {
                    let Some((top_center, _)) = project_xy(x, y, value) else {
                        continue;
                    };
                    error_lines.push((top_center, top_error));
                }
                if self.drop_lines {
                    if let (Some((top_center, _)), Some((base_center, _))) =
                        (project_xy(x, y, value), project_xy(x, y, base))
                    {
                        drop_lines.push((top_center, base_center));
                    }
                }
                for (points, depth) in [
                    (vec![t00, t10, t11, t01], (d00 + d10 + d11 + d01) * 0.25),
                    (vec![t00, t10, b10, b00], (d00 + d10 + db10 + db00) * 0.25),
                    (vec![t10, t11, b11, b10], (d10 + d11 + db11 + db10) * 0.25),
                    (vec![t11, t01, b01, b11], (d11 + d01 + db01 + db11) * 0.25),
                    (vec![t01, t00, b00, b01], (d01 + d00 + db00 + db01) * 0.25),
                ] {
                    faces.push((depth, points, color));
                }
            }
        }
        faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, points, color) in faces {
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: Some(PlotStroke::new(0.3, Color32::from_rgb(35, 35, 35))),
            });
        }
        for (top, error) in error_lines {
            shapes.push(PlotShape::Line {
                points: vec![top, error],
                stroke: PlotStroke::new(1.0, Color32::from_rgb(220, 220, 220)),
            });
            let cap = 3.0;
            shapes.push(PlotShape::Line {
                points: vec![pos2(error.x - cap, error.y), pos2(error.x + cap, error.y)],
                stroke: PlotStroke::new(1.0, Color32::from_rgb(220, 220, 220)),
            });
        }
        for (top, base) in drop_lines {
            shapes.push(PlotShape::Line {
                points: vec![base, top],
                stroke: PlotStroke::new(0.6, Color32::from_rgb(70, 70, 70)),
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
