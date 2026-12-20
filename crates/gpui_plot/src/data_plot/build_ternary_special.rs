//! 三元图、蜡烛图和特殊图构建。

use super::*;

impl DataPlot {
    /// 功能：构建ternary并且special图元集合（`build_ternary_and_special_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_ternary_and_special_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_ternary_and_special_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_ternary_and_special_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::Lollipop | GraphType::VerticalDropLine => {
                let points = self
                    .points(table)
                    .ok_or("Lollipop requires an X/Y column")?;
                let marker_radius = if self.graph_type == GraphType::Lollipop {
                    4.0
                } else {
                    0.0
                };
                plot.lollipop(
                    Lollipop::new(points)
                        .marker_radius(marker_radius)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Candlestick | GraphType::HighLowClose => {
                let [open, high, low, close] =
                    self.ohlc.as_ref().ok_or("Candlestick requires .ohlc()")?;
                let open = table.f64(&open.0).ok_or("missing open column")?;
                let high = table.f64(&high.0).ok_or("missing high column")?;
                let low = table.f64(&low.0).ok_or("missing low column")?;
                let close = table.f64(&close.0).ok_or("missing close column")?;
                let count = open.len().min(high.len()).min(low.len()).min(close.len());
                let x = self.x_column(table, count);
                let values = (0..count).map(|index| {
                    let open_value = if self.graph_type == GraphType::HighLowClose {
                        close[index]
                    } else {
                        open[index]
                    };
                    Ohlc::new(x[index], open_value, high[index], low[index], close[index])
                });
                plot.candlestick(Candlestick::new(values).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Ternary | GraphType::TernaryScatter => {
                let [a, b, c] = self.ternary.as_ref().ok_or("Ternary requires .ternary()")?;
                let a = table.f64(&a.0).ok_or("missing ternary A column")?;
                let b = table.f64(&b.0).ok_or("missing ternary B column")?;
                let c = table.f64(&c.0).ok_or("missing ternary C column")?;
                let count = a.len().min(b.len()).min(c.len());
                let points = (0..count)
                    .map(|index| [a[index], b[index], c[index]])
                    .collect::<Vec<_>>();
                let mut ternary = Ternary::new(points).name(self.graph_type.name());
                if self.graph_type == GraphType::TernaryScatter {
                    ternary = ternary.line(false).markers(true).closed(false);
                }
                plot.ternary(ternary);
                Ok(true)
            }
            GraphType::Ternary3D
            | GraphType::Ternary3DLine
            | GraphType::Ternary3DError
            | GraphType::Ternary3DLineError
            | GraphType::Ternary3DDrop
            | GraphType::Ternary3DLineDrop
            | GraphType::Ternary3DLineErrorDrop
            | GraphType::Ternary3DErrorDrop => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(4)
                    .collect::<Vec<_>>();
                if columns.len() < 4 {
                    return Err("Ternary3D requires four numeric columns".into());
                }
                let count = columns.iter().map(Vec::len).min().unwrap_or(0);
                let points = (0..count)
                    .map(|index| {
                        (
                            columns[0][index],
                            columns[1][index],
                            columns[2][index],
                            columns[3][index],
                        )
                    })
                    .collect::<Vec<_>>();
                let mut ternary = Ternary3D::new(points).name(self.graph_type.name());
                if matches!(
                    self.graph_type,
                    GraphType::Ternary3DLine
                        | GraphType::Ternary3DLineError
                        | GraphType::Ternary3DLineDrop
                        | GraphType::Ternary3DLineErrorDrop
                ) {
                    ternary = ternary.line(true);
                }
                if matches!(
                    self.graph_type,
                    GraphType::Ternary3DError
                        | GraphType::Ternary3DLineError
                        | GraphType::Ternary3DLineErrorDrop
                        | GraphType::Ternary3DErrorDrop
                ) {
                    ternary = ternary.error_z(0.3);
                }
                if matches!(
                    self.graph_type,
                    GraphType::Ternary3DDrop
                        | GraphType::Ternary3DLineDrop
                        | GraphType::Ternary3DLineErrorDrop
                        | GraphType::Ternary3DErrorDrop
                ) {
                    ternary = ternary.drop_lines(true);
                }
                plot.ternary3d(ternary);
                Ok(true)
            }
            GraphType::Beeswarm => {
                let y = self.y_column(table).ok_or("Beeswarm requires a Y column")?;
                let x = self.x_column(table, y.len());
                let points = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .enumerate()
                    .map(|(index, (x, y))| {
                        let jitter = ((index * 7 % 11) as f64 / 11.0 - 0.5) * 0.28;
                        PlotPoint::new(x + jitter, y)
                    })
                    .collect::<Vec<_>>();
                plot.points(Points::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GroupedBeeswarm => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedBeeswarm requires Y columns".into());
                }
                let mut points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    let x = group_index as f64;
                    for (sample_index, value) in values.iter().copied().enumerate() {
                        let jitter = ((sample_index * 7 % 13) as f64 / 13.0 - 0.5) * 0.5;
                        points.push(PlotPoint::new(x + jitter, value));
                    }
                }
                plot.points(Points::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Waterfall | GraphType::Bridge | GraphType::HorizontalBridge => {
                let y = self
                    .y_column(table)
                    .ok_or("Waterfall requires a Y column")?;
                plot.waterfall(
                    Waterfall::new(y.to_vec())
                        .total(matches!(
                            self.graph_type,
                            GraphType::Bridge | GraphType::HorizontalBridge
                        ))
                        .horizontal(self.graph_type == GraphType::HorizontalBridge)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
