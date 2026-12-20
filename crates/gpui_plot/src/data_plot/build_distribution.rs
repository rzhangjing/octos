//! 直方图、箱线图、小提琴图和雨云图构建。

use super::*;

impl DataPlot {
    /// 功能：构建distribution图元集合（`build_distribution_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_distribution_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_distribution_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_distribution_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::StackedColumn
            | GraphType::StackedColumn100
            | GraphType::StackedBar
            | GraphType::StackedBar100 => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedColumn requires Y columns".into());
                }
                let series = if matches!(
                    self.graph_type,
                    GraphType::StackedColumn100 | GraphType::StackedBar100
                ) {
                    normalize_series(series)
                } else {
                    series
                };
                plot.stacked_bar_chart(
                    StackedBarChart::new(series)
                        .horizontal(matches!(
                            self.graph_type,
                            GraphType::StackedBar | GraphType::StackedBar100
                        ))
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::GroupedColumn
            | GraphType::GroupedBar
            | GraphType::GroupedColumnError
            | GraphType::GroupedBarError => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedColumn requires Y columns".into());
                }
                let is_error = matches!(
                    self.graph_type,
                    GraphType::GroupedColumnError | GraphType::GroupedBarError
                );
                let errors = if is_error {
                    self.grouped_error_columns(table, series.len())?
                } else {
                    Vec::new()
                };
                let chart = GroupedBarChart::new(series)
                    .horizontal(matches!(
                        self.graph_type,
                        GraphType::GroupedBar | GraphType::GroupedBarError
                    ))
                    .errors(errors)
                    .name(self.graph_type.name());
                plot.grouped_bar_chart(chart);
                Ok(true)
            }
            GraphType::StackedArea | GraphType::StackedArea100 => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedArea requires Y columns".into());
                }
                plot.stacked_area(
                    StackedArea::new(series)
                        .normalized(self.graph_type == GraphType::StackedArea100)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Area => {
                let points = self.points(table).ok_or("Area requires an X/Y column")?;
                plot.area(Area::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::FilledArea | GraphType::ErrorBand => {
                let upper = self
                    .points(table)
                    .ok_or("FilledArea requires an X/Y column")?;
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .map(|values| {
                        let y = self.y_column(table).unwrap_or_default();
                        let x = self.x_column(table, y.len());
                        x.into_iter()
                            .zip(values.iter().copied())
                            .map(|(x, y)| PlotPoint::new(x, y))
                            .collect::<Vec<_>>()
                    })
                    .ok_or_else(|| "FilledArea/ErrorBand requires lower column".to_string())?;
                plot.filled_area(FilledArea::new(upper, PlotPoints::from(lower)));
                Ok(true)
            }
            GraphType::Histogram
            | GraphType::HistogramBox
            | GraphType::HistogramBoxMean
            | GraphType::HistogramBoxOutliers
            | GraphType::HistogramBoxMeanOutliers
            | GraphType::HistogramBoxViolin
            | GraphType::HistogramBoxMeanViolin
            | GraphType::HistogramBoxViolinOutliers
            | GraphType::HistogramBoxMeanViolinOutliers
            | GraphType::HistogramBoxScatter
            | GraphType::HistogramBoxMeanScatter
            | GraphType::HistogramBoxScatterOutliers
            | GraphType::HistogramBoxMeanScatterOutliers
            | GraphType::HistogramBoxViolinScatter
            | GraphType::HistogramBoxMeanViolinScatter
            | GraphType::HistogramBoxViolinScatterOutliers
            | GraphType::HistogramBoxMeanViolinScatterOutliers => {
                let y = self
                    .y_column(table)
                    .ok_or("Histogram requires a Y column")?;
                plot.histogram(
                    Histogram::new(y.to_vec())
                        .bins(20)
                        .name(self.graph_type.name()),
                );
                if matches!(
                    self.graph_type,
                    GraphType::HistogramBox
                        | GraphType::HistogramBoxMean
                        | GraphType::HistogramBoxOutliers
                        | GraphType::HistogramBoxMeanOutliers
                        | GraphType::HistogramBoxViolin
                        | GraphType::HistogramBoxMeanViolin
                        | GraphType::HistogramBoxViolinOutliers
                        | GraphType::HistogramBoxMeanViolinOutliers
                        | GraphType::HistogramBoxScatter
                        | GraphType::HistogramBoxMeanScatter
                        | GraphType::HistogramBoxScatterOutliers
                        | GraphType::HistogramBoxMeanScatterOutliers
                        | GraphType::HistogramBoxViolinScatter
                        | GraphType::HistogramBoxMeanViolinScatter
                        | GraphType::HistogramBoxViolinScatterOutliers
                        | GraphType::HistogramBoxMeanViolinScatterOutliers
                ) {
                    let mut sorted = y.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if !sorted.is_empty() {
                        let len = sorted.len();
                        let mut box_plot = BoxPlot::new([BoxElem::new(
                            0.0,
                            sorted[0],
                            quantile(&sorted, 0.25),
                            quantile(&sorted, 0.5),
                            quantile(&sorted, 0.75),
                            sorted[len - 1],
                            0.6,
                        )])
                        .name("box");
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxMean
                                | GraphType::HistogramBoxMeanOutliers
                                | GraphType::HistogramBoxMeanViolin
                                | GraphType::HistogramBoxMeanViolinOutliers
                                | GraphType::HistogramBoxMeanScatter
                                | GraphType::HistogramBoxMeanScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatter
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            let mean = y.iter().copied().sum::<f64>() / len as f64;
                            box_plot = box_plot.means([mean]);
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxOutliers
                                | GraphType::HistogramBoxMeanOutliers
                                | GraphType::HistogramBoxViolinOutliers
                                | GraphType::HistogramBoxMeanViolinOutliers
                                | GraphType::HistogramBoxScatterOutliers
                                | GraphType::HistogramBoxMeanScatterOutliers
                                | GraphType::HistogramBoxViolinScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            let q1 = quantile(&sorted, 0.25);
                            let q3 = quantile(&sorted, 0.75);
                            let iqr = q3 - q1;
                            let outliers = y
                                .iter()
                                .copied()
                                .filter(|value| {
                                    value.is_finite()
                                        && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                                })
                                .collect::<Vec<_>>();
                            box_plot = box_plot.outliers([outliers]);
                        }
                        plot.item_on_right(box_plot);
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxViolin
                                | GraphType::HistogramBoxMeanViolin
                                | GraphType::HistogramBoxViolinOutliers
                                | GraphType::HistogramBoxMeanViolinOutliers
                                | GraphType::HistogramBoxViolinScatter
                                | GraphType::HistogramBoxMeanViolinScatter
                                | GraphType::HistogramBoxViolinScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            plot.item_on_right(
                                Violin::new(y.to_vec()).at(0.0).width(0.5).name("violin"),
                            );
                        }
                        if matches!(
                            self.graph_type,
                            GraphType::HistogramBoxScatter
                                | GraphType::HistogramBoxMeanScatter
                                | GraphType::HistogramBoxScatterOutliers
                                | GraphType::HistogramBoxMeanScatterOutliers
                                | GraphType::HistogramBoxViolinScatter
                                | GraphType::HistogramBoxMeanViolinScatter
                                | GraphType::HistogramBoxViolinScatterOutliers
                                | GraphType::HistogramBoxMeanViolinScatterOutliers
                        ) {
                            plot.item_on_right(
                                Points::new(
                                    y.iter()
                                        .map(|value| PlotPoint::new(0.0, *value))
                                        .collect::<Vec<_>>(),
                                )
                                .name("scatter"),
                            );
                        }
                    }
                }
                Ok(true)
            }
            GraphType::GroupedHistogram => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedHistogram requires Y columns".into());
                }
                let min = series
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|value| value.is_finite())
                    .fold(f64::INFINITY, f64::min);
                let max = series
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|value| value.is_finite())
                    .fold(f64::NEG_INFINITY, f64::max);
                if !min.is_finite() || !max.is_finite() {
                    return Err("GroupedHistogram requires finite data".into());
                }
                let bins = 20;
                let range = (max - min).max(1e-12);
                let bin_width = range / bins as f64;
                let bar_width = 0.8 / series.len() as f64;
                let mut bars = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let mut counts = vec![0_usize; bins];
                    for value in values.iter().copied().filter(|value| value.is_finite()) {
                        let index = (((value - min) / bin_width).floor() as isize)
                            .clamp(0, bins as isize - 1)
                            as usize;
                        counts[index] += 1;
                    }
                    let offset =
                        (series_index as f64 - (series.len() as f64 - 1.0) / 2.0) * bar_width;
                    for (bin, count) in counts.into_iter().enumerate() {
                        if count > 0 {
                            bars.push(Bar::new(bin as f64 + 0.5 + offset, count as f64, bar_width));
                        }
                    }
                }
                plot.bar_chart(BarChart::new(bars).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::HistogramDistribution => {
                let y = self
                    .y_column(table)
                    .ok_or("HistogramDistribution requires a Y column")?;
                plot.histogram_distribution(
                    HistogramDistribution::new(y.to_vec()).name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::StackedHistogram | GraphType::StackedHistogram100 => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedHistogram requires Y columns".into());
                }
                let mut histogram = StackedHistogram::new(series).name(self.graph_type.name());
                if self.graph_type == GraphType::StackedHistogram100 {
                    histogram = histogram.mode(StackedHistogramMode::Percent);
                }
                plot.stacked_histogram(histogram);
                Ok(true)
            }
            GraphType::StackedHeatmap3D | GraphType::StackedSurface3D => {
                let numeric = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("StackedHeatmap3D requires X, Y and at least one Z column".into());
                }
                let x = &numeric[0];
                let y = &numeric[1];
                let count = x.len().min(y.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("StackedHeatmap3D requires finite data".into());
                }
                let bins = 16usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut layers = Vec::new();
                for z_column in numeric.iter().skip(2) {
                    let mut sum = vec![vec![0.0_f64; bins]; bins];
                    let mut counts = vec![vec![0.0_f64; bins]; bins];
                    for index in 0..count {
                        let Some(value) = z_column.get(index).copied() else {
                            continue;
                        };
                        if !(x[index].is_finite() && y[index].is_finite() && value.is_finite()) {
                            continue;
                        }
                        let col = ((x[index] - min_x) / span_x * bins as f64)
                            .floor()
                            .clamp(0.0, (bins - 1) as f64)
                            as usize;
                        let row = ((y[index] - min_y) / span_y * bins as f64)
                            .floor()
                            .clamp(0.0, (bins - 1) as f64)
                            as usize;
                        sum[row][col] += value;
                        counts[row][col] += 1.0;
                    }
                    layers.push(Matrix::with_xy(
                        (0..bins)
                            .map(|row| {
                                (0..bins)
                                    .map(|col| {
                                        if counts[row][col] > 0.0 {
                                            sum[row][col] / counts[row][col]
                                        } else {
                                            f64::NAN
                                        }
                                    })
                                    .collect()
                            })
                            .collect(),
                        (0..bins)
                            .map(|col| min_x + span_x * (col as f64 + 0.5) / bins as f64)
                            .collect(),
                        (0..bins)
                            .map(|row| min_y + span_y * (row as f64 + 0.5) / bins as f64)
                            .collect(),
                    ));
                }
                let mut heatmap = StackedHeatmap3D::new(layers).name(self.graph_type.name());
                if self.graph_type == GraphType::StackedSurface3D {
                    heatmap = heatmap.surface(true);
                }
                plot.stacked_heatmap3d(heatmap);
                Ok(true)
            }
            GraphType::Histogram3D => {
                let y = self
                    .y_column(table)
                    .ok_or("Histogram3D requires a Y column")?;
                let x = self.x_column(table, y.len());
                let count = x.len().min(y.len());
                if count == 0 {
                    return Err("Histogram3D requires data".into());
                }
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("Histogram3D requires finite data".into());
                }
                let bins = 10usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut z = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    let px = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let py = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    z[py][px] += 1.0;
                }
                let matrix = Matrix::with_xy(
                    z,
                    (0..bins).map(|index| index as f64).collect(),
                    (0..bins).map(|index| index as f64).collect(),
                );
                plot.bars3d(Bars3D::new(matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Violin => {
                let y = self.y_column(table).ok_or("Violin requires a Y column")?;
                plot.violin(Violin::new(y.to_vec()).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GroupedViolin | GraphType::GroupedViolinScatter => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedViolin requires Y columns".into());
                }
                let mut points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    plot.violin(
                        Violin::new(values.clone())
                            .at(x)
                            .name(format!("violin {group_index}")),
                    );
                    if self.graph_type == GraphType::GroupedViolinScatter {
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                            points.push(PlotPoint::new(x + jitter, value));
                        }
                    }
                }
                if self.graph_type == GraphType::GroupedViolinScatter {
                    plot.points(Points::new(points).name("points"));
                }
                Ok(true)
            }
            GraphType::BoxChart => {
                let y = self.y_column(table).ok_or("BoxChart requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxChart requires data".into());
                }
                let len = sorted.len();
                let box_elem = BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.6,
                );
                plot.box_plot(BoxPlot::new([box_elem]).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::BoxScatter
            | GraphType::BoxOutliersScatter
            | GraphType::BoxMeanOutliersScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("BoxScatter requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxScatter requires data".into());
                }
                let len = sorted.len();
                let box_elem = BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.6,
                );
                let mut box_plot = BoxPlot::new([box_elem]).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::BoxOutliersScatter | GraphType::BoxMeanOutliersScatter
                ) {
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    let outliers = y
                        .iter()
                        .copied()
                        .filter(|value| {
                            value.is_finite()
                                && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        })
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                if self.graph_type == GraphType::BoxMeanOutliersScatter {
                    box_plot =
                        box_plot.means([y.iter().copied().sum::<f64>() / y.len().max(1) as f64]);
                }
                plot.box_plot(box_plot);
                let points = y
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, value)| {
                        let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.32;
                        PlotPoint::new(jitter, value)
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("scatter"));
                Ok(true)
            }
            GraphType::Raincloud
            | GraphType::RaincloudMean
            | GraphType::RaincloudOutliers
            | GraphType::RaincloudMeanOutliers => {
                let y = self
                    .y_column(table)
                    .ok_or("Raincloud requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("Raincloud requires data".into());
                }
                let len = sorted.len();
                let box_elem = BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.32,
                );
                plot.violin(Violin::new(y.to_vec()).at(0.0).width(0.6).name("violin"));
                let mut box_plot = BoxPlot::new([box_elem]).name("box");
                if matches!(
                    self.graph_type,
                    GraphType::RaincloudMean | GraphType::RaincloudMeanOutliers
                ) {
                    let mean = y.iter().copied().sum::<f64>() / len as f64;
                    box_plot = box_plot.means([mean]);
                }
                if matches!(
                    self.graph_type,
                    GraphType::RaincloudOutliers | GraphType::RaincloudMeanOutliers
                ) {
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    let outliers = y
                        .iter()
                        .copied()
                        .filter(|value| {
                            value.is_finite()
                                && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        })
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                plot.box_plot(box_plot);
                let points = y
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, value)| {
                        let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        PlotPoint::new(jitter, value)
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
                Ok(true)
            }
            GraphType::GroupedRaincloud
            | GraphType::GroupedRaincloudMean
            | GraphType::GroupedRaincloudOutliers
            | GraphType::GroupedRaincloudMeanOutliers => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedRaincloud requires Y columns".into());
                }
                let mut all_points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    let mut sorted = values.clone();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if sorted.is_empty() {
                        continue;
                    }
                    let len = sorted.len();
                    let box_elem = BoxElem::new(
                        x,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.32,
                    );
                    plot.violin(
                        Violin::new(values.clone())
                            .at(x)
                            .width(0.6)
                            .name(format!("violin {group_index}")),
                    );
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let mut box_plot = BoxPlot::new([box_elem]).name(format!("box {group_index}"));
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedRaincloudMean | GraphType::GroupedRaincloudMeanOutliers
                    ) {
                        box_plot =
                            box_plot.means([values.iter().copied().sum::<f64>() / len as f64]);
                    }
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedRaincloudOutliers
                            | GraphType::GroupedRaincloudMeanOutliers
                    ) {
                        let iqr = q3 - q1;
                        let outliers = values
                            .iter()
                            .copied()
                            .filter(|value| {
                                value.is_finite()
                                    && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            })
                            .collect::<Vec<_>>();
                        box_plot = box_plot.outliers([outliers]);
                    }
                    plot.box_plot(box_plot);
                    for (sample_index, value) in values.iter().copied().enumerate() {
                        let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        all_points.push(PlotPoint::new(x + jitter, value));
                    }
                }
                plot.points(Points::new(all_points).name("points"));
                Ok(true)
            }
            GraphType::BoxMean => {
                let y = self.y_column(table).ok_or("BoxMean requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxMean requires data".into());
                }
                let len = sorted.len();
                let mean = y.iter().copied().sum::<f64>() / len as f64;
                plot.box_plot(
                    BoxPlot::new([BoxElem::new(
                        0.0,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.6,
                    )])
                    .means([mean])
                    .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::BoxOutliers | GraphType::BoxMeanOutliers => {
                let y = self
                    .y_column(table)
                    .ok_or("BoxOutliers requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxOutliers requires data".into());
                }
                let len = sorted.len();
                let q1 = quantile(&sorted, 0.25);
                let q3 = quantile(&sorted, 0.75);
                let iqr = q3 - q1;
                let low = q1 - 1.5 * iqr;
                let high = q3 + 1.5 * iqr;
                let outliers = y
                    .iter()
                    .copied()
                    .filter(|value| value.is_finite() && (*value < low || *value > high))
                    .collect::<Vec<_>>();
                let mut box_plot = BoxPlot::new([BoxElem::new(
                    0.0,
                    sorted[0],
                    q1,
                    quantile(&sorted, 0.5),
                    q3,
                    sorted[len - 1],
                    0.6,
                )])
                .outliers([outliers])
                .name(self.graph_type.name());
                if self.graph_type == GraphType::BoxMeanOutliers {
                    let mean = y.iter().copied().sum::<f64>() / len as f64;
                    box_plot = box_plot.means([mean]);
                }
                plot.box_plot(box_plot);
                Ok(true)
            }
            GraphType::GroupedBox
            | GraphType::GroupedBoxMean
            | GraphType::GroupedBoxOutliers
            | GraphType::GroupedBoxMeanOutliers
            | GraphType::GroupedBoxScatter
            | GraphType::GroupedBoxMeanScatter
            | GraphType::GroupedBoxOutliersScatter
            | GraphType::GroupedBoxMeanOutliersScatter => {
                let mut boxes = Vec::new();
                let mut means = Vec::new();
                let mut outlier_groups = Vec::new();
                for (index, column) in table.columns.iter().enumerate() {
                    if column.role != ColumnRole::Y {
                        continue;
                    }
                    let Some(values) = column.values.as_f64() else {
                        continue;
                    };
                    let mut sorted = values.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if sorted.is_empty() {
                        continue;
                    }
                    let len = sorted.len();
                    means.push(values.iter().copied().sum::<f64>() / len as f64);
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    outlier_groups.push(
                        values
                            .iter()
                            .copied()
                            .filter(|value| {
                                value.is_finite()
                                    && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            })
                            .collect::<Vec<_>>(),
                    );
                    boxes.push(BoxElem::new(
                        index as f64,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.6,
                    ));
                }
                if boxes.is_empty() {
                    return Err("GroupedBox requires Y columns".into());
                }
                let mut box_plot = BoxPlot::new(boxes).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxMean
                        | GraphType::GroupedBoxMeanOutliers
                        | GraphType::GroupedBoxMeanScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    box_plot = box_plot.means(means);
                }
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxOutliers
                        | GraphType::GroupedBoxMeanOutliers
                        | GraphType::GroupedBoxOutliersScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    box_plot = box_plot.outliers(outlier_groups);
                }
                plot.box_plot(box_plot);
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxScatter
                        | GraphType::GroupedBoxMeanScatter
                        | GraphType::GroupedBoxOutliersScatter
                        | GraphType::GroupedBoxMeanOutliersScatter
                ) {
                    let mut points = Vec::new();
                    let mut group_index = 0usize;
                    for column in &table.columns {
                        if column.role != ColumnRole::Y {
                            continue;
                        }
                        let Some(values) = column.values.as_f64() else {
                            continue;
                        };
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            if !value.is_finite() {
                                continue;
                            }
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.32;
                            points.push(PlotPoint::new(group_index as f64 + jitter, value));
                        }
                        group_index += 1;
                    }
                    plot.points(Points::new(points).name("scatter"));
                }
                Ok(true)
            }
            GraphType::BoxViolin
            | GraphType::BoxMeanViolin
            | GraphType::BoxViolinScatter
            | GraphType::BoxMeanViolinScatter
            | GraphType::BoxOutliersViolin
            | GraphType::BoxMeanOutliersViolin
            | GraphType::BoxOutliersViolinScatter
            | GraphType::BoxMeanOutliersViolinScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("BoxViolin requires a Y column")?;
                let mut sorted = y.to_vec();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if sorted.is_empty() {
                    return Err("BoxViolin requires data".into());
                }
                let len = sorted.len();
                let mut box_plot = BoxPlot::new([BoxElem::new(
                    0.0,
                    sorted[0],
                    quantile(&sorted, 0.25),
                    quantile(&sorted, 0.5),
                    quantile(&sorted, 0.75),
                    sorted[len - 1],
                    0.6,
                )])
                .name("box");
                if matches!(
                    self.graph_type,
                    GraphType::BoxMeanViolin
                        | GraphType::BoxMeanViolinScatter
                        | GraphType::BoxMeanOutliersViolin
                        | GraphType::BoxMeanOutliersViolinScatter
                ) {
                    let mean = y.iter().copied().sum::<f64>() / y.len().max(1) as f64;
                    box_plot = box_plot.means([mean]);
                }
                if matches!(
                    self.graph_type,
                    GraphType::BoxOutliersViolin
                        | GraphType::BoxMeanOutliersViolin
                        | GraphType::BoxOutliersViolinScatter
                        | GraphType::BoxMeanOutliersViolinScatter
                ) {
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    let outliers = y
                        .iter()
                        .copied()
                        .filter(|value| {
                            value.is_finite()
                                && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                        })
                        .collect::<Vec<_>>();
                    box_plot = box_plot.outliers([outliers]);
                }
                plot.box_plot(box_plot);
                plot.violin(Violin::new(y.to_vec()).at(0.0).width(0.5).name("violin"));
                if matches!(
                    self.graph_type,
                    GraphType::BoxViolinScatter
                        | GraphType::BoxMeanViolinScatter
                        | GraphType::BoxOutliersViolinScatter
                        | GraphType::BoxMeanOutliersViolinScatter
                ) {
                    let points = y
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(index, value)| {
                            let jitter = ((index * 7 % 13) as f64 / 13.0 - 0.5) * 0.4;
                            PlotPoint::new(jitter, value)
                        })
                        .collect::<Vec<_>>();
                    plot.points(Points::new(points).name("points"));
                }
                Ok(true)
            }
            GraphType::GroupedBoxViolin
            | GraphType::GroupedBoxViolinScatter
            | GraphType::GroupedBoxMeanViolin
            | GraphType::GroupedBoxMeanViolinScatter
            | GraphType::GroupedBoxOutliersViolin
            | GraphType::GroupedBoxMeanOutliersViolin
            | GraphType::GroupedBoxOutliersViolinScatter
            | GraphType::GroupedBoxMeanOutliersViolinScatter => {
                let mut boxes = Vec::new();
                let mut means = Vec::new();
                let mut points = Vec::new();
                let mut outlier_groups = Vec::new();
                for (index, column) in table.columns.iter().enumerate() {
                    if column.role != ColumnRole::Y {
                        continue;
                    }
                    let Some(values) = column.values.as_f64() else {
                        continue;
                    };
                    let mut sorted = values.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if sorted.is_empty() {
                        continue;
                    }
                    let len = sorted.len();
                    means.push(values.iter().copied().sum::<f64>() / len as f64);
                    let q1 = quantile(&sorted, 0.25);
                    let q3 = quantile(&sorted, 0.75);
                    let iqr = q3 - q1;
                    outlier_groups.push(
                        values
                            .iter()
                            .copied()
                            .filter(|value| {
                                value.is_finite()
                                    && (*value < q1 - 1.5 * iqr || *value > q3 + 1.5 * iqr)
                            })
                            .collect::<Vec<_>>(),
                    );
                    boxes.push(BoxElem::new(
                        index as f64,
                        sorted[0],
                        quantile(&sorted, 0.25),
                        quantile(&sorted, 0.5),
                        quantile(&sorted, 0.75),
                        sorted[len - 1],
                        0.6,
                    ));
                    plot.violin(
                        Violin::new(values.to_vec())
                            .at(index as f64)
                            .width(0.5)
                            .name("violin"),
                    );
                    if matches!(
                        self.graph_type,
                        GraphType::GroupedBoxViolinScatter
                            | GraphType::GroupedBoxMeanViolinScatter
                            | GraphType::GroupedBoxOutliersViolinScatter
                            | GraphType::GroupedBoxMeanOutliersViolinScatter
                    ) {
                        for (sample_index, value) in values.iter().copied().enumerate() {
                            if !value.is_finite() {
                                continue;
                            }
                            let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.4;
                            points.push(PlotPoint::new(index as f64 + jitter, value));
                        }
                    }
                }
                if boxes.is_empty() {
                    return Err("GroupedBoxViolin requires Y columns".into());
                }
                let mut box_plot = BoxPlot::new(boxes).name("boxes");
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxMeanViolin
                        | GraphType::GroupedBoxMeanViolinScatter
                        | GraphType::GroupedBoxMeanOutliersViolin
                        | GraphType::GroupedBoxMeanOutliersViolinScatter
                ) {
                    box_plot = box_plot.means(means);
                }
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxOutliersViolin
                        | GraphType::GroupedBoxMeanOutliersViolin
                        | GraphType::GroupedBoxOutliersViolinScatter
                        | GraphType::GroupedBoxMeanOutliersViolinScatter
                ) {
                    box_plot = box_plot.outliers(outlier_groups);
                }
                plot.box_plot(box_plot);
                if matches!(
                    self.graph_type,
                    GraphType::GroupedBoxViolinScatter
                        | GraphType::GroupedBoxMeanViolinScatter
                        | GraphType::GroupedBoxOutliersViolinScatter
                        | GraphType::GroupedBoxMeanOutliersViolinScatter
                ) {
                    plot.points(Points::new(points).name("points"));
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
