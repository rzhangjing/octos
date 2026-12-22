//! 3D 折线 / 轨迹图。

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
    scatter3d::{lerp_color, project_matrix_point, project_value},
};

/// 3D 折线图。
pub struct Line3D {
    matrix: Matrix,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    marker_radius: Option<f32>,
    error_z: f64,
    drop_lines: bool,
}

impl Line3D {
    /// 创建 3D 折线。
    /// 输入：`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            name: None,
            low_color: Color32::from_rgb(79, 143, 247),
            high_color: Color32::from_rgb(78, 201, 176),
            yaw: -0.65,
            pitch: 0.55,
            marker_radius: None,
            error_z: 0.0,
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

    /// 在每个数据点显示标记。
    /// 输入：`self`、`radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn markers(mut self, radius: f32) -> Self {
        self.marker_radius = Some(radius);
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
}

impl PlotItem for Line3D {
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
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        let mut min_z = f64::INFINITY;
        for row_values in &self.matrix.z {
            for value in row_values.iter().copied().filter(|value| value.is_finite()) {
                min_z = min_z.min(value);
            }
        }
        for row in 0..rows {
            let mut points = Vec::new();
            for column in 0..columns {
                if let Some((x, y, _, value)) =
                    project_matrix_point(&self.matrix, row, column, rect, scale, yaw, pitch)
                {
                    points.push(emath::pos2(x, y));
                    if self.error_z > 0.0 {
                        if let (Some((x1, y1, _)), Some((x2, y2, _))) = (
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
                            shapes.push(PlotShape::Line {
                                points: vec![emath::pos2(x1, y1), emath::pos2(x2, y2)],
                                stroke: PlotStroke::new(0.8, self.low_color),
                            });
                        }
                    }
                    if self.drop_lines && min_z.is_finite() {
                        if let Some((bx, by, _)) =
                            project_value(&self.matrix, row, column, min_z, rect, scale, yaw, pitch)
                        {
                            shapes.push(PlotShape::Line {
                                points: vec![emath::pos2(bx, by), emath::pos2(x, y)],
                                stroke: PlotStroke::new(0.6, Color32::from_rgb(70, 70, 70)),
                            });
                        }
                    }
                }
            }
            if points.len() >= 2 {
                let t = if rows > 1 {
                    row as f32 / (rows - 1) as f32
                } else {
                    0.0
                };
                let color = lerp_color(self.low_color, self.high_color, t);
                shapes.push(PlotShape::Line {
                    points: points.clone(),
                    stroke: PlotStroke::new(1.5, color),
                });
                if let Some(radius) = self.marker_radius {
                    for point in points {
                        shapes.push(PlotShape::Circle {
                            center: point,
                            radius,
                            fill: color,
                            stroke: None,
                        });
                    }
                }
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
