//! 边缘刻度图 / Rug。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// Rug 所在边。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RugAxis {
    /// 底部。
    #[default]
    Bottom,
    /// 顶部。
    Top,
    /// 左侧。
    Left,
    /// 右侧。
    Right,
}

/// 边缘刻度图。
pub struct Rug {
    values: Vec<f64>,
    axis: RugAxis,
    length: f32,
    color: Color32,
    name: Option<String>,
}

impl Rug {
    /// 创建 Rug 图。
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            values: values.into_iter().collect(),
            axis: RugAxis::Bottom,
            length: 8.0,
            color: Color32::from_rgb(79, 143, 247),
            name: None,
        }
    }

    /// 设置所在边。
    pub fn axis(mut self, axis: RugAxis) -> Self {
        self.axis = axis;
        self
    }

    /// 设置刻度长度。
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }
}

impl PlotItem for Rug {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.rect();
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            let (a, b) = match self.axis {
                RugAxis::Bottom => {
                    let x = transform.screen_x(value);
                    (
                        emath::pos2(x, rect.max.y),
                        emath::pos2(x, rect.max.y - self.length),
                    )
                }
                RugAxis::Top => {
                    let x = transform.screen_x(value);
                    (
                        emath::pos2(x, rect.min.y),
                        emath::pos2(x, rect.min.y + self.length),
                    )
                }
                RugAxis::Left => {
                    let y = transform.screen_y(value);
                    (
                        emath::pos2(rect.min.x, y),
                        emath::pos2(rect.min.x + self.length, y),
                    )
                }
                RugAxis::Right => {
                    let y = transform.screen_y(value);
                    (
                        emath::pos2(rect.max.x, y),
                        emath::pos2(rect.max.x - self.length, y),
                    )
                }
            };
            shapes.push(PlotShape::Line {
                points: vec![a, b],
                stroke: PlotStroke::new(1.0, self.color),
            });
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let rect = transform.rect();
        let mut best: Option<(f32, PlotHit)> = None;
        for value in self
            .values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
        {
            let screen = match self.axis {
                RugAxis::Bottom => emath::pos2(transform.screen_x(value), rect.max.y),
                RugAxis::Top => emath::pos2(transform.screen_x(value), rect.min.y),
                RugAxis::Left => emath::pos2(rect.min.x, transform.screen_y(value)),
                RugAxis::Right => emath::pos2(rect.max.x, transform.screen_y(value)),
            };
            let distance = (screen.x - cursor.x).hypot(screen.y - cursor.y);
            if distance > radius {
                continue;
            }
            let label = format!("{}: {value:.3}", self.name.as_deref().unwrap_or("rug"));
            let hit = PlotHit {
                point: crate::PlotPoint::new(value, value),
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
        best.map(|(_, hit)| hit)
    }
}
