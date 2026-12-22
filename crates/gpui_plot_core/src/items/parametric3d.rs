//! 3D 参数曲面。

use std::sync::Arc;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    matrix::Matrix,
    shape::PlotShape,
    transform::PlotTransform,
};

use super::{axes3d::push_ranges_axes_for_item, scatter3d::project_xyz};

/// 参数曲面 `(u, v) -> (x, y, z)`。
pub struct Parametric3D {
    function: Arc<dyn Fn(f64, f64) -> (f64, f64, f64)>,
    name: Option<String>,
    min_u: f64,
    max_u: f64,
    min_v: f64,
    max_v: f64,
    resolution: usize,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
}

impl Parametric3D {
    /// 创建参数曲面。
    /// 输入：`function`、`f64`、`f64) + 'static`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(function: impl Fn(f64, f64) -> (f64, f64, f64) + 'static) -> Self {
        Self {
            function: Arc::new(function),
            name: None,
            min_u: 0.0,
            max_u: std::f64::consts::TAU,
            min_v: 0.0,
            max_v: std::f64::consts::TAU,
            resolution: 32,
            low_color: Color32::from_rgb(79, 143, 247),
            high_color: Color32::from_rgb(244, 135, 113),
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

    /// 设置参数范围。
    /// 输入：`self`、`min_u`、`max_u`、`min_v`、`max_v`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn ranges(mut self, min_u: f64, max_u: f64, min_v: f64, max_v: f64) -> Self {
        self.min_u = min_u;
        self.max_u = max_u;
        self.min_v = min_v;
        self.max_v = max_v;
        self
    }

    /// 设置网格分辨率。
    /// 输入：`self`、`resolution`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn resolution(mut self, resolution: usize) -> Self {
        self.resolution = resolution.clamp(4, 128);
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

    /// 设置相机附加角度。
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

    /// 功能：网格（`grid`）。
    /// 输入：`self`。
    /// 返回：返回 `(Vec<Vec<(f64, f64, f64)>>, f64, f64, f64, f64, f64, f64)`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn grid(&self) -> (Vec<Vec<(f64, f64, f64)>>, f64, f64, f64, f64, f64, f64) {
        let n = self.resolution;
        let mut grid = Vec::with_capacity(n);
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for row in 0..n {
            let v = self.min_v + (self.max_v - self.min_v) * row as f64 / (n - 1) as f64;
            let mut values = Vec::with_capacity(n);
            for column in 0..n {
                let u = self.min_u + (self.max_u - self.min_u) * column as f64 / (n - 1) as f64;
                let (x, y, z) = (self.function)(u, v);
                if x.is_finite() && y.is_finite() && z.is_finite() {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    min_z = min_z.min(z);
                    max_z = max_z.max(z);
                }
                values.push((x, y, z));
            }
            grid.push(values);
        }
        (grid, min_x, max_x, min_y, max_y, min_z, max_z)
    }
}

impl PlotItem for Parametric3D {
    fn draw_axes_3d(
        &self,
        transform: &PlotTransform,
        style: Axes3DStyle,
        shapes: &mut Vec<PlotShape>,
    ) {
        let (_, min_x, max_x, min_y, max_y, min_z, max_z) = self.grid();
        if !min_x.is_finite() || !min_y.is_finite() || !min_z.is_finite() {
            return;
        }
        push_ranges_axes_for_item(
            (min_x, max_x, min_y, max_y, min_z, max_z),
            self.yaw,
            self.pitch,
            transform,
            style,
            shapes,
        );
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
        let (grid, min_x, max_x, min_y, max_y, min_z, max_z) = self.grid();
        if !min_x.is_finite() || !min_y.is_finite() || !min_z.is_finite() {
            return None;
        }
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut closest: Option<(f32, usize, usize, (f64, f64, f64), emath::Pos2)> = None;
        for (row, values) in grid.iter().enumerate() {
            for (column, (x, y, z)) in values.iter().copied().enumerate() {
                if !(x.is_finite() && y.is_finite() && z.is_finite()) {
                    continue;
                }
                let Some((sx, sy, _)) = project_xyz(&matrix, x, y, z, rect, scale, yaw, pitch)
                else {
                    continue;
                };
                let screen = emath::pos2(sx, sy);
                let distance = cursor.distance(screen);
                if distance <= radius && closest.as_ref().is_none_or(|current| distance < current.0)
                {
                    closest = Some((distance, row, column, (x, y, z), screen));
                }
            }
        }
        closest.map(|(_, row, column, (x, y, z), screen)| PlotHit {
            point: crate::PlotPoint::new(x, y),
            screen,
            label: format!(
                "row {} col {}: x {:.2} y {:.2} z {:.2}",
                row + 1,
                column + 1,
                x,
                y,
                z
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
        let (grid, min_x, max_x, min_y, max_y, min_z, max_z) = self.grid();
        if !min_x.is_finite() || !min_y.is_finite() || !min_z.is_finite() {
            return;
        }
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![min_x, max_x],
            vec![min_y, max_y],
        );
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut faces = Vec::new();
        for row in 0..grid.len().saturating_sub(1) {
            for column in 0..grid[row].len().saturating_sub(1) {
                let corners = [
                    grid[row][column],
                    grid[row][column + 1],
                    grid[row + 1][column + 1],
                    grid[row + 1][column],
                ];
                let Some(points) = corners
                    .into_iter()
                    .map(|(x, y, z)| {
                        project_xyz(&matrix, x, y, z, rect, scale, yaw, pitch)
                            .map(|(px, py, depth)| (emath::pos2(px, py), z, depth))
                    })
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                let depth = points.iter().map(|(_, _, depth)| *depth).sum::<f32>() * 0.25;
                let average_z = points.iter().map(|(_, z, _)| *z).sum::<f64>() * 0.25;
                let t = if max_z > min_z {
                    ((average_z - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                faces.push((
                    depth,
                    points
                        .into_iter()
                        .map(|(point, _, _)| point)
                        .collect::<Vec<_>>(),
                    lerp_color(self.low_color, self.high_color, t),
                ));
            }
        }
        faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, points, color) in faces {
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(color),
                stroke: Some(crate::shape::PlotStroke::new(
                    0.3,
                    Color32::from_rgb(35, 35, 35),
                )),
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
