//! 折线图元。

use std::sync::Arc;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoints,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 折线连接方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineMode {
    /// 直线连接。
    #[default]
    Linear,
    /// 水平阶梯。
    HorizontalStep,
    /// 垂直阶梯。
    VerticalStep,
    /// 样条插值。
    Spline,
}

/// 折线。
pub struct Line {
    points: PlotPoints,
    name: Option<String>,
    stroke: PlotStroke,
    marker_radius: Option<f32>,
    mode: LineMode,
    error_x: Option<Arc<[f64]>>,
    error_y: Option<Arc<[f64]>>,
}

impl Line {
    /// 创建折线。
    pub fn new(points: impl Into<PlotPoints>) -> Self {
        Self {
            points: points.into(),
            name: None,
            stroke: PlotStroke::default(),
            marker_radius: None,
            mode: LineMode::Linear,
            error_x: None,
            error_y: None,
        }
    }

    /// 设置图例名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置描边。
    pub fn stroke(mut self, stroke: PlotStroke) -> Self {
        self.stroke = stroke;
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.stroke.color = color;
        self
    }

    /// 设置线宽。
    pub fn width(mut self, width: f32) -> Self {
        self.stroke.width = width;
        self
    }

    /// 在折线上的每个数据点显示标记。
    pub fn markers(mut self, radius: f32) -> Self {
        self.marker_radius = Some(radius);
        self
    }

    /// 设置曲线连接方式。
    pub fn mode(mut self, mode: LineMode) -> Self {
        self.mode = mode;
        self
    }

    /// 设置 X 误差。
    pub fn error_x(mut self, errors: impl Into<Arc<[f64]>>) -> Self {
        self.error_x = Some(errors.into());
        self
    }

    /// 设置 Y 误差。
    pub fn error_y(mut self, errors: impl Into<Arc<[f64]>>) -> Self {
        self.error_y = Some(errors.into());
        self
    }
}

