//! 行式折线图 / Row-wise Line Series。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 每一行绘制一条折线，列作为 X 位置。
pub struct RowLine {
    rows: Vec<Vec<f64>>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl RowLine {
    /// 创建行式折线图。
    pub fn new(rows: Vec<Vec<f64>>) -> Self {
        Self {
            rows,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    fn columns(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }
}

impl PlotItem for RowLine {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        self.colors.first().copied()
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let columns = self.columns();
        if columns < 2 {
            return None;
        }
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for row in &self.rows {
            for value in row.iter().copied().filter(|value| value.is_finite()) {
                min = min.min(value);
                max = max.max(value);
            }
        }
        if min.is_finite() && max.is_finite() {
            Some(PlotBounds::new(0.0, (columns - 1) as f64, min, max))
        } else {
            None
        }
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        for (row_index, row) in self.rows.iter().enumerate() {
            let points = row
                .iter()
                .enumerate()
                .filter(|(_, value)| value.is_finite())
                .map(|(index, value)| {
                    transform.position_from_point(crate::PlotPoint::new(index as f64, *value))
                })
                .collect::<Vec<_>>();
            if points.len() >= 2 {
                shapes.push(PlotShape::Line {
                    points,
                    stroke: PlotStroke::new(
                        1.2,
                        self.colors
                            .get(row_index % self.colors.len().max(1))
                            .copied()
                            .unwrap_or(Color32::from_rgb(79, 143, 247)),
                    ),
                });
            }
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let mut best: Option<(f32, PlotHit)> = None;
        for (row_index, row) in self.rows.iter().enumerate() {
            for (column, value) in row.iter().copied().enumerate() {
                if !value.is_finite() {
                    continue;
                }
                let point = crate::PlotPoint::new(column as f64, value);
                let screen = transform.position_from_point(point);
                let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
                if distance > radius {
                    continue;
                }
                let label = format!(
                    "{}: row={row_index}, column={column}, value={value:.3}",
                    self.name.as_deref().unwrap_or("row line")
                );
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
