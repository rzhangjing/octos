//! 雷达图。

use ecolor::Color32;
use emath::pos2;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 雷达图（Spider Plot）。
pub struct Radar {
    series: Vec<Vec<f64>>,
    labels: Vec<String>,
    name: Option<String>,
    colors: Vec<Color32>,
    levels: usize,
    show_labels: bool,
    filled: bool,
    show_line: bool,
    show_markers: bool,
}

impl Radar {
    /// 创建雷达图。
    /// 输入：`series`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(series: Vec<Vec<f64>>) -> Self {
        Self {
            series,
            labels: Vec::new(),
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
            ],
            levels: 4,
            show_labels: true,
            filled: false,
            show_line: true,
            show_markers: true,
        }
    }

    /// 设置轴标签。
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

    /// 设置同心网格级数。
    /// 输入：`self`、`levels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn levels(mut self, levels: usize) -> Self {
        self.levels = levels.max(1);
        self
    }

    /// 是否显示轴标签。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn show_labels(mut self, show: bool) -> Self {
        self.show_labels = show;
        self
    }

    /// 是否填充系列多边形。
    /// 输入：`self`、`filled`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    /// 是否绘制系列折线。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn line(mut self, show: bool) -> Self {
        self.show_line = show;
        self
    }

    /// 是否绘制数据点。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn markers(mut self, show: bool) -> Self {
        self.show_markers = show;
        self
    }

    /// 功能：坐标轴数量（`axis_count`）。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn axis_count(&self) -> usize {
        self.series
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(self.labels.len())
    }

    /// 功能：最大值（`max_value`）。
    /// 输入：`self`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn max_value(&self) -> f64 {
        self.series
            .iter()
            .flat_map(|values| values.iter().copied())
            .filter(|value| value.is_finite())
            .fold(0.0_f64, f64::max)
            .max(1e-9)
    }
}

impl PlotItem for Radar {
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
        None
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.38;
        let count = self.axis_count();
        if count < 3 || radius <= 0.0 {
            return;
        }
        let max_value = self.max_value();
        let angle = |index: usize| {
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * index as f32 / count as f32
        };

        for level in 1..=self.levels {
            let scale = level as f32 / self.levels as f32;
            let mut points = Vec::with_capacity(count + 1);
            for index in 0..count {
                let a = angle(index);
                points.push(pos2(
                    center.x + radius * scale * a.cos(),
                    center.y + radius * scale * a.sin(),
                ));
            }
            points.push(points[0]);
            shapes.push(PlotShape::Line {
                points,
                stroke: PlotStroke::new(1.0, Color32::from_rgb(64, 64, 64)),
            });
        }
        for index in 0..count {
            let a = angle(index);
            shapes.push(PlotShape::Line {
                points: vec![
                    center,
                    pos2(center.x + radius * a.cos(), center.y + radius * a.sin()),
                ],
                stroke: PlotStroke::new(1.0, Color32::from_rgb(64, 64, 64)),
            });
            if self.show_labels {
                if let Some(label) = self.labels.get(index) {
                    shapes.push(PlotShape::Text {
                        position: pos2(
                            center.x + radius * 1.12 * a.cos(),
                            center.y + radius * 1.12 * a.sin(),
                        ),
                        text: label.clone(),
                        color: Color32::from_rgb(212, 212, 212),
                        size: 11.0,
                        align: TextAlign::Center,
                    });
                }
            }
        }

        for (series_index, values) in self.series.iter().enumerate() {
            let color = self
                .colors
                .get(series_index % self.colors.len().max(1))
                .copied()
                .unwrap_or(Color32::from_rgb(79, 143, 247));
            let mut points = Vec::with_capacity(count);
            for index in 0..count {
                let value = values.get(index).copied().unwrap_or(0.0).max(0.0);
                let scale = (value / max_value) as f32;
                let a = angle(index);
                points.push(pos2(
                    center.x + radius * scale * a.cos(),
                    center.y + radius * scale * a.sin(),
                ));
            }
            let mut closed = points.clone();
            closed.push(points[0]);
            if self.filled {
                let [r, g, b, _] = color.to_array();
                shapes.push(PlotShape::Polygon {
                    points: closed.clone(),
                    fill: Some(Color32::from_rgba_unmultiplied(r, g, b, 70)),
                    stroke: Some(PlotStroke::new(1.5, color)),
                });
            }
            if self.show_line {
                shapes.push(PlotShape::Line {
                    points: closed,
                    stroke: PlotStroke::new(1.5, color),
                });
            }
            if self.show_markers {
                for point in points {
                    shapes.push(PlotShape::Circle {
                        center: point,
                        radius: 2.5,
                        fill: color,
                        stroke: None,
                    });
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
        let rect = transform.rect();
        let center = rect.center();
        let span = rect.width().min(rect.height()) * 0.38;
        let count = self.axis_count();
        if count < 3 || span <= 0.0 {
            return None;
        }
        let max_value = self.max_value();
        let mut best: Option<(f32, PlotHit)> = None;
        for (series_index, values) in self.series.iter().enumerate() {
            for index in 0..count {
                let value = values.get(index).copied().unwrap_or(0.0).max(0.0);
                let a = -std::f32::consts::FRAC_PI_2
                    + std::f32::consts::TAU * index as f32 / count as f32;
                let scale = (value / max_value) as f32;
                let point = pos2(
                    center.x + span * scale * a.cos(),
                    center.y + span * scale * a.sin(),
                );
                let distance = (point.x - cursor.x).hypot(point.y - cursor.y);
                if distance > radius {
                    continue;
                }
                let axis = self
                    .labels
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("axis {index}"));
                let label = format!("series {series_index}: {axis}={value:.3}");
                let hit = PlotHit {
                    point: crate::PlotPoint::new(index as f64, value),
                    screen: point,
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
