//! 3D 堆叠柱形图。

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

/// 3D 堆叠柱形图；矩阵行表示系列，列表示类别。
pub struct StackedBars3D {
    matrix: Matrix,
    name: Option<String>,
    colors: Vec<Color32>,
    yaw: f32,
    pitch: f32,
    bar_width: f32,
}

impl StackedBars3D {
    /// 创建 3D 堆叠柱形图。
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
            yaw: -0.65,
            pitch: 0.55,
            bar_width: 0.7,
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

    /// 设置柱宽比例。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bar_width(mut self, width: f32) -> Self {
        self.bar_width = width.clamp(0.1, 1.0);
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
}

impl PlotItem for StackedBars3D {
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
        for column in 0..columns {
            let x = self.matrix.x.get(column).copied().unwrap_or(column as f64);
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
                let top = base + value;
                let Some((sx, sy, _)) = project_xyz(
                    &self.matrix,
                    x,
                    0.0,
                    (base + top) * 0.5,
                    rect,
                    scale,
                    yaw,
                    pitch,
                ) else {
                    base = top;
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
                        crate::PlotPoint::new(x, row as f64),
                        screen,
                    ));
                }
                base = top;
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
        let dx = if columns > 1 {
            (max_x - min_x) / (columns - 1) as f64
        } else {
            1.0
        };
        let half_x = dx * 0.5 * f64::from(self.bar_width);
        let half_y = 0.25;
        let mut faces = Vec::new();
        for column in 0..columns {
            let x = self.matrix.x.get(column).copied().unwrap_or(column as f64);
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
                let top = base + value;
                let color = self
                    .colors
                    .get(row % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247));
                let corners = [
                    (x - half_x, -half_y, base),
                    (x + half_x, -half_y, base),
                    (x + half_x, half_y, base),
                    (x - half_x, half_y, base),
                    (x - half_x, -half_y, top),
                    (x + half_x, -half_y, top),
                    (x + half_x, half_y, top),
                    (x - half_x, half_y, top),
                ];
                let projected = corners
                    .into_iter()
                    .map(|(cx, cy, cz)| {
                        project_xyz(&self.matrix, cx, cy, cz, rect, scale, yaw, pitch)
                    })
                    .collect::<Option<Vec<_>>>();
                let Some(projected) = projected else {
                    base = top;
                    continue;
                };
                let points = projected
                    .iter()
                    .map(|(px, py, _)| pos2(*px, *py))
                    .collect::<Vec<_>>();
                let depths = projected
                    .iter()
                    .map(|(_, _, depth)| *depth)
                    .collect::<Vec<_>>();
                let top_face = vec![points[4], points[5], points[6], points[7]];
                let top_depth = (depths[4] + depths[5] + depths[6] + depths[7]) * 0.25;
                faces.push((top_depth, top_face, color));
                for (indices, depth) in [
                    (
                        [0usize, 1, 5, 4],
                        (depths[0] + depths[1] + depths[5] + depths[4]) * 0.25,
                    ),
                    (
                        [1, 2, 6, 5],
                        (depths[1] + depths[2] + depths[6] + depths[5]) * 0.25,
                    ),
                    (
                        [2, 3, 7, 6],
                        (depths[2] + depths[3] + depths[7] + depths[6]) * 0.25,
                    ),
                    (
                        [3, 0, 4, 7],
                        (depths[3] + depths[0] + depths[4] + depths[7]) * 0.25,
                    ),
                ] {
                    faces.push((
                        depth,
                        indices.iter().map(|index| points[*index]).collect(),
                        Color32::from_rgb(
                            color.r().saturating_sub(30),
                            color.g().saturating_sub(30),
                            color.b().saturating_sub(30),
                        ),
                    ));
                }
                base = top;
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
    }
}
