//! 分组柱状图 / 分组条形图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 多系列分组柱状图。
pub struct GroupedBarChart {
    series: Vec<Vec<f64>>,
    name: Option<String>,
    width: f64,
    horizontal: bool,
    colors: Vec<Color32>,
    errors: Vec<Vec<f64>>,
}

impl GroupedBarChart {
    /// 创建分组柱状图。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            name: None,
            width: 0.72,
            horizontal: false,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
            errors: Vec::new(),
        }
    }

    /// 设置组宽度。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// 水平绘制。
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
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

    /// 设置各系列的误差。
    pub fn errors(mut self, errors: Vec<Vec<f64>>) -> Self {
        self.errors = errors;
        self
    }

    fn categories(&self) -> usize {
        self.series.iter().map(Vec::len).max().unwrap_or(0)
    }

    fn range(&self) -> Option<(f64, f64)> {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for (series_index, series) in self.series.iter().enumerate() {
            for (category, value) in series.iter().copied().enumerate() {
                if !value.is_finite() {
                    continue;
                }
                let error = self
                    .errors
                    .get(series_index)
                    .and_then(|errors| errors.get(category))
                    .copied()
                    .filter(|error| error.is_finite())
                    .map(f64::abs)
                    .unwrap_or(0.0);
                min = min.min(value - error);
                max = max.max(value + error);
            }
        }
        if min.is_finite() && max.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }
}

