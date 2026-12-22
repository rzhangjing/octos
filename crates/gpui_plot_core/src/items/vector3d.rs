//! 3D 向量图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{Axes3DStyle, PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

use super::axes3d::push_ranges_axes_for_item;

/// 3D 向量。
#[derive(Clone, Copy, Debug)]
pub struct Vector3 {
    /// 起点 X。
    pub x: f64,
    /// 起点 Y。
    pub y: f64,
    /// 起点 Z。
    pub z: f64,
    /// X 分量。
    pub dx: f64,
    /// Y 分量。
    pub dy: f64,
    /// Z 分量。
    pub dz: f64,
}

impl Vector3 {
    /// 创建向量。
    /// 输入：`x`、`y`、`z`、`dx`、`dy`、`dz`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub const fn new(x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64) -> Self {
        Self {
            x,
            y,
            z,
            dx,
            dy,
            dz,
        }
    }
}

/// 3D 向量图。
pub struct Vector3D {
    vectors: Vec<Vector3>,
    name: Option<String>,
    color: Color32,
    yaw: f32,
    pitch: f32,
}

impl Vector3D {
    /// 创建 3D 向量图。
    /// 输入：`vectors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(vectors: impl IntoIterator<Item = Vector3>) -> Self {
        Self {
            vectors: vectors.into_iter().collect(),
            name: None,
            color: Color32::from_rgb(79, 143, 247),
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

    /// 设置颜色。
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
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
    fn ranges(&self) -> Option<(f64, f64, f64, f64, f64, f64)> {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for vector in &self.vectors {
            for (x, y, z) in [
                (vector.x, vector.y, vector.z),
                (
                    vector.x + vector.dx,
                    vector.y + vector.dy,
                    vector.z + vector.dz,
                ),
            ] {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                min_z = min_z.min(z);
                max_z = max_z.max(z);
            }
        }
        if min_x.is_finite()
            && max_x.is_finite()
            && min_y.is_finite()
            && max_y.is_finite()
            && min_z.is_finite()
            && max_z.is_finite()
        {
            Some((min_x, max_x, min_y, max_y, min_z, max_z))
        } else {
            None
        }
    }

    /// 功能：投影（`project`）。
    /// 输入：`self`、`x`、`y`、`z`、`rect`、`scale`、`ranges`、`yaw`、`pitch`。
    /// 返回：返回 `(f32, f32)`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn project(
        &self,
        x: f64,
        y: f64,
        z: f64,
        rect: Rect,
        scale: f32,
        ranges: (f64, f64, f64, f64, f64, f64),
        yaw: f32,
        pitch: f32,
    ) -> (f32, f32) {
        let normalize = |min: f64, max: f64, value: f64| {
            if max > min {
                ((value - min) / (max - min)) as f32 * 2.0 - 1.0
            } else {
                0.0
            }
        };
        let nx = normalize(ranges.0, ranges.1, x);
        let ny = normalize(ranges.2, ranges.3, y);
        let nz = normalize(ranges.4, ranges.5, z);
        let (sin_yaw, cos_yaw) = yaw.sin_cos();
        let (sin_pitch, cos_pitch) = pitch.sin_cos();
        let rx = nx * cos_yaw - ny * sin_yaw;
        let ry = nx * sin_yaw + ny * cos_yaw;
        let ry2 = ry * cos_pitch - nz * sin_pitch;
        let center = rect.center();
        (center.x + rx * scale, center.y - ry2 * scale)
    }
}

impl PlotItem for Vector3D {
    fn draw_axes_3d(
        &self,
        transform: &PlotTransform,
        style: Axes3DStyle,
        shapes: &mut Vec<PlotShape>,
    ) {
        let Some(ranges) = self.ranges() else {
            return;
        };
        push_ranges_axes_for_item(ranges, self.yaw, self.pitch, transform, style, shapes);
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
        Some(self.color)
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
        let Some(ranges) = self.ranges() else {
            return;
        };
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        for vector in &self.vectors {
            let start = self.project(
                vector.x, vector.y, vector.z, rect, scale, ranges, yaw, pitch,
            );
            let end = self.project(
                vector.x + vector.dx,
                vector.y + vector.dy,
                vector.z + vector.dz,
                rect,
                scale,
                ranges,
                yaw,
                pitch,
            );
            shapes.push(PlotShape::Line {
                points: vec![pos2(start.0, start.1), pos2(end.0, end.1)],
                stroke: PlotStroke::new(1.5, self.color),
            });
            shapes.push(PlotShape::Circle {
                center: pos2(end.0, end.1),
                radius: 2.5,
                fill: self.color,
                stroke: None,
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
        let ranges = self.ranges()?;
        let rect = transform.rect();
        let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
        let (camera_yaw, camera_pitch) = transform.camera();
        let yaw = self.yaw + camera_yaw;
        let pitch = self.pitch + camera_pitch;
        let mut best: Option<(f32, PlotHit)> = None;
        for vector in &self.vectors {
            let start = self.project(
                vector.x, vector.y, vector.z, rect, scale, ranges, yaw, pitch,
            );
            let end = self.project(
                vector.x + vector.dx,
                vector.y + vector.dy,
                vector.z + vector.dz,
                rect,
                scale,
                ranges,
                yaw,
                pitch,
            );
            let midpoint = emath::pos2((start.0 + end.0) * 0.5, (start.1 + end.1) * 0.5);
            let distance = (midpoint.x - cursor.x).hypot(midpoint.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = format!(
                "{}: start=({:.3}, {:.3}, {:.3}), delta=({:.3}, {:.3}, {:.3})",
                self.name.as_deref().unwrap_or("vectors"),
                vector.x,
                vector.y,
                vector.z,
                vector.dx,
                vector.dy,
                vector.dz
            );
            let hit = PlotHit {
                point: crate::PlotPoint::new(
                    vector.x + vector.dx * 0.5,
                    vector.y + vector.dy * 0.5,
                ),
                screen: midpoint,
                label,
            };
            if best
                .as_ref()
                .is_none_or(|(best_distance, _)| distance < *best_distance)
            {
                best = Some((distance, hit));
            }
        }
        best.map(|(_, hit)| hit)
    }
}
