//! 极坐标等高线。

use ecolor::Color32;
use emath::pos2;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    matrix::Matrix,
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 极坐标等高线；矩阵行是径向环，列是角度扇区。
pub struct PolarContour {
    matrix: Matrix,
    levels: usize,
    name: Option<String>,
    low_color: Color32,
    high_color: Color32,
}

impl PolarContour {
    /// 创建极坐标等高线。
    pub fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            levels: 8,
            name: None,
            low_color: Color32::from_rgb(79, 143, 247),
            high_color: Color32::from_rgb(244, 135, 113),
        }
    }

    /// 设置等级数。
    pub fn levels(mut self, levels: usize) -> Self {
        self.levels = levels.max(2);
        self
    }

    /// 设置颜色。
    pub fn colors(mut self, low: Color32, high: Color32) -> Self {
        self.low_color = low;
        self.high_color = high;
        self
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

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
}

impl PlotItem for PolarContour {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.high_color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some((min, max)) = self.range() else {
            return;
        };
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows < 2 || columns < 2 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.4;
        let span = if max > min { max - min } else { 1.0 };
        let to_screen = |row: f64, column: f64| {
            let angle = column / (columns - 1) as f64 * std::f64::consts::TAU;
            let r = (row / (rows - 1) as f64 * radius as f64) as f32;
            pos2(
                center.x + r * angle.cos() as f32,
                center.y - r * angle.sin() as f32,
            )
        };
        for level_index in 1..self.levels {
            let level = min + span * level_index as f64 / self.levels as f64;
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
                    let mut points = Vec::new();
                    let edges = [
                        (v00, v10, 0.0, 0.0, 0.0, 1.0),
                        (v10, v11, 0.0, 1.0, 1.0, 1.0),
                        (v11, v01, 1.0, 1.0, 1.0, 0.0),
                        (v01, v00, 1.0, 0.0, 0.0, 0.0),
                    ];
                    for (a, b, r0, c0, r1, c1) in edges {
                        if (a < level && b >= level) || (b < level && a >= level) {
                            let t = if (b - a).abs() > f64::EPSILON {
                                (level - a) / (b - a)
                            } else {
                                0.0
                            };
                            points.push(to_screen(
                                row as f64 + r0 + (r1 - r0) * t,
                                column as f64 + c0 + (c1 - c0) * t,
                            ));
                        }
                    }
                    for pair in points.chunks_exact(2) {
                        if pair.len() == 2 {
                            shapes.push(PlotShape::Line {
                                points: vec![pair[0], pair[1]],
                                stroke: PlotStroke::new(
                                    1.0,
                                    lerp_color(
                                        self.low_color,
                                        self.high_color,
                                        (level - min) / span,
                                    ),
                                ),
                            });
                        }
                    }
                }
            }
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        _radius: f32,
    ) -> Option<PlotHit> {
        let rows = self.matrix.rows();
        let columns = self.matrix.columns();
        if rows < 2 || columns < 2 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.4;
        let dx = cursor.x - center.x;
        let dy = cursor.y - center.y;
        let distance = dx.hypot(dy);
        if distance > span || span <= 0.0 {
            return None;
        }
        let mut angle = (-dy).atan2(dx);
        if angle < 0.0 {
            angle += std::f32::consts::TAU;
        }
        let row = ((distance / span) * (rows - 1) as f32).round() as usize;
        let column = ((angle / std::f32::consts::TAU) * (columns - 1) as f32).round() as usize;
        let value = self.value(row.min(rows - 1), column.min(columns - 1))?;
        let label = format!(
            "{}: row={row}, col={column}, value={value:.3}",
            self.name.as_deref().unwrap_or("polar contour")
        );
        Some(PlotHit {
            point: crate::PlotPoint::new(column as f64, row as f64),
            screen: cursor,
            label,
        })
    }
}

impl PolarContour {
    fn value(&self, row: usize, column: usize) -> Option<f64> {
        self.matrix
            .z
            .get(row)?
            .get(column)
            .copied()
            .filter(|value| value.is_finite())
    }
}

fn lerp_color(a: Color32, b: Color32, t: f64) -> Color32 {
    let a = a.to_array();
    let b = b.to_array();
    let t = t.clamp(0.0, 1.0) as f32;
    Color32::from_rgba_unmultiplied(
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
        (a[3] as f32 + (b[3] as f32 - a[3] as f32) * t) as u8,
    )
}
