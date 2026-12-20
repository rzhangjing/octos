//! 笛卡尔折线、柱和基础系列构建。

use super::*;

impl DataPlot {
    /// 功能：构建cartesian折线图元集合（`build_cartesian_line_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_cartesian_line_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_cartesian_line_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_cartesian_line_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::Line
            | GraphType::LineSymbol
            | GraphType::LineErrorY
            | GraphType::LineErrorX
            | GraphType::LineErrorXY
            | GraphType::HorizontalStep
            | GraphType::VerticalStep
            | GraphType::Spline => {
                let points = self.points(table).ok_or("Line requires an X/Y column")?;
                let mut line = Line::new(points).name(self.graph_type.name());
                if self.graph_type == GraphType::LineSymbol {
                    line = line.markers(3.0);
                }
                if self.graph_type == GraphType::HorizontalStep {
                    line = line.mode(LineMode::HorizontalStep);
                }
                if self.graph_type == GraphType::VerticalStep {
                    line = line.mode(LineMode::VerticalStep);
                }
                if self.graph_type == GraphType::Spline {
                    line = line.mode(LineMode::Spline);
                }
                if let Some(error) = &self.mapping.error_y {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    line = line.error_y(values.to_vec());
                }
                if let Some(error) = &self.mapping.error_x {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    line = line.error_x(values.to_vec());
                }
                plot.line(line);
                Ok(true)
            }
            GraphType::BinnedScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("BinnedScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let count = x.len().min(y.len());
                let mut pairs = (0..count)
                    .filter_map(|index| {
                        let (x, y) = (x[index], y[index]);
                        (x.is_finite() && y.is_finite()).then_some((x, y))
                    })
                    .collect::<Vec<_>>();
                if pairs.is_empty() {
                    return Err("BinnedScatter requires finite data".into());
                }
                pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let min_x = pairs.first().map(|pair| pair.0).unwrap_or(0.0);
                let max_x = pairs.last().map(|pair| pair.0).unwrap_or(1.0);
                let bins = 20usize;
                let span = if max_x > min_x { max_x - min_x } else { 1.0 };
                let mut sum = vec![0.0; bins];
                let mut counts = vec![0usize; bins];
                for (x, y) in pairs {
                    let bin = ((x - min_x) / span * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[bin] += y;
                    counts[bin] += 1;
                }
                let points = (0..bins)
                    .filter_map(|bin| {
                        (counts[bin] > 0).then_some(PlotPoint::new(
                            min_x + span * (bin as f64 + 0.5) / bins as f64,
                            sum[bin] / counts[bin] as f64,
                        ))
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Scatter
            | GraphType::ScatterErrorY
            | GraphType::ScatterErrorX
            | GraphType::ScatterErrorXY
            | GraphType::Bubble
            | GraphType::BubbleErrorY
            | GraphType::BubbleErrorX
            | GraphType::BubbleErrorXY
            | GraphType::ColorMappedScatter
            | GraphType::ColorMappedBubble => {
                let points = self.points(table).ok_or("Scatter requires an X/Y column")?;
                let mut points = Points::new(points).name(self.graph_type.name());
                let len = table.len();
                if let Some(error) = &self.mapping.error_y {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    points = points.error_y(values.to_vec());
                }
                if let Some(error) = &self.mapping.error_x {
                    let values = table.f64(&error.0).ok_or("missing error column")?;
                    points = points.error_x(values.to_vec());
                }
                if matches!(
                    self.graph_type,
                    GraphType::Bubble
                        | GraphType::BubbleErrorY
                        | GraphType::BubbleErrorX
                        | GraphType::BubbleErrorXY
                        | GraphType::ColorMappedBubble
                ) {
                    if let Some(sizes) = self.sizes(table, len) {
                        points = points.sizes(sizes);
                    }
                }
                if matches!(
                    self.graph_type,
                    GraphType::ColorMappedScatter | GraphType::ColorMappedBubble
                ) {
                    if let Some(colors) = self.colors(table, len) {
                        points = points.colors(colors);
                    }
                }
                plot.points(points);
                Ok(true)
            }
            GraphType::Column | GraphType::ColumnLabel | GraphType::ColumnErrorY => {
                let y = self.y_column(table).ok_or("Column requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62))
                    .collect::<Vec<_>>();
                let mut chart = BarChart::new(bars).name(self.graph_type.name());
                if self.graph_type == GraphType::ColumnLabel {
                    let labels = self.labels(table, y.len()).unwrap_or_else(|| {
                        y.iter()
                            .map(|value| format!("{value:.2}"))
                            .collect::<Vec<_>>()
                    });
                    chart = chart.labels(labels);
                }
                if self.graph_type == GraphType::ColumnErrorY {
                    let error = self
                        .mapping
                        .error_y
                        .as_ref()
                        .ok_or("ColumnErrorY requires .error_y()")?;
                    let error = table.f64(&error.0).ok_or("missing error column")?;
                    chart = chart.error_y(error.to_vec());
                }
                plot.bar_chart(chart);
                Ok(true)
            }
            GraphType::ColumnLine | GraphType::ColumnLineSymbol => {
                let y_columns = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                let first = y_columns.first().ok_or("ColumnLine requires Y columns")?;
                let second = y_columns.get(1).unwrap_or(first);
                let bars = first
                    .iter()
                    .enumerate()
                    .map(|(index, value)| Bar::new(index as f64 + 0.5, *value, 0.62));
                plot.bar_chart(BarChart::new(bars).name("columns"));
                let line = second
                    .iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64 + 0.5, *value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("line");
                if self.graph_type == GraphType::ColumnLineSymbol {
                    line = line.markers(3.0);
                }
                plot.line(line);
                Ok(true)
            }
            GraphType::ColumnScatter
            | GraphType::ColumnScatterLine
            | GraphType::ColumnScatterLineSymbol => {
                let y = self
                    .y_column(table)
                    .ok_or("ColumnScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                plot.bar_chart(BarChart::new(bars).name("columns"));
                let points = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| PlotPoint::new(x, y))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::ColumnScatterLine | GraphType::ColumnScatterLineSymbol
                ) {
                    let line = x
                        .iter()
                        .copied()
                        .zip(y.iter().copied())
                        .map(|(x, y)| PlotPoint::new(x, y))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if self.graph_type == GraphType::ColumnScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::BarScatter | GraphType::BarScatterLine | GraphType::BarScatterLineSymbol => {
                let y = self
                    .y_column(table)
                    .ok_or("BarScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                plot.bar_chart(BarChart::new(bars).horizontal(true).name("bars"));
                let points = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| PlotPoint::new(y, x))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::BarScatterLine | GraphType::BarScatterLineSymbol
                ) {
                    let line = x
                        .iter()
                        .copied()
                        .zip(y.iter().copied())
                        .map(|(x, y)| PlotPoint::new(y, x))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if self.graph_type == GraphType::BarScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::ColumnError => {
                let y = self
                    .y_column(table)
                    .ok_or("ColumnError requires a Y column")?;
                let x = self.x_column(table, y.len());
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                let error = self
                    .mapping
                    .error_y
                    .as_ref()
                    .and_then(|error| table.f64(&error.0))
                    .ok_or("ColumnError requires .error_y()")?;
                plot.bar_chart(
                    BarChart::new(bars)
                        .horizontal(false)
                        .error_y(error.to_vec())
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::BarLabel => {
                let y = self.y_column(table).ok_or("BarLabel requires a Y column")?;
                let x = self.x_column(table, y.len());
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next()
                    .map(|values| values.iter().cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                let bars = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62));
                plot.bar_chart(
                    BarChart::new(bars)
                        .horizontal(true)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::DoubleY => {
                let y_columns = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                let first = y_columns.first().ok_or("DoubleY requires Y columns")?;
                let second = y_columns.get(1).ok_or("DoubleY requires two Y columns")?;
                let count = first.len().min(second.len());
                let x = self.x_column(table, count);
                let primary = (0..count)
                    .map(|index| PlotPoint::new(x[index], first[index]))
                    .collect::<Vec<_>>();
                let secondary = (0..count)
                    .map(|index| PlotPoint::new(x[index], second[index]))
                    .collect::<Vec<_>>();
                plot.line(Line::new(primary).name("Y1"));
                let overlay = Plot::new("double-y-secondary")
                    .axes(false)
                    .background(false)
                    .build(|ui| {
                        ui.line(Line::new(secondary).name("Y2"));
                        ui.item(RightAxis::new());
                    });
                plot.overlay(overlay);
                Ok(true)
            }
            GraphType::StackedColumnLine | GraphType::StackedColumnLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedColumnLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.stacked_bar_chart(StackedBarChart::new(series).name(self.graph_type.name()));
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64, value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if self.graph_type == GraphType::StackedColumnLineSymbol {
                    line = line.markers(3.0);
                }
                plot.line(line);
                Ok(true)
            }
            GraphType::GroupedColumnLine
            | GraphType::GroupedColumnLineSymbol
            | GraphType::GroupedColumnErrorLine
            | GraphType::GroupedColumnErrorLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedColumnLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnErrorLine | GraphType::GroupedColumnErrorLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(index as f64, value))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnLineSymbol | GraphType::GroupedColumnErrorLineSymbol
                ) {
                    line = line.markers(3.0);
                }
                plot.line(line);
                Ok(true)
            }
            GraphType::GroupedBarLine
            | GraphType::GroupedBarLineSymbol
            | GraphType::GroupedBarErrorLine
            | GraphType::GroupedBarErrorLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedBarLine requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedBarErrorLine | GraphType::GroupedBarErrorLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .horizontal(true)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(value, index as f64 + 0.5))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBarLineSymbol | GraphType::GroupedBarErrorLineSymbol
                ) {
                    line = line.markers(3.0);
                }
                plot.line(line);
                Ok(true)
            }
            GraphType::GroupedLine
            | GraphType::GroupedLineSymbol
            | GraphType::GroupedHorizontalStep
            | GraphType::GroupedVerticalStep
            | GraphType::GroupedSpline
            | GraphType::GroupedHorizontalStepSymbol
            | GraphType::GroupedVerticalStepSymbol
            | GraphType::GroupedSplineSymbol
            | GraphType::GroupedLineErrorY
            | GraphType::GroupedLineErrorX
            | GraphType::GroupedLineErrorXY => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedLine requires Y columns".into());
                }
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedLineErrorY | GraphType::GroupedLineErrorXY
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let errors_x = if matches!(
                    self.graph_type,
                    GraphType::GroupedLineErrorX | GraphType::GroupedLineErrorXY
                ) {
                    self.grouped_error_x_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(points).name(format!("series {}", series_index + 1));
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedLineSymbol
                            | GraphType::GroupedHorizontalStepSymbol
                            | GraphType::GroupedVerticalStepSymbol
                            | GraphType::GroupedSplineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedHorizontalStep | GraphType::GroupedHorizontalStepSymbol
                    ) {
                        line = line.mode(LineMode::HorizontalStep);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedVerticalStep | GraphType::GroupedVerticalStepSymbol
                    ) {
                        line = line.mode(LineMode::VerticalStep);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedSpline | GraphType::GroupedSplineSymbol
                    ) {
                        line = line.mode(LineMode::Spline);
                    }
                    if let Some(error_values) = errors.get(series_index) {
                        line = line.error_y(error_values.clone());
                    }
                    if let Some(error_values) = errors_x.get(series_index) {
                        line = line.error_x(error_values.clone());
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::GroupedScatter
            | GraphType::GroupedScatterErrorY
            | GraphType::GroupedScatterErrorX
            | GraphType::GroupedScatterErrorXY
            | GraphType::GroupedScatterLine
            | GraphType::GroupedScatterErrorYLine
            | GraphType::GroupedScatterErrorXLine
            | GraphType::GroupedScatterErrorXYLine => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedScatter requires Y columns".into());
                }
                let errors_y = if matches!(
                    self.graph_type,
                    GraphType::GroupedScatterErrorY
                        | GraphType::GroupedScatterErrorXY
                        | GraphType::GroupedScatterErrorYLine
                        | GraphType::GroupedScatterErrorXYLine
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let errors_x = if matches!(
                    self.graph_type,
                    GraphType::GroupedScatterErrorX
                        | GraphType::GroupedScatterErrorXY
                        | GraphType::GroupedScatterErrorXLine
                        | GraphType::GroupedScatterErrorXYLine
                ) {
                    self.grouped_error_x_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    let line_points = points.clone();
                    let mut points =
                        Points::new(points).name(format!("series {}", series_index + 1));
                    if let Some(error_values) = errors_y.get(series_index) {
                        points = points.error_y(error_values.clone());
                    }
                    if let Some(error_values) = errors_x.get(series_index) {
                        points = points.error_x(error_values.clone());
                    }
                    plot.points(points);
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedScatterLine
                            | GraphType::GroupedScatterErrorYLine
                            | GraphType::GroupedScatterErrorXLine
                            | GraphType::GroupedScatterErrorXYLine
                    ) {
                        plot.line(
                            Line::new(line_points)
                                .name(format!("series {} line", series_index + 1)),
                        );
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
