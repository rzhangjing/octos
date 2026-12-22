//! 3D 三元散点图。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    matrix::Matrix,
    shape::PlotShape,
    transform::PlotTransform,
};

use super::{axes3d::push_matrix_axes_for_item, scatter3d::project_xyz};

/// 3D 三元散点；每个点为 (A, B, C, Z)。
pub struct Ternary3D {
    points: Vec<(f64, f64, f64, f64)>,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    yaw: f32,
    pitch: f32,
    radius: f32,
    line: bool,
    error: f64,
    drop_lines: bool,
}

impl Ternary3D {
    /// 创建 3D 三元散点。
    /// 输入：`points`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(points: impl IntoIterator<Item = (f64, f64, f64, f64)>) -> Self {
        Self {
            points: points.into_iter().collect(),
            name: None,
            low_color: Color32::from_rgb(79, 143, 247),
            high_color: Color32::from_rgb(244, 135, 113),
            yaw: -0.65,
            pitch: 0.55,
            radius: 3.0,
            line: false,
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

    /// 设置颜色范围。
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

    /// 是否按数据顺序连接轨迹线。
    /// 输入：`self`、`line`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn line(mut self, line: bool) -> Self {
        self.line = line;
        self
    }

    /// 设置 Z 误差。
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

    /// 功能：范围集合（`ranges`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn ranges(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for (_, _, _, z) in
            self.points.iter().copied().filter(|(a, b, c, z)| {
                a.is_finite() && b.is_finite() && c.is_finite() && z.is_finite()
            })
        {
            min = min.min(z);
            max = max.max(z);
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }
}

impl PlotItem for Ternary3D {
    fn draw_axes_3d(
        &self,
        transform: &PlotTransform,
        style: Axes3DStyle,
        shapes: &mut Vec<PlotShape>,
    ) {
        let Some((min_z, max_z)) = self.ranges() else {
            return;
        };
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![0.0, 1.0],
            vec![0.0, 0.866_025_403_784_438_6],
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
        let (min_z, max_z) = self.ranges()?;
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![0.0, 1.0],
            vec![0.0, 0.866_025_403_784_438_6],
        );
        let mut closest: Option<(f32, usize, (f64, f64, f64, f64), emath::Pos2)> = None;
        for (index, (a, b, c, z)) in self.points.iter().copied().enumerate() {
            if !(a.is_finite() && b.is_finite() && c.is_finite() && z.is_finite()) {
                continue;
            }
            let x = b + c * 0.5;
            let y = c * 0.866_025_403_784_438_6;
            let Some((sx, sy, _)) = project_xyz(&matrix, x, y, z, rect, scale, yaw, pitch) else {
                continue;
            };
            let screen = emath::pos2(sx, sy);
            let distance = cursor.distance(screen);
            if distance <= radius && closest.as_ref().is_none_or(|current| distance < current.0) {
                closest = Some((distance, index, (a, b, c, z), screen));
            }
        }
        closest.map(|(_, index, (a, b, c, z), screen)| PlotHit {
            point: crate::PlotPoint::new(b + c * 0.5, c * 0.866_025_403_784_438_6),
            screen,
            label: format!(
                "point {}: A {:.2} B {:.2} C {:.2} Z {:.2}",
                index + 1,
                a,
                b,
                c,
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
        let Some((min_z, max_z)) = self.ranges() else {
            return;
        };
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let matrix = Matrix::with_xy(
            vec![vec![min_z, max_z]],
            vec![0.0, 1.0],
            vec![0.0, 0.866_025_403_784_438_6],
        );
        let project =
            |x: f64, y: f64, z: f64| project_xyz(&matrix, x, y, z, rect, scale, yaw, pitch);
        if let (Some(a), Some(b), Some(c)) = (
            project(0.0, 0.0, min_z),
            project(1.0, 0.0, min_z),
            project(0.5, 0.866_025_403_784_438_6, min_z),
        ) {
            for (p, q) in [
                ((a.0, a.1), (b.0, b.1)),
                ((b.0, b.1), (c.0, c.1)),
                ((c.0, c.1), (a.0, a.1)),
            ] {
                shapes.push(PlotShape::Line {
                    points: vec![emath::pos2(p.0, p.1), emath::pos2(q.0, q.1)],
                    stroke: crate::shape::PlotStroke::new(1.0, Color32::from_rgb(70, 70, 70)),
                });
            }
        }
        let mut projected = Vec::new();
        let mut line_points = Vec::new();
        let mut errors = Vec::new();
        let mut drops = Vec::new();
        for (a, b, c, z) in self.points.iter().copied() {
            if !(a.is_finite() && b.is_finite() && c.is_finite() && z.is_finite()) {
                continue;
            }
            let x = b + c * 0.5;
            let y = c * 0.866_025_403_784_438_6;
            if let Some((px, py, depth)) = project(x, y, z) {
                projected.push((depth, px, py, z));
                line_points.push(emath::pos2(px, py));
                if self.error > 0.0 {
                    if let (Some((tx, ty, _)), Some((bx, by, _))) =
                        (project(x, y, z + self.error), project(x, y, z - self.error))
                    {
                        errors.push((tx, ty, bx, by));
                    }
                }
                if self.drop_lines {
                    if let Some((bx, by, _)) = project(x, y, min_z) {
                        drops.push((bx, by, px, py));
                    }
                }
            }
        }
        if self.line && line_points.len() >= 2 {
            shapes.push(PlotShape::Line {
                points: line_points,
                stroke: crate::shape::PlotStroke::new(1.2, self.low_color),
            });
        }
        projected.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, x, y, z) in projected {
            let t = if max_z > min_z {
                ((z - min_z) / (max_z - min_z)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            shapes.push(PlotShape::Circle {
                center: emath::pos2(x, y),
                radius: self.radius,
                fill: super::scatter3d::lerp_color(self.low_color, self.high_color, t),
                stroke: None,
            });
        }
        for (x, top, x2, bottom) in errors {
            shapes.push(PlotShape::Line {
                points: vec![emath::pos2(x, top), emath::pos2(x2, bottom)],
                stroke: crate::shape::PlotStroke::new(1.0, self.low_color),
            });
        }
        for (bx, by, x, y) in drops {
            shapes.push(PlotShape::Line {
                points: vec![emath::pos2(bx, by), emath::pos2(x, y)],
                stroke: crate::shape::PlotStroke::new(0.8, Color32::from_rgb(70, 70, 70)),
            });
        }
    }
}
