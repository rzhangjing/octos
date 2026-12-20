//! 极坐标、雷达、生存曲线等图构建。

use super::*;

impl DataPlot {
    /// 功能：构建极坐标并且survival图元集合（`build_polar_and_survival_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_polar_and_survival_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_polar_and_survival_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_polar_and_survival_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::Polar
            | GraphType::PolarScatter
            | GraphType::PolarSymbol
            | GraphType::PolarArea
            | GraphType::PolarAreaSymbol
            | GraphType::PolarAreaLine
            | GraphType::PolarAreaLineSymbol => {
                let points = self.points(table).ok_or("Polar requires an X/Y column")?;
                let mut line = PolarLine::new(points).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::PolarScatter
                        | GraphType::PolarSymbol
                        | GraphType::PolarAreaSymbol
                        | GraphType::PolarAreaLineSymbol
                ) {
                    line = line.line(false).markers(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::PolarArea
                        | GraphType::PolarAreaSymbol
                        | GraphType::PolarAreaLine
                        | GraphType::PolarAreaLineSymbol
                ) {
                    line = line.filled(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::PolarSymbol
                        | GraphType::PolarAreaLine
                        | GraphType::PolarAreaLineSymbol
                ) {
                    line = line.line(true);
                }
                plot.polar_line(line);
                Ok(true)
            }
            GraphType::PolarBubble => {
                let points = self
                    .points(table)
                    .ok_or("PolarBubble requires X/Y columns")?;
                let size = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y)
                    .nth(1)
                    .and_then(|column| column.values.as_f64())
                    .ok_or("PolarBubble requires a size column")?;
                plot.item(
                    PolarBubble::new(points)
                        .sizes(size.iter().copied())
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::PolarBar
            | GraphType::PolarBarLine
            | GraphType::PolarBarScatter
            | GraphType::PolarBarArea
            | GraphType::PolarBarLineScatter
            | GraphType::PolarBarAreaLine
            | GraphType::PolarBarAreaScatter
            | GraphType::PolarBarAreaLineScatter => {
                let y = self.y_column(table).ok_or("PolarBar requires a Y column")?;
                plot.polar_bar(PolarBar::new(y.to_vec()).name(self.graph_type.name()));
                if self.graph_type != GraphType::PolarBar {
                    let count = y.len().max(1) as f64;
                    let points = y
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            PlotPoint::new(index as f64 / count * std::f64::consts::TAU, *value)
                        })
                        .collect::<Vec<_>>();
                    let mut line = PolarLine::new(points).name("polar overlay");
                    if matches!(
                        self.graph_type,
                        GraphType::PolarBarScatter | GraphType::PolarBarAreaScatter
                    ) {
                        line = line.line(false).markers(true);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::PolarBarArea
                            | GraphType::PolarBarAreaLine
                            | GraphType::PolarBarAreaScatter
                            | GraphType::PolarBarAreaLineScatter
                    ) {
                        line = line.filled(true).markers(true);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::PolarBarLineScatter | GraphType::PolarBarAreaLineScatter
                    ) {
                        line = line.markers(true);
                    }
                    if matches!(self.graph_type, GraphType::PolarBarAreaLine) {
                        line = line.markers(false);
                    }
                    plot.polar_line(line);
                }
                Ok(true)
            }
            GraphType::Radar
            | GraphType::RadarFilled
            | GraphType::RadarScatter
            | GraphType::RadarLine
            | GraphType::RadarFilledScatter
            | GraphType::RadarFilledLine => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("Radar requires Y columns".into());
                }
                let labels = self
                    .mapping
                    .label
                    .as_ref()
                    .and_then(|label| table.column(&label.0))
                    .and_then(|column| column.values.as_strings())
                    .map(|values| values.to_vec())
                    .unwrap_or_default();
                let mut radar = Radar::new(series)
                    .labels(labels)
                    .name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::RadarFilled
                        | GraphType::RadarFilledScatter
                        | GraphType::RadarFilledLine
                ) {
                    radar = radar.filled(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::RadarScatter | GraphType::RadarFilledScatter
                ) {
                    radar = radar.line(false);
                }
                if self.graph_type == GraphType::RadarLine {
                    radar = radar.markers(false);
                }
                if self.graph_type == GraphType::RadarFilledLine {
                    radar = radar.markers(false);
                }
                plot.radar(radar);
                Ok(true)
            }
            GraphType::QQPlot => {
                let y = self.y_column(table).ok_or("Q-Q Plot requires a Y column")?;
                plot.qq_plot(QQPlot::new(y.to_vec()).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::KaplanMeier
            | GraphType::KaplanMeierCensored
            | GraphType::KaplanMeierConfidence
            | GraphType::KaplanMeierConfidenceCensored => {
                let events = self
                    .y_column(table)
                    .ok_or("KaplanMeier requires a Y column")?;
                let times = self.x_column(table, events.len());
                let mut observations = times
                    .iter()
                    .zip(events.iter())
                    .filter(|(time, event)| time.is_finite() && event.is_finite())
                    .map(|(time, event)| (*time, *event > 0.5))
                    .collect::<Vec<_>>();
                if observations.is_empty() {
                    return Err("KaplanMeier requires observations".into());
                }
                observations.sort_by(|left, right| {
                    left.0
                        .partial_cmp(&right.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let mut at_risk = observations.len();
                let mut survival = 1.0_f64;
                let mut points = vec![PlotPoint::new(0.0, 1.0)];
                let mut censored_points = Vec::new();
                let mut cumulative_variance = 0.0_f64;
                let mut lower_points = vec![PlotPoint::new(0.0, 1.0)];
                let mut upper_points = vec![PlotPoint::new(0.0, 1.0)];
                let mut index = 0;
                while index < observations.len() {
                    let time = observations[index].0;
                    let mut events_here = 0;
                    let mut censored_here = 0;
                    while index < observations.len() && (observations[index].0 - time).abs() < 1e-12
                    {
                        if observations[index].1 {
                            events_here += 1;
                        } else {
                            censored_here += 1;
                        }
                        index += 1;
                    }
                    if events_here > 0 {
                        let n_before = at_risk as f64;
                        let events_f = events_here as f64;
                        survival *= 1.0 - events_here as f64 / at_risk as f64;
                        points.push(PlotPoint::new(time, survival));
                        if n_before > events_f {
                            cumulative_variance += events_f / (n_before * (n_before - events_f));
                        } else {
                            cumulative_variance = f64::INFINITY;
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::KaplanMeierConfidence
                                | GraphType::KaplanMeierConfidenceCensored
                        ) {
                            let (lower, upper) = if cumulative_variance.is_finite() {
                                let margin = 1.96 * survival * cumulative_variance.sqrt();
                                (
                                    (survival - margin).clamp(0.0, 1.0),
                                    (survival + margin).clamp(0.0, 1.0),
                                )
                            } else {
                                (0.0, 0.0)
                            };
                            lower_points.push(PlotPoint::new(time, lower));
                            upper_points.push(PlotPoint::new(time, upper));
                        }
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::KaplanMeierCensored | GraphType::KaplanMeierConfidenceCensored
                    ) && censored_here > 0
                    {
                        censored_points.push(PlotPoint::new(time, survival));
                    }
                    at_risk -= events_here + censored_here;
                }
                plot.line(
                    Line::new(points)
                        .mode(LineMode::HorizontalStep)
                        .name("survival"),
                );
                if !censored_points.is_empty() {
                    plot.points(Points::new(censored_points).name("censored"));
                }
                if matches!(
                    self.graph_type,
                    GraphType::KaplanMeierConfidence | GraphType::KaplanMeierConfidenceCensored
                ) {
                    plot.line(
                        Line::new(lower_points)
                            .mode(LineMode::HorizontalStep)
                            .name("lower"),
                    );
                    plot.line(
                        Line::new(upper_points)
                            .mode(LineMode::HorizontalStep)
                            .name("upper"),
                    );
                }
                Ok(true)
            }
            GraphType::KaplanMeierGrouped
            | GraphType::KaplanMeierGroupedCensored
            | GraphType::KaplanMeierGroupedConfidence
            | GraphType::KaplanMeierGroupedConfidenceCensored => {
                let events = self
                    .y_column(table)
                    .ok_or("KaplanMeierGrouped requires a Y column")?;
                let times = self.x_column(table, events.len());
                let group_name = self
                    .mapping
                    .group
                    .as_ref()
                    .map(|column| column.0.as_str())
                    .or_else(|| {
                        table
                            .columns
                            .iter()
                            .find(|column| column.role == ColumnRole::Group)
                            .map(|column| column.name.as_str())
                    })
                    .ok_or("KaplanMeierGrouped requires a group column")?;
                let group_values = table
                    .column(group_name)
                    .and_then(|column| column.values.as_strings())
                    .ok_or("KaplanMeierGrouped group column must be text")?;
                let length = times.len().min(events.len()).min(group_values.len());
                let mut labels = Vec::new();
                for label in group_values.iter().take(length) {
                    if !label.is_empty() && !labels.contains(label) {
                        labels.push(label.clone());
                    }
                }
                labels.sort();
                for label in labels {
                    let mut observations = Vec::new();
                    for index in 0..length {
                        if &group_values[index] != &label {
                            continue;
                        }
                        let time = times[index];
                        let event = events[index];
                        if time.is_finite() && event.is_finite() {
                            observations.push((time, event > 0.5));
                        }
                    }
                    if observations.is_empty() {
                        continue;
                    }
                    observations.sort_by(|left, right| {
                        left.0
                            .partial_cmp(&right.0)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let mut at_risk = observations.len();
                    let mut survival = 1.0_f64;
                    let mut points = vec![PlotPoint::new(0.0, 1.0)];
                    let mut censored_points = Vec::new();
                    let mut cumulative_variance = 0.0_f64;
                    let mut lower_points = vec![PlotPoint::new(0.0, 1.0)];
                    let mut upper_points = vec![PlotPoint::new(0.0, 1.0)];
                    let mut index = 0;
                    while index < observations.len() {
                        let time = observations[index].0;
                        let mut events_here = 0;
                        let mut censored_here = 0;
                        while index < observations.len()
                            && (observations[index].0 - time).abs() < 1e-12
                        {
                            if observations[index].1 {
                                events_here += 1;
                            } else {
                                censored_here += 1;
                            }
                            index += 1;
                        }
                        if events_here > 0 {
                            let n_before = at_risk as f64;
                            let events_f = events_here as f64;
                            survival *= 1.0 - events_here as f64 / at_risk as f64;
                            points.push(PlotPoint::new(time, survival));
                            if n_before > events_f {
                                cumulative_variance +=
                                    events_f / (n_before * (n_before - events_f));
                            } else {
                                cumulative_variance = f64::INFINITY;
                            }
                            if self.graph_type == GraphType::KaplanMeierGroupedConfidence {
                                let (lower, upper) = if cumulative_variance.is_finite() {
                                    let margin = 1.96 * survival * cumulative_variance.sqrt();
                                    (
                                        (survival - margin).clamp(0.0, 1.0),
                                        (survival + margin).clamp(0.0, 1.0),
                                    )
                                } else {
                                    (0.0, 0.0)
                                };
                                lower_points.push(PlotPoint::new(time, lower));
                                upper_points.push(PlotPoint::new(time, upper));
                            }
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::KaplanMeierGroupedCensored
                                | GraphType::KaplanMeierGroupedConfidenceCensored
                        ) && censored_here > 0
                        {
                            censored_points.push(PlotPoint::new(time, survival));
                        }
                        at_risk -= events_here + censored_here;
                    }
                    plot.line(
                        Line::new(points)
                            .mode(LineMode::HorizontalStep)
                            .name(label.clone()),
                    );
                    if !censored_points.is_empty() {
                        plot.points(Points::new(censored_points).name(format!("censored {label}")));
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::KaplanMeierGroupedConfidence
                            | GraphType::KaplanMeierGroupedConfidenceCensored
                    ) {
                        plot.line(
                            Line::new(lower_points)
                                .mode(LineMode::HorizontalStep)
                                .name(format!("lower {label}")),
                        );
                        plot.line(
                            Line::new(upper_points)
                                .mode(LineMode::HorizontalStep)
                                .name(format!("upper {label}")),
                        );
                    }
                }
                Ok(true)
            }
            GraphType::GroupedQQPlot => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedQQPlot requires Y columns".into());
                }
                for (series_index, values) in series.into_iter().enumerate() {
                    plot.qq_plot(QQPlot::new(values).name(format!("qq {series_index}")));
                }
                Ok(true)
            }
            GraphType::Ridgeline => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("Ridgeline requires Y columns".into());
                }
                plot.ridgeline(Ridgeline::new(series).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Parallel => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| {
                        column
                            .values
                            .as_f64()
                            .map(|values| (column.name.clone(), values.to_vec()))
                    })
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("Parallel requires at least two numeric columns".into());
                }
                let labels = columns
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect::<Vec<_>>();
                let series = (0..columns[0].1.len())
                    .map(|index| {
                        columns
                            .iter()
                            .map(|(_, values)| values.get(index).copied().unwrap_or(f64::NAN))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.parallel(
                    Parallel::new(series)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::RowLine => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("RowLine requires at least two numeric columns".into());
                }
                let rows = (0..columns[0].len())
                    .map(|index| {
                        columns
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(f64::NAN))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.row_line(RowLine::new(rows).name(self.graph_type.name()));
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