impl PlotItem for Line {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.stroke.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let mut bounds = self.points.bounds()?;
        let range = self.points.bounds()?;
        if let Some(errors) = &self.error_y {
            for (index, error) in errors.iter().copied().enumerate() {
                if let Some(point) = self.points.resolve(range.min_x..=range.max_x).get(index) {
                    if error.is_finite() {
                        bounds.include(crate::PlotPoint::new(point.x, point.y - error));
                        bounds.include(crate::PlotPoint::new(point.x, point.y + error));
                    }
                }
            }
        }
        if let Some(errors) = &self.error_x {
            for (index, error) in errors.iter().copied().enumerate() {
                if let Some(point) = self.points.resolve(range.min_x..=range.max_x).get(index) {
                    if error.is_finite() {
                        bounds.include(crate::PlotPoint::new(point.x - error, point.y));
                        bounds.include(crate::PlotPoint::new(point.x + error, point.y));
                    }
                }
            }
        }
        Some(bounds)
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let points = self.points.resolve(range);
        let projected = points
            .iter()
            .copied()
            .filter(|point| point.is_finite())
            .map(|point| transform.position_from_point(point))
            .collect::<Vec<_>>();
        if projected.len() >= 2 {
            let line_points = interpolate(&projected, self.mode);
            shapes.push(PlotShape::Line {
                points: line_points,
                stroke: self.stroke,
            });
        }
        if let Some(radius) = self.marker_radius {
            for center in &projected {
                shapes.push(PlotShape::Circle {
                    center: *center,
                    radius,
                    fill: self.stroke.color,
                    stroke: None::<PlotStroke>,
                });
            }
        }
        for (index, point) in points.iter().enumerate() {
            if !point.is_finite() {
                continue;
            }
            let center = transform.position_from_point(*point);
            if let Some(error) = self
                .error_y
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite())
            {
                let top =
                    transform.position_from_point(crate::PlotPoint::new(point.x, point.y + error));
                let bottom =
                    transform.position_from_point(crate::PlotPoint::new(point.x, point.y - error));
                shapes.push(PlotShape::Line {
                    points: vec![top, bottom],
                    stroke: PlotStroke::new(1.0, self.stroke.color),
                });
                let cap = 3.0;
                for y in [top.y, bottom.y] {
                    shapes.push(PlotShape::Line {
                        points: vec![
                            emath::pos2(center.x - cap, y),
                            emath::pos2(center.x + cap, y),
                        ],
                        stroke: PlotStroke::new(1.0, self.stroke.color),
                    });
                }
            }
            if let Some(error) = self
                .error_x
                .as_ref()
                .and_then(|errors| errors.get(index))
                .copied()
                .filter(|error| error.is_finite())
            {
                let left =
                    transform.position_from_point(crate::PlotPoint::new(point.x - error, point.y));
                let right =
                    transform.position_from_point(crate::PlotPoint::new(point.x + error, point.y));
                shapes.push(PlotShape::Line {
                    points: vec![left, right],
                    stroke: PlotStroke::new(1.0, self.stroke.color),
                });
                let cap = 3.0;
                for x in [left.x, right.x] {
                    shapes.push(PlotShape::Line {
                        points: vec![
                            emath::pos2(x, center.y - cap),
                            emath::pos2(x, center.y + cap),
                        ],
                        stroke: PlotStroke::new(1.0, self.stroke.color),
                    });
                }
            }
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let range = transform.bounds().min_x..=transform.bounds().max_x;
        let mut best: Option<(f32, PlotHit)> = None;
        for point in self.points.resolve(range) {
            if !point.is_finite() {
                continue;
            }
            let screen = transform.position_from_point(point);
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance <= radius {
                let label = match self.name.as_deref() {
                    Some(name) => format!("{name}: x={:.3}, y={:.3}", point.x, point.y),
                    None => format!("x={:.3}, y={:.3}", point.x, point.y),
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

fn interpolate(points: &[emath::Pos2], mode: LineMode) -> Vec<emath::Pos2> {
    if points.len() < 2 || mode == LineMode::Linear {
        return points.to_vec();
    }
    let mut output = Vec::new();
    match mode {
        LineMode::Linear => {
            return points.to_vec();
        }
        LineMode::HorizontalStep => {
            output.push(points[0]);
            for pair in points.windows(2) {
                output.push(emath::pos2(pair[1].x, pair[0].y));
                output.push(pair[1]);
            }
        }
        LineMode::VerticalStep => {
            output.push(points[0]);
            for pair in points.windows(2) {
                output.push(emath::pos2(pair[0].x, pair[1].y));
                output.push(pair[1]);
            }
        }
        LineMode::Spline => {
            output.push(points[0]);
            for index in 0..points.len() - 1 {
                let p0 = if index == 0 {
                    points[0]
                } else {
                    points[index - 1]
                };
                let p1 = points[index];
                let p2 = points[index + 1];
                let p3 = if index + 2 < points.len() {
                    points[index + 2]
                } else {
                    points[points.len() - 1]
                };
                for step in 1..=8 {
                    let t = step as f32 / 8.0;
                    let t2 = t * t;
                    let t3 = t2 * t;
                    let x = 0.5
                        * ((2.0 * p1.x)
                            + (-p0.x + p2.x) * t
                            + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                            + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
                    let y = 0.5
                        * ((2.0 * p1.y)
                            + (-p0.y + p2.y) * t
                            + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                            + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
                    output.push(emath::pos2(x, y));
                }
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use emath::{Rect, pos2, vec2};

    use crate::{bounds::PlotBounds, data::PlotPoint, transform::PlotTransform};

    use super::*;

    fn transform() -> PlotTransform {
        PlotTransform::new(
            PlotBounds::new(0.0, 10.0, 0.0, 10.0),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)),
        )
    }

    #[test]
    fn line_projects_points_to_screen() {
        let data: Arc<[PlotPoint]> =
            vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(10.0, 10.0)].into();
        let line = Line::new(data);
        let mut shapes = Vec::new();
        line.shapes(&transform(), &mut shapes);
        match &shapes[0] {
            PlotShape::Line { points, .. } => {
                assert_eq!(points[0], pos2(0.0, 100.0));
                assert_eq!(points[1], pos2(100.0, 0.0));
            }
            _ => panic!("expected line"),
        }
    }

    #[test]
    fn line_bounds_are_data_bounds() {
        let data: Arc<[PlotPoint]> =
            vec![PlotPoint::new(-1.0, 2.0), PlotPoint::new(3.0, 4.0)].into();
        let bounds = Line::new(data).bounds().unwrap();
        assert_eq!(bounds, PlotBounds::new(-1.0, 3.0, 2.0, 4.0));
    }
}