impl PlotItem for GroupedBarChart {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        self.colors.first().copied()
    }

    fn bounds(&self) -> Option<PlotBounds> {
        let (min, max) = self.range()?;
        let categories = self.categories();
        if self.horizontal {
            Some(PlotBounds::new(min, max, 0.0, categories as f64))
        } else {
            Some(PlotBounds::new(0.0, categories as f64, min, max))
        }
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let series_count = self.series.len().max(1);
        let categories = self.categories();
        if categories == 0 {
            return;
        }
        let bar_width = self.width / series_count as f64;
        for (category, _) in (0..categories).enumerate() {
            for (series_index, series) in self.series.iter().enumerate() {
                let Some(value) = series
                    .get(category)
                    .copied()
                    .filter(|value| value.is_finite())
                else {
                    continue;
                };
                let offset = -self.width * 0.5 + bar_width * (series_index as f64 + 0.5);
                let color = self
                    .colors
                    .get(series_index % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247));
                let rect = if self.horizontal {
                    let a = transform.position_from_point(crate::PlotPoint::new(
                        0.0,
                        category as f64 + 0.5 + offset,
                    ));
                    let b = transform.position_from_point(crate::PlotPoint::new(
                        value,
                        category as f64 + 0.5 + offset,
                    ));
                    let half = (transform
                        .screen_y(category as f64 + 0.5 + offset + bar_width * 0.5)
                        - transform.screen_y(category as f64 + 0.5 + offset - bar_width * 0.5))
                    .abs()
                        * 0.5;
                    Rect::from_min_max(
                        pos2(a.x.min(b.x), a.y.min(b.y) - half),
                        pos2(a.x.max(b.x), a.y.max(b.y) + half),
                    )
                } else {
                    let a = transform.position_from_point(crate::PlotPoint::new(
                        category as f64 + 0.5 + offset,
                        0.0,
                    ));
                    let b = transform.position_from_point(crate::PlotPoint::new(
                        category as f64 + 0.5 + offset,
                        value,
                    ));
                    let half = (transform
                        .screen_x(category as f64 + 0.5 + offset + bar_width * 0.5)
                        - transform.screen_x(category as f64 + 0.5 + offset - bar_width * 0.5))
                    .abs()
                        * 0.5;
                    Rect::from_min_max(
                        pos2(a.x.min(b.x) - half, a.y.min(b.y)),
                        pos2(a.x.max(b.x) + half, a.y.max(b.y)),
                    )
                };
                shapes.push(PlotShape::Rect {
                    rect,
                    radius: 0.0,
                    fill: color,
                    stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
                });
                let error = self
                    .errors
                    .get(series_index)
                    .and_then(|errors| errors.get(category))
                    .copied()
                    .filter(|error| error.is_finite())
                    .map(f64::abs)
                    .unwrap_or(0.0);
                if error > 0.0 {
                    let stroke = PlotStroke::new(1.0, color);
                    if self.horizontal {
                        let center = category as f64 + 0.5 + offset;
                        let low = transform
                            .position_from_point(crate::PlotPoint::new(value - error, center));
                        let high = transform
                            .position_from_point(crate::PlotPoint::new(value + error, center));
                        let half = (transform.screen_y(center + bar_width * 0.5)
                            - transform.screen_y(center - bar_width * 0.5))
                        .abs()
                            * 0.5;
                        shapes.push(PlotShape::Line {
                            points: vec![low, high],
                            stroke,
                        });
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(low.x, low.y - half), pos2(low.x, low.y + half)],
                            stroke,
                        });
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(high.x, high.y - half), pos2(high.x, high.y + half)],
                            stroke,
                        });
                    } else {
                        let center = category as f64 + 0.5 + offset;
                        let low = transform
                            .position_from_point(crate::PlotPoint::new(center, value - error));
                        let high = transform
                            .position_from_point(crate::PlotPoint::new(center, value + error));
                        let half = (transform.screen_x(center + bar_width * 0.5)
                            - transform.screen_x(center - bar_width * 0.5))
                        .abs()
                            * 0.5;
                        shapes.push(PlotShape::Line {
                            points: vec![low, high],
                            stroke,
                        });
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(low.x - half, low.y), pos2(low.x + half, low.y)],
                            stroke,
                        });
                        shapes.push(PlotShape::Line {
                            points: vec![pos2(high.x - half, high.y), pos2(high.x + half, high.y)],
                            stroke,
                        });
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
        let data = transform.plot_from_screen(cursor);
        let categories = self.categories();
        let series_count = self.series.len().max(1);
        if categories == 0 {
            return None;
        }
        let bar_width = self.width / series_count as f64;
        for category in 0..categories {
            for (series_index, series) in self.series.iter().enumerate() {
                let Some(value) = series
                    .get(category)
                    .copied()
                    .filter(|value| value.is_finite())
                else {
                    continue;
                };
                let offset = -self.width * 0.5 + bar_width * (series_index as f64 + 0.5);
                let inside = if self.horizontal {
                    data.y >= category as f64 + 0.5 + offset - bar_width * 0.5
                        && data.y <= category as f64 + 0.5 + offset + bar_width * 0.5
                        && data.x >= 0.0f64.min(value)
                        && data.x <= 0.0f64.max(value)
                } else {
                    data.x >= category as f64 + 0.5 + offset - bar_width * 0.5
                        && data.x <= category as f64 + 0.5 + offset + bar_width * 0.5
                        && data.y >= 0.0f64.min(value)
                        && data.y <= 0.0f64.max(value)
                };
                if !inside {
                    continue;
                }
                let label = format!(
                    "{}: series={series_index}, category={category}, value={value:.3}",
                    self.name.as_deref().unwrap_or("grouped bars")
                );
                let point = if self.horizontal {
                    crate::PlotPoint::new(value, category as f64 + 0.5 + offset)
                } else {
                    crate::PlotPoint::new(category as f64 + 0.5 + offset, value)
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

#[cfg(test)]
mod tests {
    use emath::{Rect, pos2};

    use super::*;
    use crate::item::PlotItem;

    #[test]
    fn grouped_bar_errors_expand_bounds() {
        let chart =
            GroupedBarChart::new(vec![vec![1.0], vec![2.0]]).errors(vec![vec![0.5], vec![0.25]]);
        let bounds = chart.bounds().unwrap();
        assert!((bounds.min_y - 0.5).abs() < 1e-12);
        assert!((bounds.max_y - 2.25).abs() < 1e-12);
    }

    #[test]
    fn grouped_bar_errors_render_bars_and_caps() {
        let chart = GroupedBarChart::new(vec![vec![1.0]]).errors(vec![vec![0.5]]);
        let transform = PlotTransform::new(
            chart.bounds().unwrap(),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0)),
        );
        let mut shapes = Vec::new();
        chart.shapes(&transform, &mut shapes);
        assert_eq!(
            shapes
                .iter()
                .filter(|shape| matches!(shape, PlotShape::Rect { .. }))
                .count(),
            1
        );
        assert_eq!(
            shapes
                .iter()
                .filter(|shape| matches!(shape, PlotShape::Line { .. }))
                .count(),
            3
        );
    }
}
