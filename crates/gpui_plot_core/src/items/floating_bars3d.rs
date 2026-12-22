//! 3D XYZ 浮动柱。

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

/// 3D 浮动柱；每个柱由 (X, Y, Z0, Z1) 定义。
pub struct FloatingBars3D {
    bars: Vec<(f64, f64, f64, f64)>,
    name: Option<String>,
    colors: Vec<Color32>,
    yaw: f32,
    pitch: f32,
    bar_width: f32,
}

impl FloatingBars3D {
    /// 创建 3D 浮动柱。
    /// 输入：`bars`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(bars: impl IntoIterator<Item = (f64, f64, f64, f64)>) -> Self {
        Self {
            bars: bars.into_iter().collect(),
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
            bar_width: 0.6,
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
        for (x, y, z0, z1) in self.bars.iter().copied() {
            if !(x.is_finite() && y.is_finite() && z0.is_finite() && z1.is_finite()) {
                continue;
            }
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            min_z = min_z.min(z0.min(z1));
            max_z = max_z.max(z0.max(z1));
        }
        if min_x.is_finite() && min_y.is_finite() && min_z.is_finite() {
            Some((min_x, max_x, min_y, max_y, min_z, max_z))
        } else {
            None
        }
    }
}

impl PlotItem for FloatingBars3D {
    fn draw_axes_3d(
        &self,
        transform: &PlotTransform,
        style: Axes3DStyle,
        shapes: &mut Vec<PlotShape>,
    ) {
        let Some((min_x, max_x, min_y, max_y, min_z, max_z)) = self.ranges() else {
            return;
        };
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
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
        let (min_x, max_x, min_y, max_y, min_z, max_z) = self.ranges()?;
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        let mut closest: Option<(f32, usize, (f64, f64, f64, f64), emath::Pos2)> = None;
        for (index, (x, y, z0, z1)) in self.bars.iter().copied().enumerate() {
            if !(x.is_finite() && y.is_finite() && z0.is_finite() && z1.is_finite()) {
                continue;
            }
            let z = (z0 + z1) * 0.5;
            let Some((sx, sy, _)) = project_xyz(&matrix, x, y, z, rect, scale, yaw, pitch) else {
                continue;
            };
            let screen = emath::pos2(sx, sy);
            let distance = cursor.distance(screen);
            if distance <= radius && closest.as_ref().is_none_or(|current| distance < current.0) {
                closest = Some((distance, index, (x, y, z0, z1), screen));
            }
        }
        closest.map(|(_, index, (x, y, z0, z1), screen)| PlotHit {
            point: crate::PlotPoint::new(x, y),
            screen,
            label: format!(
                "bar {}: ({:.2}, {:.2})  Z {:.2} → {:.2}",
                index + 1,
                x,
                y,
                z0.min(z1),
                z0.max(z1)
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
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        let span_x = (max_x - min_x).max(1e-9);
        let span_y = (max_y - min_y).max(1e-9);
        let half_x = span_x * 0.05 * f64::from(self.bar_width);
        let half_y = span_y * 0.05 * f64::from(self.bar_width);
        let mut faces = Vec::new();
        for (index, (x, y, z0, z1)) in self.bars.iter().copied().enumerate() {
            let color = self
                .colors
                .get(index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            let corners = [
                (x - half_x, y - half_y, z0),
                (x + half_x, y - half_y, z0),
                (x + half_x, y + half_y, z0),
                (x - half_x, y + half_y, z0),
                (x - half_x, y - half_y, z1),
                (x + half_x, y - half_y, z1),
                (x + half_x, y + half_y, z1),
                (x - half_x, y + half_y, z1),
            ];
            let projected = corners
                .into_iter()
                .map(|(cx, cy, cz)| project_xyz(&matrix, cx, cy, cz, rect, scale, yaw, pitch))
                .collect::<Option<Vec<_>>>();
            let Some(projected) = projected else {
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
            faces.push((
                (depths[4] + depths[5] + depths[6] + depths[7]) * 0.25,
                vec![points[4], points[5], points[6], points[7]],
                color,
            ));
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
