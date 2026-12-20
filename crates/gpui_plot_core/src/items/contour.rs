//! 等高线 / 彩色填充等高线。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::{PlotHit, PlotItem},
    matrix::Matrix,
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 彩色填充等高线。
pub struct Contour {
    matrix: Matrix,
    levels: usize,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
    show_lines: bool,
    line_color: Color32,
    show_labels: bool,
    fill: bool,
    label_step: usize,
    label_color: Color32,
    label_size: f32,
}

impl Contour {
    /// 创建彩色填充等高线。
    /// 输入：`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            levels: 8,
            name: None,
            low_color: Color32::from_rgb(24, 38, 64),
            high_color: Color32::from_rgb(100, 190, 255),
            show_lines: true,
            line_color: Color32::from_rgb(220, 220, 220),
            show_labels: false,
            fill: true,
            label_step: 2,
            label_color: Color32::from_rgb(240, 240, 240),
            label_size: 10.0,
        }
    }

    /// 设置等级数。
    /// 输入：`self`、`levels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn levels(mut self, levels: usize) -> Self {
        self.levels = levels.max(2);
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

    /// 是否显示等高线。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn show_lines(mut self, show: bool) -> Self {
        self.show_lines = show;
        self
    }

    /// 是否显示等级标签。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, show: bool) -> Self {
        self.show_labels = show;
        self
    }

    /// 是否填充单元格。
    /// 输入：`self`、`fill`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// 标签间隔。
    /// 输入：`self`、`step`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn label_step(mut self, step: usize) -> Self {
        self.label_step = step.max(1);
        self
    }

    /// 设置标签颜色和字号。
    /// 输入：`self`、`color`、`size`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn label_style(mut self, color: Color32, size: f32) -> Self {
        self.label_color = color;
        self.label_size = size;
        self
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

    /// 功能：范围（`range`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn range(&self) -> Option<(f64, f64)> {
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

    /// 功能：值（`value`）。
    /// 输入：`self`、`row`、`column`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn value(&self, row: usize, column: usize) -> Option<f64> {
        self.matrix.z.get(row)?.get(column).copied()
    }
}

impl PlotItem for Contour {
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
        self.matrix.bounds()
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max)) = self.range() else {
            return;
        };
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows < 2 || columns < 2 {
            return;
        }
        let span = if max > min { max - min } else { 1.0 };

        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let Some(value) = self.value(row, column) else {
                    continue;
                };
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
                let a = transform.position_from_point(PlotPoint::new(x0, y0));
                let b = transform.position_from_point(PlotPoint::new(x1, y1));
                let rect = Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                );
                let t = ((value - min) / span).clamp(0.0, 1.0) as f32;
                if self.fill {
                    shapes.push(PlotShape::Rect {
                        rect,
                        radius: 0.0,
                        fill: lerp_color(self.low_color, self.high_color, t),
                        stroke: None,
                    });
                }
            }
        }

        if self.show_labels {
            for row in (0..rows).step_by(self.label_step) {
                for column in (0..columns).step_by(self.label_step) {
                    let Some(value) = self.value(row, column) else {
                        continue;
                    };
                    let x = self.matrix.x.get(column).copied().unwrap_or(column as f64);
                    let y = self.matrix.y.get(row).copied().unwrap_or(row as f64);
                    let position = transform.position_from_point(PlotPoint::new(x, y));
                    shapes.push(PlotShape::Text {
                        position,
                        text: format!("{value:.1}"),
                        color: self.label_color,
                        size: self.label_size,
                        align: TextAlign::Center,
                    });
                }
            }
        }

        if !self.show_lines {
            return;
        }
        let levels = self.levels;
        for level_index in 1..levels {
            let level = min + span * level_index as f64 / levels as f64;
            for row in 0..rows - 1 {
                for column in 0..columns - 1 {
                    let Some(v00) = self.value(row, column) else {
                        continue;
                    };
                    let Some(v10) = self.value(row, column + 1) else {
                        continue;
                    };
                    let Some(v11) = self.value(row + 1, column + 1) else {
                        continue;
                    };
                    let Some(v01) = self.value(row + 1, column) else {
                        continue;
                    };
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
                    let mut intersections = Vec::new();
                    for (a, b, p0, p1) in [
                        (v00, v10, (x0, y0), (x1, y0)),
                        (v10, v11, (x1, y0), (x1, y1)),
                        (v11, v01, (x1, y1), (x0, y1)),
                        (v01, v00, (x0, y1), (x0, y0)),
                    ] {
                        if (a - level) * (b - level) < 0.0 {
                            let t = (level - a) / (b - a);
                            intersections.push(PlotPoint::new(
                                p0.0 + (p1.0 - p0.0) * t,
                                p0.1 + (p1.1 - p0.1) * t,
                            ));
                        }
                    }
                    for pair in intersections.chunks_exact(2) {
                        let a = transform.position_from_point(pair[0]);
                        let b = transform.position_from_point(pair[1]);
                        shapes.push(PlotShape::Line {
                            points: vec![a, b],
                            stroke: PlotStroke::new(1.0, self.line_color),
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
        let mut best: Option<(f32, PlotHit)> = None;
        for row in 0..self.matrix.rows() {
            for column in 0..self.matrix.columns() {
                let Some(value) = self.value(row, column) else {
                    continue;
                };
                let point = crate::PlotPoint::new(
                    self.matrix.x.get(column).copied().unwrap_or(column as f64),
                    self.matrix.y.get(row).copied().unwrap_or(row as f64),
                );
                let screen = transform.position_from_point(point);
                let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
                if distance > radius {
                    continue;
                }
                let label = match &self.name {
                    Some(name) => format!("{name}: z={value:.3}"),
                    None => format!("z={value:.3}"),
                };
                let hit = PlotHit {
                    point,
                    screen,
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
