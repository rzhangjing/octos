//! Kite Diagram。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// Kite Diagram；每个 Y 系列沿纵向堆叠。
pub struct KiteDiagram {
    x: Vec<f64>,
    series: Vec<Vec<f64>>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
}

impl KiteDiagram {
    /// 创建 Kite Diagram。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            x: Vec::new(),
            series,
            labels: Vec::new(),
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

    /// 设置 X 值。
    /// 输入：`self`、`x`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn x(mut self, x: impl IntoIterator<Item = f64>) -> Self {
        self.x = x.into_iter().collect();
        self
    }

    /// 设置系列标签。
    /// 输入：`self`、`labels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn labels(mut self, labels: impl IntoIterator<Item = String>) -> Self {
        self.labels = labels.into_iter().collect();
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

    /// 设置颜色。
    /// 输入：`self`、`colors`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }
}

impl PlotItem for KiteDiagram {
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
        self.colors.first().copied()
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        let count = self.series.iter().map(Vec::len).max().unwrap_or(0);
        if count == 0 {
            return None;
        }
        let (min_x, max_x) = if self.x.len() >= 2 {
            (
                self.x.iter().copied().fold(f64::INFINITY, f64::min),
                self.x.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        } else {
            (0.0, (count - 1).max(1) as f64)
        };
        Some(PlotBounds::new(
            min_x,
            max_x,
            0.0,
            self.series.len().max(1) as f64,
        ))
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
        let count = self.series.iter().map(Vec::len).max().unwrap_or(0);
        self.series
            .iter()
            .enumerate()
            .flat_map(|(series_index, series)| {
                let baseline = series_index as f64 + 0.5;
                series
                    .iter()
                    .enumerate()
                    .filter(|(_, value)| value.is_finite())
                    .map(move |(index, value)| {
                        let x = self
                            .x
                            .get(index)
                            .copied()
                            .unwrap_or(index as f64 / (count.saturating_sub(1).max(1)) as f64);
                        let y = baseline + value.abs() * 0.42;
                        (series_index, index, *value, crate::PlotPoint::new(x, y))
                    })
            })
            .filter_map(|(series_index, index, value, point)| {
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((
                    distance,
                    series_index,
                    index,
                    value,
                    point,
                    screen,
                ))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, series_index, index, value, point, screen)| PlotHit {
                point,
                screen,
                label: format!(
                    "series {} point {}: {:.2}",
                    series_index + 1,
                    index + 1,
                    value
                ),
            })
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let count = self.series.iter().map(Vec::len).max().unwrap_or(0);
        if count == 0 {
            return;
        }
        for (series_index, series) in self.series.iter().enumerate() {
            if series.is_empty() {
                continue;
            }
            let baseline = series_index as f64 + 0.5;
            let scale = 0.42;
            let mut upper = Vec::with_capacity(series.len());
            let mut lower = Vec::with_capacity(series.len());
            for (index, value) in series.iter().copied().enumerate() {
                let x = self
                    .x
                    .get(index)
                    .copied()
                    .unwrap_or(index as f64 / (count.saturating_sub(1).max(1)) as f64);
                let magnitude = if value.is_finite() { value.abs() } else { 0.0 };
                upper.push(
                    transform.position_from_point(crate::PlotPoint::new(
                        x,
                        baseline + magnitude * scale,
                    )),
                );
                lower.push(
                    transform.position_from_point(crate::PlotPoint::new(
                        x,
                        baseline - magnitude * scale,
                    )),
                );
            }
            let mut points = upper;
            points.extend(lower.into_iter().rev());
            let color = self
                .colors
                .get(series_index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            shapes.push(PlotShape::Polygon {
                points,
                fill: Some(Color32::from_rgba_unmultiplied(
                    color.to_array()[0],
                    color.to_array()[1],
                    color.to_array()[2],
                    170,
                )),
                stroke: Some(PlotStroke::new(0.8, color)),
            });
            if let Some(label) = self.labels.get(series_index) {
                let position = transform.position_from_point(crate::PlotPoint::new(
                    self.x.first().copied().unwrap_or(0.0),
                    baseline,
                ));
                shapes.push(PlotShape::Text {
                    position: emath::pos2(position.x - 6.0, position.y),
                    text: label.clone(),
                    color: Color32::from_rgb(220, 220, 220),
                    size: 10.0,
                    align: TextAlign::Right,
                });
            }
        }
    }
}
