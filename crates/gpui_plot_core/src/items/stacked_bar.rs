//! 堆叠柱状图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::{PlotHit, PlotItem},
    shape::PlotShape,
    transform::PlotTransform,
};

/// 堆叠柱状图。
pub struct StackedBarChart {
    series: Vec<Vec<f64>>,
    width: f64,
    name: Option<String>,
    colors: Vec<Color32>,
    horizontal: bool,
}

impl StackedBarChart {
    /// 创建堆叠柱状图；`series` 中每个 Vec 是一组数据。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            width: 0.62,
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            horizontal: false,
        }
    }

    /// 设置列宽。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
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

    /// 是否绘制水平堆叠柱。
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    fn category_count(&self) -> usize {
        self.series.iter().map(Vec::len).max().unwrap_or(0)
    }
}

impl PlotItem for StackedBarChart {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        self.colors.first().copied()
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let categories = self.category_count();
        if categories == 0 {
            return None;
        }
        let mut min_y = 0.0_f64;
        let mut max_y = 0.0_f64;
        for category in 0..categories {
            let mut positive = 0.0;
            let mut negative = 0.0;
            for series in &self.series {
                let value = series.get(category).copied().unwrap_or(0.0);
                if !value.is_finite() {
                    continue;
                }
                if value >= 0.0 {
                    positive += value;
                } else {
                    negative += value;
                }
            }
            min_y = min_y.min(negative);
            max_y = max_y.max(positive);
        }
        if self.horizontal {
            Some(PlotBounds::new(min_y, max_y, -0.5, categories as f64 - 0.5))
        } else {
            Some(PlotBounds::new(-0.5, categories as f64 - 0.5, min_y, max_y))
        }
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let categories = self.category_count();
        for category in 0..categories {
            let mut positive = 0.0;
            let mut negative = 0.0;
            for (series_index, series) in self.series.iter().enumerate() {
                let value = series.get(category).copied().unwrap_or(0.0);
                if !value.is_finite() || value == 0.0 {
                    continue;
                }
                let (start, end) = if value > 0.0 {
                    let start = positive;
                    positive += value;
                    (start, positive)
                } else {
                    let start = negative;
                    negative += value;
                    (start, negative)
                };
                let (a, b) = if self.horizontal {
                    (
                        transform.position_from_point(PlotPoint::new(
                            start,
                            category as f64 - self.width * 0.5,
                        )),
                        transform.position_from_point(PlotPoint::new(
                            end,
                            category as f64 + self.width * 0.5,
                        )),
                    )
                } else {
                    (
                        transform.position_from_point(PlotPoint::new(
                            category as f64 - self.width * 0.5,
                            start,
                        )),
                        transform.position_from_point(PlotPoint::new(
                            category as f64 + self.width * 0.5,
                            end,
                        )),
                    )
                };
                let rect = Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                );
                let color = self
                    .colors
                    .get(series_index % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247));
                shapes.push(PlotShape::Rect {
                    rect,
                    radius: 0.0,
                    fill: color,
                    stroke: None,
                });
            }
        }
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        _radius: f32,
    ) -> Option<PlotHit> {
        let data = transform.plot_from_screen(cursor);
        let categories = self.category_count();
        for category in 0..categories {
            let mut positive = 0.0;
            let mut negative = 0.0;
            for (series_index, series) in self.series.iter().enumerate() {
                let value = series.get(category).copied().unwrap_or(0.0);
                if !value.is_finite() || value == 0.0 {
                    continue;
                }
                let (start, end) = if value > 0.0 {
                    let start = positive;
                    positive += value;
                    (start, positive)
                } else {
                    let start = negative;
                    negative += value;
                    (start, negative)
                };
                let inside = if self.horizontal {
                    data.y >= category as f64 - self.width * 0.5
                        && data.y <= category as f64 + self.width * 0.5
                        && data.x >= start.min(end)
                        && data.x <= start.max(end)
                } else {
                    data.x >= category as f64 - self.width * 0.5
                        && data.x <= category as f64 + self.width * 0.5
                        && data.y >= start.min(end)
                        && data.y <= start.max(end)
                };
                if !inside {
                    continue;
                }
                let label = format!(
                    "{}: series={series_index}, category={category}, value={value:.3}",
                    self.name.as_deref().unwrap_or("stacked bars")
                );
                let point = if self.horizontal {
                    PlotPoint::new((start + end) * 0.5, category as f64)
                } else {
                    PlotPoint::new(category as f64, (start + end) * 0.5)
                };
                return Some(PlotHit {
                    point,
                    screen: transform.position_from_point(point),
                    label,
                });
            }
        }
        None
    }
}
