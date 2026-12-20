//! 矩阵、XYZ 和三维图构建。

use super::*;

impl DataPlot {
    /// 功能：构建矩阵图元集合（`build_matrix_items`）。
    /// 输入：`self`、`table`、`plot`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：根据输入配置构建对应对象。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    /// 相关：`build_matrix_items` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `build_matrix_items` 的实现时请同步检查调用方与回归测试。
    pub(super) fn build_matrix_items(
        &self,
        table: &DataTable,
        plot: &mut PlotUi,
    ) -> Result<bool, PlotError> {
        match self.graph_type {
            GraphType::FloatingBars3D => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(4)
                    .collect::<Vec<_>>();
                if columns.len() < 4 {
                    return Err("FloatingBars3D requires four numeric columns".into());
                }
                let count = columns.iter().map(Vec::len).min().unwrap_or(0);
                let bars = (0..count)
                    .map(|index| {
                        (
                            columns[0][index],
                            columns[1][index],
                            columns[2][index],
                            columns[3][index],
                        )
                    })
                    .collect::<Vec<_>>();
                plot.floating_bars3d(FloatingBars3D::new(bars).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::SurfaceXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("SurfaceXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("SurfaceXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("SurfaceXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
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
                );
                plot.surface3d(Surface3D::new(matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Ternary3DSurface | GraphType::Ternary3DSurfaceContour => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .take(4)
                    .collect::<Vec<_>>();
                if columns.len() < 4 {
                    return Err("Ternary3DSurface requires four numeric columns".into());
                }
                let count = columns.iter().map(Vec::len).min().unwrap_or(0);
                let mut points = Vec::with_capacity(count);
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    let (a, b, c, z) = (
                        columns[0][index],
                        columns[1][index],
                        columns[2][index],
                        columns[3][index],
                    );
                    if !(a.is_finite() && b.is_finite() && c.is_finite() && z.is_finite()) {
                        continue;
                    }
                    let x = b + c * 0.5;
                    let y = c * 0.866_025_403_784_438_6;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    points.push((x, y, z));
                }
                if points.is_empty() {
                    return Err("Ternary3DSurface requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for (x, y, z) in points {
                    let col = ((x - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z;
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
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
                );
                let mut surface = Surface3D::new(matrix).name(self.graph_type.name());
                if self.graph_type == GraphType::Ternary3DSurfaceContour {
                    surface = surface.projection(true);
                }
                plot.surface3d(surface);
                Ok(true)
            }
            GraphType::ContourXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("ContourXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("ContourXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("ContourXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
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
                );
                plot.contour(Contour::new(matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::HeatmapXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("HeatmapXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("HeatmapXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("HeatmapXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let z_matrix = (0..bins)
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
                    .collect();
                plot.heatmap(Heatmap::new(z_matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::BubbleMatrixXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("BubbleMatrixXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self
                    .mapping
                    .z
                    .as_ref()
                    .ok_or("BubbleMatrixXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("BubbleMatrixXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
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
                );
                plot.bubble_matrix(BubbleMatrix::new(matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::PolarHeatmapXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("PolarHeatmapXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self
                    .mapping
                    .z
                    .as_ref()
                    .ok_or("PolarHeatmapXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("PolarHeatmapXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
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
                );
                plot.polar_heatmap(PolarHeatmap::new(matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::WindroseXYZ => {
                let y = self
                    .y_column(table)
                    .ok_or("WindroseXYZ requires a Y column")?;
                let x = self.x_column(table, y.len());
                let z_ref = self.mapping.z.as_ref().ok_or("WindroseXYZ requires .z()")?;
                let z = table.f64(&z_ref.0).ok_or("missing Z column")?;
                let count = x.len().min(y.len()).min(z.len());
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for index in 0..count {
                    if x[index].is_finite() && y[index].is_finite() && z[index].is_finite() {
                        min_x = min_x.min(x[index]);
                        max_x = max_x.max(x[index]);
                        min_y = min_y.min(y[index]);
                        max_y = max_y.max(y[index]);
                    }
                }
                if !min_x.is_finite() || !min_y.is_finite() {
                    return Err("WindroseXYZ requires finite data".into());
                }
                let bins = 20usize;
                let span_x = if max_x > min_x { max_x - min_x } else { 1.0 };
                let span_y = if max_y > min_y { max_y - min_y } else { 1.0 };
                let mut sum = vec![vec![0.0_f64; bins]; bins];
                let mut counts = vec![vec![0.0_f64; bins]; bins];
                for index in 0..count {
                    if !(x[index].is_finite() && y[index].is_finite() && z[index].is_finite()) {
                        continue;
                    }
                    let col = ((x[index] - min_x) / span_x * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    let row = ((y[index] - min_y) / span_y * bins as f64)
                        .floor()
                        .clamp(0.0, (bins - 1) as f64) as usize;
                    sum[row][col] += z[index];
                    counts[row][col] += 1.0;
                }
                let matrix = Matrix::with_xy(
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
                );
                plot.windrose(Windrose::new(matrix).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Andrews => {
                let columns = table
                    .columns
                    .iter()
                    .filter(|column| !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if columns.len() < 2 {
                    return Err("Andrews requires at least two numeric columns".into());
                }
                let series = (0..columns[0].len())
                    .map(|index| {
                        columns
                            .iter()
                            .map(|values| values.get(index).copied().unwrap_or(f64::NAN))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                plot.andrews(Andrews::new(series).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::DensityDots => {
                let y = self
                    .y_column(table)
                    .ok_or("Density Dots requires a Y column")?;
                let x = self.x_column(table, y.len());
                let points = x
                    .into_iter()
                    .zip(y.iter().copied())
                    .map(|(x, y)| PlotPoint::new(x, y))
                    .collect::<Vec<_>>();
                plot.density_dots(DensityDots::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::GroupedDensityDots => {
                let groups = table
                    .columns
                    .iter()
                    .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
                    .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
                    .collect::<Vec<_>>();
                if groups.is_empty() {
                    return Err("GroupedDensityDots requires Y columns".into());
                }
                let mut points = Vec::new();
                for (group_index, values) in groups.iter().enumerate() {
                    for value in values {
                        points.push(PlotPoint::new(group_index as f64, *value));
                    }
                }
                plot.density_dots(DensityDots::new(points).name(self.graph_type.name()));
                Ok(true)
            }
            GraphType::Rug => {
                let y = self.y_column(table).ok_or("Rug requires a Y column")?;
                let x = self.x_column(table, y.len());
                plot.rug(Rug::new(x).name(self.graph_type.name()));
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
