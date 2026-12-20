//! 右侧 Y 轴装饰图元。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 右侧 Y 轴；用于 GraphPage 叠加的 Double-Y 图层。
pub struct RightAxis {
    tick_count: usize,
    color: Color32,
    text_color: Color32,
    size: f32,
    label: Option<String>,
}

impl RightAxis {
    /// 创建右侧 Y 轴。
    pub fn new() -> Self {
        Self {
            tick_count: 5,
            color: Color32::from_rgb(74, 74, 74),
            text_color: Color32::from_rgb(212, 212, 212),
            size: 11.0,
            label: None,
        }
    }

    /// 设置刻度数量。
    pub fn ticks(mut self, ticks: usize) -> Self {
        self.tick_count = ticks.max(2);
        self
    }

    /// 设置颜色。
    pub fn colors(mut self, axis: Color32, text: Color32) -> Self {
        self.color = axis;
        self.text_color = text;
        self
    }

    /// 设置标签字号。
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// 设置轴标题。
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Default for RightAxis {
    fn default() -> Self {
        Self::new()
    }
}

impl PlotItem for RightAxis {
    fn name(&self) -> Option<&str> {
        None
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let rect = transform.base_rect();
        let x = rect.max.x;
        let bounds = transform.bounds();
        ticks(bounds.min_y, bounds.max_y, self.tick_count)
            .into_iter()
            .filter_map(|tick| {
                let screen = emath::pos2(x, transform.screen_y(tick));
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, tick, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, tick, screen)| PlotHit {
                point: crate::PlotPoint::new(bounds.max_x, tick),
                screen,
                label: format!("y {tick:.1}"),
            })
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.base_rect();
        let x = rect.max.x;
        shapes.push(PlotShape::Line {
            points: vec![emath::pos2(x, rect.min.y), emath::pos2(x, rect.max.y)],
            stroke: PlotStroke::new(1.0, self.color),
        });
        let bounds = transform.bounds();
        let ticks = ticks(bounds.min_y, bounds.max_y, self.tick_count);
        for tick in &ticks {
            let y = transform.screen_y(*tick);
            shapes.push(PlotShape::Line {
                points: vec![emath::pos2(x - 4.0, y), emath::pos2(x, y)],
                stroke: PlotStroke::new(1.0, self.color),
            });
            shapes.push(PlotShape::Text {
                position: emath::pos2(x - 7.0, y),
                text: format!("{tick:.1}"),
                color: self.text_color,
                size: self.size,
                align: TextAlign::Right,
            });
        }
        if let Some(label) = &self.label {
            shapes.push(PlotShape::Text {
                position: emath::pos2(x + 34.0, rect.min.y - 8.0),
                text: label.clone(),
                color: self.text_color,
                size: self.size,
                align: TextAlign::Left,
            });
        }
    }
}

fn ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !min.is_finite() || !max.is_finite() || max <= min || count == 0 {
        return vec![min];
    }
    (0..=count)
        .map(|index| min + (max - min) * index as f64 / count as f64)
        .collect()
}

#[cfg(test)]
mod tests {
    use emath::{Rect, pos2};

    use super::*;

    #[test]
    fn right_axis_hit_tests_tick() {
        let axis = RightAxis::new();
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 1.0, 0.0, 10.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)),
        );
        let hit = axis
            .find_closest(pos2(100.0, 100.0), &transform, 5.0)
            .expect("tick hit");
        assert!(hit.label.contains("y"));
    }

    #[test]
    fn right_axis_renders_line_and_ticks() {
        let axis = RightAxis::new();
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 1.0, 0.0, 10.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)),
        );
        let mut shapes = Vec::new();
        PlotItem::shapes(&axis, &transform, &mut shapes);
        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, PlotShape::Text { .. }))
        );
        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, PlotShape::Line { .. }))
        );
    }

    #[test]
    fn right_axis_renders_label() {
        let axis = RightAxis::new().label("Right Y");
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 1.0, 0.0, 10.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)),
        );
        let mut shapes = Vec::new();
        PlotItem::shapes(&axis, &transform, &mut shapes);
        assert!(shapes.iter().any(|shape| matches!(
            shape,
            PlotShape::Text { text, .. } if text == "Right Y"
        )));
    }
}
