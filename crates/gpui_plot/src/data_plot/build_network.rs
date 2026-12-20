//! 网络、层级、桑基和特殊坐标图构建。

use super::*;

impl DataPlot {
    /// 功能：构建网络图元集合（`build_network_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_network_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_network_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_network_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::StackedBridge
            | GraphType::StackedTotalBridge
            | GraphType::HorizontalStackedBridge
            | GraphType::HorizontalStackedTotalBridge => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("StackedBridge requires Y columns".into());
                }
                plot.stacked_bridge(
                    StackedBridge::new(series)
                        .total(matches!(
                            self.graph_type,
                            GraphType::StackedTotalBridge | GraphType::HorizontalStackedTotalBridge
                        ))
                        .horizontal(matches!(
                            self.graph_type,
                            GraphType::HorizontalStackedBridge
                                | GraphType::HorizontalStackedTotalBridge
                        ))
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Vector => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 4 {
                    return Err("Vector requires X, Y, X2 and Y2 columns".into());
                }
                let (x1, y1, x2, y2) = (&numeric[0], &numeric[1], &numeric[2], &numeric[3]);
                let count = x1.len().min(y1.len()).min(x2.len()).min(y2.len());
                let arrows = (0..count)
                    .filter_map(|index| {
                        let (x1, y1, x2, y2) = (x1[index], y1[index], x2[index], y2[index]);
                        if ![x1, y1, x2, y2].into_iter().all(f64::is_finite) {
                            return None;
                        }
                        Some(Arrow::new(PlotPoint::new(x1, y1), PlotPoint::new(x2, y2)))
                    })
                    .collect::<Vec<_>>();
                if arrows.is_empty() {
                    return Err("Vector requires finite data".into());
                }
                plot.arrows(Arrows::new(arrows).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::VectorAngle => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 4 {
                    return Err("VectorAngle requires X, Y, Angle and Magnitude columns".into());
                }
                let (x, y, angle, magnitude) = (&numeric[0], &numeric[1], &numeric[2], &numeric[3]);
                let count = x.len().min(y.len()).min(angle.len()).min(magnitude.len());
                let arrows = (0..count)
                    .filter_map(|index| {
                        let (x, y, angle, magnitude) =
                            (x[index], y[index], angle[index], magnitude[index]);
                        if ![x, y, angle, magnitude].into_iter().all(f64::is_finite) {
                            return None;
                        }
                        let radians = angle.to_radians();
                        Some(Arrow::new(
                            PlotPoint::new(x, y),
                            PlotPoint::new(
                                x + magnitude * radians.cos(),
                                y + magnitude * radians.sin(),
                            ),
                        ))
                    })
                    .collect::<Vec<_>>();
                if arrows.is_empty() {
                    return Err("VectorAngle requires finite data".into());
                }
                plot.arrows(Arrows::new(arrows).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Vector3D => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 6 {
                    return Err("Vector3D requires X, Y, Z, DX, DY and DZ columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let vectors = (0..count)
                    .filter_map(|index| {
                        let values = (0..6)
                            .map(|column| numeric[column][index])
                            .collect::<Vec<_>>();
                        if !values.iter().all(|value| value.is_finite()) {
                            return None;
                        }
                        Some(Vector3::new(
                            values[0], values[1], values[2], values[3], values[4], values[5],
                        ))
                    })
                    .collect::<Vec<_>>();
                if vectors.is_empty() {
                    return Err("Vector3D requires finite data".into());
                }
                plot.vector3d(Vector3D::new(vectors).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::PolarQuiver => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 4 {
                    return Err(
                        "PolarQuiver requires Angle, Radius, Angle2 and Radius2 columns".into(),
                    );
                }
                let (angle, radius, angle2, radius2) =
                    (&numeric[0], &numeric[1], &numeric[2], &numeric[3]);
                let count = angle
                    .len()
                    .min(radius.len())
                    .min(angle2.len())
                    .min(radius2.len());
                let arrows = (0..count)
                    .filter_map(|index| {
                        let (angle, radius, angle2, radius2) =
                            (angle[index], radius[index], angle2[index], radius2[index]);
                        if ![angle, radius, angle2, radius2]
                            .into_iter()
                            .all(f64::is_finite)
                        {
                            return None;
                        }
                        let (a1, r1) = (angle.to_radians(), radius);
                        let (a2, r2) = (angle2.to_radians(), radius2);
                        Some(Arrow::new(
                            PlotPoint::new(r1 * a1.cos(), r1 * a1.sin()),
                            PlotPoint::new(r2 * a2.cos(), r2 * a2.sin()),
                        ))
                    })
                    .collect::<Vec<_>>();
                if arrows.is_empty() {
                    return Err("PolarQuiver requires finite data".into());
                }
                plot.arrows(Arrows::new(arrows).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Durov => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 6 {
                    return Err("Durov requires Ca, Mg, NaK, HCO3, SO4 and Cl columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let samples = (0..rows)
                    .map(|row| {
                        numeric
                            .iter()
                            .take(6)
                            .map(|values| values[row])
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.durov(Durov::new(samples).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::SmithChart => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 2 {
                    return Err("SmithChart requires Resistance and Reactance columns".into());
                }
                let count = numeric[0].len().min(numeric[1].len());
                let points = (0..count)
                    .filter_map(|index| {
                        let (resistance, reactance) = (numeric[0][index], numeric[1][index]);
                        (resistance.is_finite() && reactance.is_finite())
                            .then_some((resistance, reactance))
                    })
                    .collect::<Vec<_>>();
                if points.is_empty() {
                    return Err("SmithChart requires finite data".into());
                }
                plot.smith_chart(SmithChart::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Piper => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 6 {
                    return Err("Piper requires Ca, Mg, NaK, HCO3, SO4 and Cl columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let samples = (0..rows)
                    .map(|row| {
                        numeric
                            .iter()
                            .take(6)
                            .map(|values| values[row])
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.piper(Piper::new(samples).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::ClusterPlot => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("ClusterPlot requires X, Y and Group columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let pairs = (0..count)
                    .filter_map(|index| {
                        let (x, y) = (numeric[0][index], numeric[1][index]);
                        (x.is_finite() && y.is_finite())
                            .then_some((PlotPoint::new(x, y), numeric[2][index].max(0.0) as usize))
                    })
                    .collect::<Vec<_>>();
                let points = pairs.iter().map(|(point, _)| *point).collect::<Vec<_>>();
                let groups = pairs.iter().map(|(_, group)| *group).collect::<Vec<_>>();
                if points.is_empty() {
                    return Err("ClusterPlot requires finite data".into());
                }
                let group_count = groups.iter().copied().max().unwrap_or(0) + 1;
                let labels = (0..group_count)
                    .map(|index| format!("G{index}"))
                    .collect::<Vec<_>>();
                plot.cluster_plot(
                    ClusterPlot::new(points, groups)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Alluvial | GraphType::ParallelSets => {
                let mut stages = Vec::new();
                let mut values = None;
                for column in &table.columns {
                    if let Some(strings) = column.values.as_strings() {
                        stages.push(strings.to_vec());
                    } else if let Some(numbers) = column.values.as_f64() {
                        values = Some(numbers.to_vec());
                    }
                }
                if stages.is_empty() {
                    return Err("Alluvial requires text/category columns".into());
                }
                let values = values.ok_or("Alluvial requires a numeric value column")?;
                plot.alluvial(Alluvial::new(stages, values).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Dendrogram => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("Dendrogram requires Left, Right and Height columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let merges = (0..rows)
                    .filter_map(|row| {
                        let left = numeric[0][row];
                        let right = numeric[1][row];
                        let height = numeric[2][row];
                        if !(left.is_finite() && right.is_finite() && height.is_finite()) {
                            return None;
                        }
                        Some((left.max(0.0) as usize, right.max(0.0) as usize, height))
                    })
                    .collect::<Vec<_>>();
                if merges.is_empty() {
                    return Err("Dendrogram requires finite data".into());
                }
                let labels = (0..=merges.len())
                    .map(|index| format!("L{index}"))
                    .collect::<Vec<_>>();
                plot.dendrogram(
                    Dendrogram::new(merges)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Stiff => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 2 {
                    return Err("Stiff requires at least two numeric columns".into());
                }
                let rows = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let samples = (0..rows)
                    .map(|row| numeric.iter().map(|values| values[row]).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                let labels = (0..rows).map(|row| row.to_string()).collect::<Vec<_>>();
                plot.stiff(
                    Stiff::new(samples)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Chord => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("Chord requires Source, Target and Value columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let mut flows = Vec::new();
                let mut node_count = 0;
                for index in 0..count {
                    let source = numeric[0][index];
                    let target = numeric[1][index];
                    let value = numeric[2][index];
                    if !(source.is_finite() && target.is_finite() && value.is_finite()) {
                        continue;
                    }
                    let source = source.max(0.0) as usize;
                    let target = target.max(0.0) as usize;
                    node_count = node_count.max(source).max(target);
                    flows.push((source, target, value));
                }
                if flows.is_empty() {
                    return Err("Chord requires finite data".into());
                }
                let labels = (0..=node_count)
                    .map(|index| index.to_string())
                    .collect::<Vec<_>>();
                plot.chord(Chord::new(labels, flows).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Network => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 2 {
                    return Err("Network requires Source and Target columns".into());
                }
                let count = numeric[0].len().min(numeric[1].len());
                let mut edges = Vec::new();
                let mut node_count = 0;
                for index in 0..count {
                    let from = numeric[0][index];
                    let to = numeric[1][index];
                    if !(from.is_finite() && to.is_finite()) {
                        continue;
                    }
                    let from = from.max(0.0) as usize;
                    let to = to.max(0.0) as usize;
                    let weight = numeric
                        .get(2)
                        .and_then(|values| values.get(index))
                        .copied()
                        .filter(|value| value.is_finite())
                        .unwrap_or(1.0);
                    node_count = node_count.max(from).max(to);
                    edges.push(NetworkEdge { from, to, weight });
                }
                if edges.is_empty() {
                    return Err("Network requires finite data".into());
                }
                let nodes = (0..=node_count)
                    .map(|index| NetworkNode {
                        label: index.to_string(),
                    })
                    .collect::<Vec<_>>();
                plot.network(Network::new(nodes, edges).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::KiteDiagram => {
                let mut series = Vec::new();
                let mut labels = Vec::new();
                for column in &table.columns {
                    if column.role != ColumnRole::Y || column.values.is_empty() {
                        continue;
                    }
                    let Some(values) = column.values.as_f64() else {
                        continue;
                    };
                    series.push(values.to_vec());
                    labels.push(column.name.clone());
                }
                if series.is_empty() {
                    return Err("KiteDiagram requires Y columns".into());
                }
                let count = series.iter().map(Vec::len).max().unwrap_or(0);
                let x = self.x_column(table, count);
                plot.kite_diagram(
                    KiteDiagram::new(series)
                        .x(x)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Sankey => {
                let numeric = table
                    .columns
                    .iter()
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if numeric.len() < 3 {
                    return Err("Sankey requires Source, Target and Value columns".into());
                }
                let count = numeric.iter().map(Vec::len).min().unwrap_or(0);
                let flows = (0..count)
                    .filter_map(|index| {
                        let source = numeric[0][index];
                        let target = numeric[1][index];
                        let value = numeric[2][index];
                        if !(source.is_finite() && target.is_finite() && value.is_finite()) {
                            return None;
                        }
                        Some((source.max(0.0) as usize, target.max(0.0) as usize, value))
                    })
                    .collect::<Vec<_>>();
                if flows.is_empty() {
                    return Err("Sankey requires finite data".into());
                }
                let node_count = flows
                    .iter()
                    .map(|(from, to, _)| (*from).max(*to))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let labels = (0..node_count)
                    .map(|index| index.to_string())
                    .collect::<Vec<_>>();
                plot.sankey(
                    Sankey::new(flows)
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Sunburst => {
                let y = self.y_column(table).ok_or("Sunburst requires a Y column")?;
                let x = self.x_column(table, y.len());
                let labels = (0..y.len())
                    .map(|index| {
                        x.get(index)
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| format!("{:.2}", y[index]))
                    })
                    .collect::<Vec<_>>();
                plot.sunburst(
                    Sunburst::new(y.to_vec())
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::Treemap => {
                let y = self.y_column(table).ok_or("Treemap requires a Y column")?;
                let x = self.x_column(table, y.len());
                let labels = (0..y.len())
                    .map(|index| {
                        x.get(index)
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| format!("{:.2}", y[index]))
                    })
                    .collect::<Vec<_>>();
                plot.treemap(
                    Treemap::new(y.to_vec())
                        .labels(labels)
                        .name(self.graph_type.name()),
                );
                Ok(true)
            }
            GraphType::SymmetryPlot => {
                let mut values = self
                    .y_column(table)
                    .ok_or("SymmetryPlot requires a Y column")?
                    .to_vec();
                values.retain(|value| value.is_finite());
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if values.len() < 2 {
                    return Err("SymmetryPlot requires at least two finite values".into());
                }
                let median = if values.len() % 2 == 0 {
                    (values[values.len() / 2 - 1] + values[values.len() / 2]) / 2.0
                } else {
                    values[values.len() / 2]
                };
                let half = values.len() / 2;
                let points = (0..half)
                    .map(|index| {
                        let lower = median - values[index];
                        let upper = values[values.len() - 1 - index] - median;
                        PlotPoint::new(upper, lower)
                    })
                    .collect::<Vec<_>>();
                let max = points
                    .iter()
                    .map(|point| point.x.max(point.y))
                    .fold(0.0_f64, f64::max)
                    .max(1e-12);
                plot.set_bounds(PlotBounds::new(0.0, max * 1.05, 0.0, max * 1.05));
                plot.line(
                    Line::new(vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(max, max)])
                        .name("symmetry reference"),
                );
                plot.points(Points::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GroupedSymmetryPlot => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedSymmetryPlot requires Y columns".into());
                }
                let mut groups = Vec::new();
                let mut max = 0.0_f64;
                for values in series {
                    let mut values = values
                        .into_iter()
                        .filter(|value| value.is_finite())
                        .collect::<Vec<_>>();
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if values.len() < 2 {
                        continue;
                    }
                    let median = if values.len() % 2 == 0 {
                        (values[values.len() / 2 - 1] + values[values.len() / 2]) / 2.0
                    } else {
                        values[values.len() / 2]
                    };
                    let half = values.len() / 2;
                    let points = (0..half)
                        .map(|index| {
                            let lower = median - values[index];
                            let upper = values[values.len() - 1 - index] - median;
                            PlotPoint::new(upper, lower)
                        })
                        .collect::<Vec<_>>();
                    max = points
                        .iter()
                        .map(|point| point.x.max(point.y))
                        .fold(max, f64::max);
                    groups.push(points);
                }
                if groups.is_empty() {
                    return Err("GroupedSymmetryPlot requires at least two finite values".into());
                }
                let max = max.max(1e-12);
                plot.set_bounds(PlotBounds::new(0.0, max * 1.05, 0.0, max * 1.05));
                plot.line(
                    Line::new(vec![PlotPoint::new(0.0, 0.0), PlotPoint::new(max, max)])
                        .name("symmetry reference"),
                );
                for (group_index, points) in groups.into_iter().enumerate() {
                    plot.points(Points::new(points).name(format!("symmetry {group_index}")));
                }
                Ok(true)
            }
            GraphType::Cdf => {
                let mut values = self
                    .y_column(table)
                    .ok_or("CDF requires a Y column")?
                    .to_vec();
                values.retain(|value| value.is_finite());
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if values.is_empty() {
                    return Err("CDF requires finite data".into());
                }
                let count = values.len() as f64;
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| PlotPoint::new(*value, (index + 1) as f64 / count))
                    .collect::<Vec<_>>();
                plot.line(Line::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GroupedCdf => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedCdf requires Y columns".into());
                }
                for (series_index, values) in series.into_iter().enumerate() {
                    let mut values = values
                        .into_iter()
                        .filter(|value| value.is_finite())
                        .collect::<Vec<_>>();
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if values.is_empty() {
                        continue;
                    }
                    let count = values.len() as f64;
                    let points = values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| PlotPoint::new(*value, (index + 1) as f64 / count))
                        .collect::<Vec<_>>();
                    plot.line(Line::new(points).name(format!("cdf {series_index}")));
                }
                Ok(true)
            }
            GraphType::Pareto => {
                let mut values = self
                    .y_column(table)
                    .ok_or("Pareto requires a Y column")?
                    .to_vec();
                values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                if values.is_empty() {
                    return Err("Pareto requires data".into());
                }
                let max = values[0];
                let total = values.iter().sum::<f64>().max(1e-12);
                let bars = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| Bar::new(index as f64 + 0.5, *value, 0.62));
                plot.set_bounds(PlotBounds::new(0.0, values.len() as f64, 0.0, max * 1.05));
                plot.bar_chart(BarChart::new(bars).name("pareto"));
                let mut cumulative = 0.0;
                let line = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        cumulative += value;
                        PlotPoint::new(index as f64 + 0.5, cumulative / total * max)
                    })
                    .collect::<Vec<_>>();
                plot.line(Line::new(line).name("cumulative"));
                Ok(true)
            }
            GraphType::GroupedPareto => {
                let series = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if series.is_empty() {
                    return Err("GroupedPareto requires Y columns".into());
                }
                let series = series
                    .into_iter()
                    .map(|mut values| {
                        values
                            .sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                        values
                    })
                    .collect::<Vec<_>>();
                let max = series
                    .iter()
                    .flatten()
                    .copied()
                    .fold(0.0_f64, f64::max)
                    .max(1e-12);
                let max_len = series.iter().map(Vec::len).max().unwrap_or(1);
                let bar_width = 0.8 / series.len() as f64;
                let mut bars = Vec::new();
                for (series_index, values) in series.iter().enumerate() {
                    let total = values.iter().sum::<f64>().max(1e-12);
                    let offset =
                        (series_index as f64 - (series.len() as f64 - 1.0) / 2.0) * bar_width;
                    let mut cumulative = 0.0;
                    let mut line = Vec::new();
                    for (index, value) in values.iter().copied().enumerate() {
                        let x = index as f64 + 0.5 + offset;
                        bars.push(Bar::new(x, value, bar_width));
                        cumulative += value;
                        line.push(PlotPoint::new(x, cumulative / total * max));
                    }
                    plot.line(Line::new(line).name(format!("cumulative {series_index}")));
                }
                plot.set_bounds(PlotBounds::new(0.0, max_len as f64, 0.0, max * 1.05));
                plot.bar_chart(BarChart::new(bars).name("grouped pareto"));
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
