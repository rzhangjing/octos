//! 饼图、文本和参考线等基础图构建。

use super::*;

impl DataPlot {
    /// 功能：构建annotation图元集合（`build_annotation_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_annotation_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_annotation_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_annotation_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::ProbabilityPlot => {
                let y = self
                    .y_column(table)
                    .ok_or("ProbabilityPlot requires a Y column")?;
                plot.qq_plot(QQPlot::new(y.to_vec()).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GroupedProbabilityPlot => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedProbabilityPlot requires Y columns".into());
                }
                for (series_index, values) in series.into_iter().enumerate() {
                    plot.qq_plot(QQPlot::new(values).name(format!("probability {series_index}")));
                }
                Ok(true)
            }
            GraphType::Pie | GraphType::Doughnut => {
                let y = self.y_column(table).ok_or("Pie requires a Y column")?;
                let mut pie = Pie::new(y.iter().copied()).name(self.graph_type.name());
                if self.graph_type == GraphType::Doughnut {
                    pie = pie.inner_radius(0.55);
                }
                plot.pie(pie);
                Ok(true)
            }
            GraphType::Pie3D | GraphType::Donut3D => {
                let y = self.y_column(table).ok_or("Pie3D requires a Y column")?;
                let mut pie = Pie3D::new(y.iter().copied()).name(self.graph_type.name());
                if self.graph_type == GraphType::Donut3D {
                    pie = pie.inner_radius(0.5);
                }
                plot.pie3d(pie);
                Ok(true)
            }
            GraphType::Polygon => {
                let points = self
                    .points(table)
                    .ok_or("Polygon requires X/Y columns")?
                    .resolve(0.0..=0.0);
                plot.polygon(Polygon::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Text => {
                let points = self
                    .points(table)
                    .ok_or("Text requires X/Y columns")?
                    .resolve(0.0..=0.0);
                let position = *points.first().ok_or("Text requires at least one point")?;
                let text = self
                    .labels(table, points.len())
                    .and_then(|labels| labels.into_iter().next())
                    .unwrap_or_else(|| self.graph_type.name().to_string());
                plot.text(Text::new(position, text).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::HLine => {
                let y = self
                    .y_column(table)
                    .and_then(|values| values.first().copied())
                    .ok_or("HLine requires a Y value")?;
                plot.hline(HLine::new(y).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::VLine => {
                let y = self.y_column(table).ok_or("VLine requires a Y column")?;
                let x = self
                    .x_column(table, y.len())
                    .first()
                    .copied()
                    .ok_or("VLine requires an X value")?;
                plot.vline(VLine::new(x).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Span => {
                let y = self.y_column(table).ok_or("Span requires a Y column")?;
                let x = self.x_column(table, y.len());
                let minimum = x.iter().copied().fold(f64::INFINITY, f64::min);
                let maximum = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                if !minimum.is_finite() || !maximum.is_finite() {
                    return Err("Span requires finite X values".into());
                }
                plot.span(
                    Span::new()
                        .x_range(minimum, maximum)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
