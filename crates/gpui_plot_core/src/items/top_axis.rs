//! 顶部 X 轴。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 绘制在绘图区顶部的 X 轴。
pub struct TopAxis {
    tick_count: usize,
    color: Color32,
    text_color: Color32,
    size: f32,
    label: Option<String>,
}

impl TopAxis {
    /// 创建顶部 X 轴。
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

    /// 设置文字大小。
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

impl Default for TopAxis {
    fn default() -> Self {
        Self::new()
    }
}

impl PlotItem for TopAxis {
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
        let y = rect.min.y;
        let bounds = transform.bounds();
        ticks(bounds.min_x, bounds.max_x, self.tick_count)
            .into_iter()
            .filter_map(|tick| {
                let screen = emath::pos2(transform.screen_x(tick), y);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, tick, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, tick, screen)| PlotHit {
                point: crate::PlotPoint::new(tick, bounds.max_y),
                screen,
                label: format!("x {tick:.1}"),
            })
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.base_rect();
        let y = rect.min.y;
        shapes.push(PlotShape::Line {
            points: vec![emath::pos2(rect.min.x, y), emath::pos2(rect.max.x, y)],
            stroke: PlotStroke::new(1.0, self.color),
        });
        let bounds = transform.bounds();
        for tick in ticks(bounds.min_x, bounds.max_x, self.tick_count) {
            let x = transform.screen_x(tick);
            shapes.push(PlotShape::Line {
                points: vec![emath::pos2(x, y), emath::pos2(x, y + 4.0)],
                stroke: PlotStroke::new(1.0, self.color),
            });
            shapes.push(PlotShape::Text {
                position: emath::pos2(x, y - 5.0),
                text: format!("{tick:.1}"),
                color: self.text_color,
                size: self.size,
                align: TextAlign::Center,
            });
        }
        if let Some(label) = &self.label {
            shapes.push(PlotShape::Text {
                position: emath::pos2(rect.center().x, y - 20.0),
                text: label.clone(),
                color: self.text_color,
                size: self.size,
                align: TextAlign::Center,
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
    fn top_axis_hit_tests_tick() {
        let axis = TopAxis::new();
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 10.0, 0.0, 1.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)),
        );
        let hit = axis
            .find_closest(pos2(0.0, 0.0), &transform, 5.0)
            .expect("tick hit");
        assert!(hit.label.contains("x"));
    }

    #[test]
    fn top_axis_renders_line_and_ticks() {
        let axis = TopAxis::new();
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 10.0, 0.0, 1.0),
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
    fn top_axis_renders_label() {
        let axis = TopAxis::new().label("Top X");
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 10.0, 0.0, 1.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)),
        );
        let mut shapes = Vec::new();
        PlotItem::shapes(&axis, &transform, &mut shapes);
        assert!(shapes.iter().any(|shape| matches!(
            shape,
            PlotShape::Text { text, .. } if text == "Top X"
        )));
    }
}
