//! 漏斗、金字塔、仪表盘等笛卡尔图构建。

use super::*;

impl DataPlot {
    /// 功能：构建cartesianmisc图元集合（`build_cartesian_misc_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_cartesian_misc_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_cartesian_misc_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_cartesian_misc_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::FunnelChart => {
                let values = self
                    .y_column(table)
                    .ok_or("FunnelChart requires a Y column")?;
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next()
                    .ok_or("FunnelChart requires a text/category column")?;
                let count = values.len().min(labels.len());
                let mut items = (0..count)
                    .filter_map(|index| {
                        let value = values[index];
                        value.is_finite().then_some((index, value))
                    })
                    .collect::<Vec<_>>();
                if items.is_empty() {
                    return Err("FunnelChart requires values".into());
                }
                items.sort_by(|left, right| {
                    right
                        .1
                        .partial_cmp(&left.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let maximum = items[0].1;
                if maximum <= 0.0 {
                    return Err("FunnelChart requires positive values".into());
                }
                for (position, (index, value)) in items.iter().enumerate() {
                    let y_center = (items.len() - position) as f64 - 0.5;
                    let width = value / maximum * 0.9;
                    let x0 = -width * 0.5;
                    let x1 = width * 0.5;
                    let y0 = y_center - 0.4;
                    let y1 = y_center + 0.4;
                    let color = PlotTheme::default().series_color(position);
                    plot.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(x0, y0),
                            PlotPoint::new(x1, y0),
                            PlotPoint::new(x1, y1),
                            PlotPoint::new(x0, y1),
                        ])
                        .fill(color)
                        .stroke(None),
                    );
                    plot.text(
                        Text::new(
                            PlotPoint::new(0.0, y_center),
                            format!("{}: {:.2}", labels[*index], value),
                        )
                        .size(10.0)
                        .align(TextAlign::Center),
                    );
                }
                plot.set_bounds(PlotBounds::new(-0.5, 0.5, 0.0, items.len() as f64));
                Ok(true)
            }
            GraphType::PyramidChart => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(2)
                    .collect::<Vec<_>>();
                if series.len() < 2 {
                    return Err("PyramidChart requires two Y columns".into());
                }
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next();
                let mut count = series[0].len().min(series[1].len());
                if let Some(labels) = labels {
                    count = count.min(labels.len());
                }
                if count == 0 {
                    return Err("PyramidChart requires values".into());
                }
                let maximum = (0..count)
                    .flat_map(|index| {
                        [
                            series[0].get(index).copied().unwrap_or(0.0),
                            series[1].get(index).copied().unwrap_or(0.0),
                        ]
                    })
                    .filter(|value| value.is_finite())
                    .fold(f64::NEG_INFINITY, f64::max);
                if maximum <= 0.0 {
                    return Err("PyramidChart requires positive values".into());
                }
                for index in 0..count {
                    let y_center = (count - index) as f64 - 0.5;
                    let y0 = y_center - 0.4;
                    let y1 = y_center + 0.4;
                    let left =
                        series[0].get(index).copied().unwrap_or(0.0).max(0.0) / maximum * 0.9;
                    let right =
                        series[1].get(index).copied().unwrap_or(0.0).max(0.0) / maximum * 0.9;
                    let left_color = PlotTheme::default().series_color(0);
                    let right_color = PlotTheme::default().series_color(1);
                    plot.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(-left, y0),
                            PlotPoint::new(0.0, y0),
                            PlotPoint::new(0.0, y1),
                            PlotPoint::new(-left, y1),
                        ])
                        .fill(left_color)
                        .stroke(None),
                    );
                    plot.polygon(
                        Polygon::new(vec![
                            PlotPoint::new(0.0, y0),
                            PlotPoint::new(right, y0),
                            PlotPoint::new(right, y1),
                            PlotPoint::new(0.0, y1),
                        ])
                        .fill(right_color)
                        .stroke(None),
                    );
                    if let Some(label) = labels.and_then(|labels| labels.get(index)) {
                        plot.text(
                            Text::new(PlotPoint::new(0.0, y_center), label.clone())
                                .size(10.0)
                                .align(TextAlign::Center),
                        );
                    }
                }
                plot.set_bounds(PlotBounds::new(-1.0, 1.0, 0.0, count as f64));
                Ok(true)
            }
            GraphType::GaugeChart => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                let Some(first) = series.first() else {
                    return Err("GaugeChart requires a Y column".into());
                };
                let value = first
                    .iter()
                    .copied()
                    .find(|value| value.is_finite())
                    .ok_or("GaugeChart requires a finite value")?;
                let maximum = series
                    .get(1)
                    .and_then(|values| values.first().copied())
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .unwrap_or(1.0);
                let ratio = (value / maximum).clamp(0.0, 1.0);
                let arc = (0..=60)
                    .map(|index| {
                        let angle = std::f64::consts::PI * (1.0 - index as f64 / 60.0);
                        PlotPoint::new(angle.cos(), angle.sin())
                    })
                    .collect::<Vec<_>>();
                let arc_color = PlotTheme::default().series_color(0);
                plot.line(Line::new(arc).width(6.0).color(arc_color).name("gauge arc"));
                let angle = std::f64::consts::PI * (1.0 - ratio);
                let needle = vec![
                    PlotPoint::new(0.0, 0.0),
                    PlotPoint::new(angle.cos(), angle.sin()),
                ];
                plot.line(
                    Line::new(needle)
                        .width(3.0)
                        .color(PlotTheme::default().series_color(2))
                        .name("gauge needle"),
                );
                plot.text(
                    Text::new(PlotPoint::new(0.0, 0.25), format!("{value:.2}"))
                        .size(16.0)
                        .align(TextAlign::Center),
                );
                plot.set_bounds(PlotBounds::new(-1.1, 1.1, -0.1, 1.15));
                Ok(true)
            }
            GraphType::Streamgraph => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("Streamgraph requires Y columns".into());
                }
                let count = series.iter().map(Vec::len).max().unwrap_or(0);
                if count == 0 {
                    return Err("Streamgraph requires values".into());
                }
                let mut lower = vec![vec![0.0_f64; count]; series.len()];
                let mut upper = vec![vec![0.0_f64; count]; series.len()];
                let mut minimum = f64::INFINITY;
                let mut maximum = f64::NEG_INFINITY;
                for category in 0..count {
                    let total = series
                        .iter()
                        .map(|values| values.get(category).copied().unwrap_or(0.0))
                        .sum::<f64>();
                    let mut baseline = -total * 0.5;
                    for (index, values) in series.iter().enumerate() {
                        let value = values.get(category).copied().unwrap_or(0.0);
                        let start = baseline;
                        baseline += value;
                        lower[index][category] = start;
                        upper[index][category] = baseline;
                        minimum = minimum.min(start).min(baseline);
                        maximum = maximum.max(start).max(baseline);
                    }
                }
                for (index, _) in series.iter().enumerate() {
                    let mut points = Vec::with_capacity(count * 2);
                    for category in 0..count {
                        points.push(PlotPoint::new(
                            category as f64 + 0.5,
                            upper[index][category],
                        ));
                    }
                    for category in (0..count).rev() {
                        points.push(PlotPoint::new(
                            category as f64 + 0.5,
                            lower[index][category],
                        ));
                    }
                    let color = PlotTheme::default().series_color(index);
                    plot.polygon(
                        Polygon::new(points)
                            .fill(color)
                            .stroke(None)
                            .name(format!("series {}", index + 1)),
                    );
                }
                plot.set_bounds(PlotBounds::new(0.0, count as f64, minimum, maximum));
                Ok(true)
            }
            GraphType::MosaicPlot => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_strings().map(|values| values.to_vec()))
                    .take(2)
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("MosaicPlot requires two text/category columns".into());
                }
                let count = columns[0].len().min(columns[1].len());
                let mut first_labels = Vec::new();
                let mut second_labels = Vec::new();
                for index in 0..count {
                    if columns[0][index].is_empty() || columns[1][index].is_empty() {
                        continue;
                    }
                    if !first_labels.contains(&columns[0][index]) {
                        first_labels.push(columns[0][index].clone());
                    }
                    if !second_labels.contains(&columns[1][index]) {
                        second_labels.push(columns[1][index].clone());
                    }
                }
                if first_labels.is_empty() || second_labels.is_empty() {
                    return Err("MosaicPlot requires non-empty categories".into());
                }
                let mut counts = vec![vec![0usize; second_labels.len()]; first_labels.len()];
                for index in 0..count {
                    let Some(row) = first_labels
                        .iter()
                        .position(|label| *label == columns[0][index])
                    else {
                        continue;
                    };
                    let Some(column) = second_labels
                        .iter()
                        .position(|label| *label == columns[1][index])
                    else {
                        continue;
                    };
                    counts[row][column] += 1;
                }
                let total = counts.iter().flat_map(|row| row.iter()).sum::<usize>();
                if total == 0 {
                    return Err("MosaicPlot requires observations".into());
                }
                let mut y = 1.0_f64;
                for (row_index, row) in counts.iter().enumerate() {
                    let row_total = row.iter().sum::<usize>();
                    if row_total == 0 {
                        continue;
                    }
                    let height = row_total as f64 / total as f64;
                    let mut x = 0.0_f64;
                    for (column, value) in row.iter().enumerate() {
                        if *value == 0 {
                            continue;
                        }
                        let width = *value as f64 / row_total as f64;
                        let x_end = x + width;
                        let y_end = y - height;
                        let color = PlotTheme::default().series_color(column);
                        plot.polygon(
                            Polygon::new(vec![
                                PlotPoint::new(x, y),
                                PlotPoint::new(x_end, y),
                                PlotPoint::new(x_end, y_end),
                                PlotPoint::new(x, y_end),
                            ])
                            .fill(color)
                            .stroke(None)
                            .name(format!(
                                "{} / {}",
                                second_labels[column], first_labels[row_index]
                            )),
                        );
                        x = x_end;
                    }
                    y -= height;
                }
                plot.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                Ok(true)
            }
            GraphType::GroupedRug => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedRug requires Y columns".into());
                }
                let mut minimum = f64::INFINITY;
                let mut maximum = f64::NEG_INFINITY;
                for values in &series {
                    for value in values.iter().copied().filter(|value| value.is_finite()) {
                        minimum = minimum.min(value);
                        maximum = maximum.max(value);
                    }
                }
                if !minimum.is_finite() || !maximum.is_finite() {
                    return Err("GroupedRug requires finite values".into());
                }
                for (index, values) in series.iter().enumerate() {
                    let color = PlotTheme::default().series_color(index);
                    plot.rug(
                        Rug::new(values.iter().copied())
                            .axis(RugAxis::Bottom)
                            .offset(index as f32 * 8.0)
                            .color(color)
                            .name(format!("series {}", index + 1)),
                    );
                }
                plot.set_bounds(PlotBounds::new(minimum, maximum, 0.0, 1.0));
                Ok(true)
            }
            GraphType::BumpChart => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.len() < 2 {
                    return Err("BumpChart requires at least two Y columns".into());
                }
                let count = series.iter().map(Vec::len).max().unwrap_or(0);
                if count == 0 {
                    return Err("BumpChart requires values".into());
                }
                let mut ranks = vec![vec![0.0_f64; count]; series.len()];
                for category in 0..count {
                    let mut order = series
                        .iter()
                        .enumerate()
                        .map(|(index, values)| {
                            (
                                index,
                                values.get(category).copied().unwrap_or(f64::NEG_INFINITY),
                            )
                        })
                        .collect::<Vec<_>>();
                    order.sort_by(|left, right| {
                        right
                            .1
                            .partial_cmp(&left.1)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    for (rank, (index, _)) in order.iter().enumerate() {
                        ranks[*index][category] = (rank + 1) as f64;
                    }
                }
                for (index, values) in ranks.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, rank)| PlotPoint::new(category as f64 + 0.5, *rank))
                        .collect::<Vec<_>>();
                    plot.line(
                        Line::new(points)
                            .markers(3.0)
                            .name(format!("series {}", index + 1)),
                    );
                }
                plot.set_bounds(PlotBounds::new(
                    0.0,
                    count as f64,
                    0.0,
                    series.len() as f64 + 1.0,
                ));
                Ok(true)
            }
            GraphType::GroupedArea
            | GraphType::GroupedAreaLine
            | GraphType::GroupedAreaLineSymbol
            | GraphType::GroupedAreaScatter
            | GraphType::GroupedAreaScatterLine => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedArea requires Y columns".into());
                }
                for (series_index, values) in series.iter().enumerate() {
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(category, value)| PlotPoint::new(category as f64 + 0.5, *value))
                        .collect::<Vec<_>>();
                    plot.area(
                        Area::new(points.clone()).name(format!("series {}", series_index + 1)),
                    );
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedAreaScatter | GraphType::GroupedAreaScatterLine
                    ) {
                        plot.points(
                            Points::new(points.clone())
                                .name(format!("series {} points", series_index + 1)),
                        );
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedAreaLine
                            | GraphType::GroupedAreaLineSymbol
                            | GraphType::GroupedAreaScatterLine
                    ) {
                        let mut line =
                            Line::new(points).name(format!("series {} line", series_index + 1));
                        if self.graph_type == GraphType::GroupedAreaLineSymbol {
                            line = line.markers(3.0);
                        }
                        plot.line(line);
                    }
                }
                Ok(true)
            }
            GraphType::StackedBarLine | GraphType::StackedBarLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedBarLine requires Y columns".into());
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
                plot.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .name(self.graph_type.name()),
                );
                let line = totals
                    .into_iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(value, index as f64))
                    .collect::<Vec<_>>();
                let mut line = Line::new(line).name("total");
                if self.graph_type == GraphType::StackedBarLineSymbol {
                    line = line.markers(3.0);
                }
                plot.line(line);
                Ok(true)
            }
            GraphType::GroupedBarScatter
            | GraphType::GroupedBarScatterLine
            | GraphType::GroupedBarScatterLineSymbol
            | GraphType::GroupedBarErrorScatter
            | GraphType::GroupedBarErrorScatterLine
            | GraphType::GroupedBarErrorScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedBarScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let width = 0.72;
                let bar_width = width / series.len() as f64;
                let mut points = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let offset = -width * 0.5 + bar_width * (series_index as f64 + 0.5);
                    for (category, value) in values.iter().copied().take(categories).enumerate() {
                        points.push(PlotPoint::new(value, category as f64 + 0.5 + offset));
                    }
                }
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedBarErrorScatter
                        | GraphType::GroupedBarErrorScatterLine
                        | GraphType::GroupedBarErrorScatterLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .horizontal(true)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBarScatterLine
                        | GraphType::GroupedBarScatterLineSymbol
                        | GraphType::GroupedBarErrorScatterLine
                        | GraphType::GroupedBarErrorScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(value, index as f64 + 0.5))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedBarScatterLineSymbol
                            | GraphType::GroupedBarErrorScatterLineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::StackedBarScatter
            | GraphType::StackedBarScatterLine
            | GraphType::StackedBarScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedBarScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let mut points = Vec::new();
                let mut totals = vec![0.0_f64; categories];
                for category in 0..categories {
                    let mut total = 0.0;
                    for values in &series {
                        total += values.get(category).copied().unwrap_or(0.0);
                        points.push(PlotPoint::new(total, category as f64));
                    }
                    totals[category] = total;
                }
                plot.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(true)
                        .name(self.graph_type.name()),
                );
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::StackedBarScatterLine | GraphType::StackedBarScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(category, total)| PlotPoint::new(total, category as f64 + 0.5))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if self.graph_type == GraphType::StackedBarScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::GroupedColumnScatter
            | GraphType::GroupedColumnScatterLine
            | GraphType::GroupedColumnScatterLineSymbol
            | GraphType::GroupedColumnErrorScatter
            | GraphType::GroupedColumnErrorScatterLine
            | GraphType::GroupedColumnErrorScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedColumnScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let width = 0.72;
                let bar_width = width / series.len() as f64;
                let mut points = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let offset = -width * 0.5 + bar_width * (series_index as f64 + 0.5);
                    for (category, value) in values.iter().copied().take(categories).enumerate() {
                        points.push(PlotPoint::new(category as f64 + 0.5 + offset, value));
                    }
                }
                let errors = if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnErrorScatter
                        | GraphType::GroupedColumnErrorScatterLine
                        | GraphType::GroupedColumnErrorScatterLineSymbol
                ) {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let totals = (0..categories)
                    .map(|index| {
                        series
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(0.0))
                            .sum::<f64>()
                    })
                    .collect::<Vec<_>>();
                plot.grouped_bar_chart(
                    GroupedBarChart::new(series)
                        .errors(errors)
                        .name(self.graph_type.name()),
                );
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::GroupedColumnScatterLine
                        | GraphType::GroupedColumnScatterLineSymbol
                        | GraphType::GroupedColumnErrorScatterLine
                        | GraphType::GroupedColumnErrorScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(index as f64, value))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedColumnScatterLineSymbol
                            | GraphType::GroupedColumnErrorScatterLineSymbol
                    ) {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::StackedColumnScatter
            | GraphType::StackedColumnScatterLine
            | GraphType::StackedColumnScatterLineSymbol => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedColumnScatter requires Y columns".into());
                }
                let categories = series.iter().map(Vec::len).max().unwrap_or(0);
                let mut points = Vec::new();
                let mut totals = vec![0.0_f64; categories];
                for category in 0..categories {
                    let mut top = 0.0;
                    for values in &series {
                        let value = values.get(category).copied().unwrap_or(0.0);
                        if !value.is_finite() {
                            continue;
                        }
                        if value >= 0.0 {
                            top += value;
                        }
                        points.push(PlotPoint::new(category as f64, top));
                    }
                    totals[category] = top;
                }
                plot.stacked_bar_chart(StackedBarChart::new(series).name(self.graph_type.name()));
                plot.points(Points::new(points).name("points"));
                if matches!(
                    self.graph_type,
                    GraphType::StackedColumnScatterLine | GraphType::StackedColumnScatterLineSymbol
                ) {
                    let line = totals
                        .into_iter()
                        .enumerate()
                        .map(|(category, total)| PlotPoint::new(category as f64, total))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("total");
                    if self.graph_type == GraphType::StackedColumnScatterLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
