//! 柱图、浮动柱、甘特图和子弹图构建。

use super::*;

impl DataPlot {
    /// 功能：构建柱并且gantt图元集合（`build_bar_and_gantt_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_bar_and_gantt_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_bar_and_gantt_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_bar_and_gantt_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::Bar
            | GraphType::BarError
            | GraphType::BarLine
            | GraphType::BarLineSymbol => {
                let y = self.y_column(table).ok_or("Bar requires a Y column")?;
                let x = self.x_column(table, y.len());
                let centers = x.clone();
                let bars = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .map(|(x, y)| Bar::new(x, y, 0.62))
                    .collect::<Vec<_>>();
                let mut chart = BarChart::new(bars)
                    .horizontal(true)
                    .name(self.graph_type.name());
                if self.graph_type == GraphType::BarError {
                    let error = self
                        .mapping
                        .error_y
                        .as_ref()
                        .ok_or("BarError requires .error_y()")?;
                    let error = table.f64(&error.0).ok_or("missing error column")?;
                    chart = chart.error_y(error.to_vec());
                }
                plot.bar_chart(chart);
                if matches!(
                    self.graph_type,
                    GraphType::BarLine | GraphType::BarLineSymbol
                ) {
                    let second = table
                        .columns
                        .iter()
                        .filter(|column| column.role == ColumnRole::Y)
                        .filter_map(|column| column.values.as_f64())
                        .nth(1)
                        .unwrap_or(y);
                    let line = second
                        .iter()
                        .enumerate()
                        .take(centers.len())
                        .map(|(index, value)| PlotPoint::new(*value, centers[index]))
                        .collect::<Vec<_>>();
                    let mut line = Line::new(line).name("line");
                    if self.graph_type == GraphType::BarLineSymbol {
                        line = line.markers(3.0);
                    }
                    plot.line(line);
                }
                Ok(true)
            }
            GraphType::FloatingColumn => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumn requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumn requires a lower column")?;
                let bars = x.into_iter().enumerate().take(y.len()).map(|(index, x)| {
                    RangeBar::new(x, lower.get(index).copied().unwrap_or(0.0), y[index])
                });
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::FloatingColumnScatter => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnScatter requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnScatter requires a lower column")?;
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], (lower[index] + y[index]) * 0.5))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("points"));
                Ok(true)
            }
            GraphType::FloatingColumnLine => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnLine requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnLine requires a lower column")?;
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], (lower[index] + y[index]) * 0.5))
                    .collect::<Vec<_>>();
                plot.line(Line::new(points).name("line"));
                Ok(true)
            }
            GraphType::FloatingColumnScatterLine => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnScatterLine requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnScatterLine requires a lower column")?;
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], (lower[index] + y[index]) * 0.5))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points.clone()).name("points"));
                plot.line(Line::new(points).name("line"));
                Ok(true)
            }
            GraphType::FloatingColumnError => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnError requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnError requires a lower column")?;
                let error = self
                    .mapping
                    .error_y
                    .as_ref()
                    .and_then(|error| table.f64(&error.0))
                    .ok_or("FloatingColumnError requires .error_y()")?;
                let count = x.len().min(y.len()).min(lower.len()).min(error.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(
                    FloatingColumn::new(bars)
                        .errors(error.iter().copied().take(count))
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::FloatingColumnLabel => {
                let y = self
                    .y_column(table)
                    .ok_or("FloatingColumnLabel requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("FloatingColumnLabel requires a lower column")?;
                let labels = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_strings())
                    .next()
                    .map(|values| values.iter().cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                let count = x.len().min(y.len()).min(lower.len());
                let bars = (0..count).map(|index| RangeBar::new(x[index], lower[index], y[index]));
                plot.floating_column(
                    FloatingColumn::new(bars)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::RangeBar => {
                let y = self.y_column(table).ok_or("RangeBar requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("RangeBar requires a lower column")?;
                let bars = x.into_iter().enumerate().take(y.len()).map(|(index, x)| {
                    RangeBar::new(x, lower.get(index).copied().unwrap_or(0.0), y[index])
                });
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Interval => {
                let y = self.y_column(table).ok_or("Interval requires a Y column")?;
                let x = self.x_column(table, y.len());
                let lower = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("Interval requires a lower column")?;
                let upper = self
                    .upper
                    .as_ref()
                    .and_then(|upper| table.f64(&upper.0))
                    .ok_or("Interval requires an upper column")?;
                let count = x.len().min(y.len()).min(lower.len()).min(upper.len());
                let bars =
                    (0..count).map(|index| RangeBar::new(x[index], lower[index], upper[index]));
                plot.floating_column(FloatingColumn::new(bars).name(self.graph_type.name()));
                let points = (0..count)
                    .map(|index| PlotPoint::new(x[index], y[index]))
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name("mean"));
                Ok(true)
            }
            GraphType::Gantt => {
                let end = self.y_column(table).ok_or("Gantt requires a Y column")?;
                let start = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("Gantt requires a start column")?;
                let tasks = (0..end.len().min(start.len()))
                    .map(|index| GanttTask::new(index as f64, start[index], end[index]));
                plot.gantt(Gantt::new(tasks).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GanttProgress => {
                let end = self
                    .y_column(table)
                    .ok_or("GanttProgress requires an end column")?;
                let start = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .ok_or("GanttProgress requires a start column")?;
                let progress = self
                    .upper
                    .as_ref()
                    .and_then(|upper| table.f64(&upper.0))
                    .ok_or("GanttProgress requires a progress column")?;
                let count = end.len().min(start.len()).min(progress.len());
                let tasks = (0..count).map(|index| {
                    GanttTask::new(index as f64, start[index], end[index]).progress(progress[index])
                });
                plot.gantt(Gantt::new(tasks).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Bullet => {
                let value = self
                    .y_column(table)
                    .and_then(|values| values.first().copied())
                    .ok_or("Bullet requires a Y column")?;
                let target = self
                    .lower
                    .as_ref()
                    .and_then(|lower| table.f64(&lower.0))
                    .and_then(|values| values.first().copied())
                    .unwrap_or(value);
                plot.bullet(Bullet::new(value, target).name(self.graph_type.name()));
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
