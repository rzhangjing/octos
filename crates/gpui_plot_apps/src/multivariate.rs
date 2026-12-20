//! 多元分析与降维 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// 主成分分析 App。
pub struct PcaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 是否对列做标准化。
    pub standardize: bool,
}

impl PcaApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            standardize: false,
        }
    }
}

impl Default for PcaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PcaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.pca"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "PCA"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "主成分分析"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("PCA requires at least two numeric columns".into());
        }
        let rows = columns
            .iter()
            .map(|(_, values)| values.len())
            .min()
            .unwrap_or(0);
        let mut data = Vec::new();
        for row in 0..rows {
            let mut values = Vec::with_capacity(columns.len());
            let mut valid = true;
            for (_, column) in &columns {
                let value = column[row];
                if !value.is_finite() {
                    valid = false;
                    break;
                }
                values.push(value);
            }
            if valid {
                data.push(values);
            }
        }
        if data.len() < 2 {
            return Err("PCA requires at least two complete rows".into());
        }
        let n = data.len();
        let p = columns.len();
        let means = (0..p)
            .map(|column| data.iter().map(|row| row[column]).sum::<f64>() / n as f64)
            .collect::<Vec<_>>();
        let mut centered = data;
        for row in &mut centered {
            for (column, mean) in row.iter_mut().zip(means.iter()) {
                *column -= mean;
            }
        }
        if self.standardize {
            for column in 0..p {
                let variance =
                    centered.iter().map(|row| row[column].powi(2)).sum::<f64>() / (n - 1) as f64;
                if variance <= f64::EPSILON {
                    return Err("PCA cannot standardize a constant column".into());
                }
                let standard_deviation = variance.sqrt();
                for row in &mut centered {
                    row[column] /= standard_deviation;
                }
            }
        }
        let mut covariance = vec![vec![0.0_f64; p]; p];
        for row in &centered {
            for left in 0..p {
                for right in left..p {
                    covariance[left][right] += row[left] * row[right];
                }
            }
        }
        for left in 0..p {
            for right in left..p {
                let value = covariance[left][right] / n as f64;
                covariance[left][right] = value;
                covariance[right][left] = value;
            }
        }
        let components = jacobi_eigen(covariance);
        let total = components
            .iter()
            .map(|(value, _)| value.max(0.0))
            .sum::<f64>();
        if total <= f64::EPSILON {
            return Err("PCA requires nonzero variance".into());
        }
        let mut text = String::from("PCA\n");
        let mut cumulative = 0.0_f64;
        for (index, (value, loadings)) in components.iter().take(p.min(5)).enumerate() {
            let proportion = value.max(0.0) / total;
            cumulative += proportion;
            let loadings = columns
                .iter()
                .zip(loadings.iter())
                .map(|((name, _), loading)| format!("{name}={loading:.6}"))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!(
                "PC{}: eigenvalue = {:.6}, variance = {:.6}, cumulative = {:.6}\n  loadings: {loadings}\n",
                index + 1,
                value,
                proportion,
                cumulative
            ));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// K-Means 聚类 App。
pub struct KMeansApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 聚类数。
    pub k: usize,
}

impl KMeansApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            k: 3,
        }
    }
}

impl Default for KMeansApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KMeansApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.k-means"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "K-Means"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "K-Means 聚类"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.is_empty() {
            return Err("K-Means requires numeric columns".into());
        }
        let rows = columns
            .iter()
            .map(|(_, values)| values.len())
            .min()
            .unwrap_or(0);
        let mut data = Vec::new();
        for row in 0..rows {
            let mut values = Vec::with_capacity(columns.len());
            let mut valid = true;
            for (_, column) in &columns {
                let value = column[row];
                if !value.is_finite() {
                    valid = false;
                    break;
                }
                values.push(value);
            }
            if valid {
                data.push(values);
            }
        }
        if self.k == 0 || self.k > data.len() {
            return Err("K-Means requires 1 <= k <= number of rows".into());
        }
        let k = self.k;
        let mut centroids = Vec::with_capacity(k);
        centroids.push(data[0].clone());
        while centroids.len() < k {
            let mut best_index = 0;
            let mut best_distance = 0.0_f64;
            for (index, point) in data.iter().enumerate() {
                let minimum = centroids
                    .iter()
                    .map(|centroid| squared_distance(point, centroid))
                    .fold(f64::INFINITY, f64::min);
                if minimum > best_distance {
                    best_distance = minimum;
                    best_index = index;
                }
            }
            if best_distance <= f64::EPSILON {
                return Err("K-Means requires at least k distinct points".into());
            }
            centroids.push(data[best_index].clone());
        }
        let mut iterations = 0;
        for _ in 0..100 {
            iterations += 1;
            let mut assignments = Vec::with_capacity(data.len());
            for point in &data {
                let mut best = 0;
                let mut best_distance = f64::INFINITY;
                for (index, centroid) in centroids.iter().enumerate() {
                    let distance = squared_distance(point, centroid);
                    if distance < best_distance {
                        best_distance = distance;
                        best = index;
                    }
                }
                assignments.push(best);
            }
            let mut sums = vec![vec![0.0_f64; columns.len()]; k];
            let mut counts = vec![0usize; k];
            for (point, assignment) in data.iter().zip(assignments.iter()) {
                counts[*assignment] += 1;
                for (sum, value) in sums[*assignment].iter_mut().zip(point.iter()) {
                    *sum += value;
                }
            }
            let mut changed = false;
            for index in 0..k {
                if counts[index] == 0 {
                    continue;
                }
                let count = counts[index] as f64;
                for (centroid, sum) in centroids[index].iter_mut().zip(sums[index].iter()) {
                    let value = *sum / count;
                    if (*centroid - value).abs() > 1e-9 {
                        changed = true;
                    }
                    *centroid = value;
                }
            }
            if !changed {
                break;
            }
        }
        let assignments = data
            .iter()
            .map(|point| {
                centroids
                    .iter()
                    .enumerate()
                    .min_by(|left, right| {
                        squared_distance(point, left.1)
                            .partial_cmp(&squared_distance(point, right.1))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(index, _)| index)
                    .unwrap_or(0)
            })
            .collect::<Vec<_>>();
        let inertia = data
            .iter()
            .zip(assignments.iter())
            .map(|(point, assignment)| squared_distance(point, &centroids[*assignment]))
            .sum::<f64>();
        let mut counts = vec![0usize; k];
        for assignment in &assignments {
            counts[*assignment] += 1;
        }
        let silhouette = if k < 2 {
            0.0
        } else {
            let mut total = 0.0_f64;
            for (index, point) in data.iter().enumerate() {
                let cluster = assignments[index];
                let same_count = counts[cluster];
                let within = if same_count > 1 {
                    data.iter()
                        .enumerate()
                        .filter(|(other, _)| *other != index && assignments[*other] == cluster)
                        .map(|(_, other_point)| squared_distance(point, other_point).sqrt())
                        .sum::<f64>()
                        / (same_count - 1) as f64
                } else {
                    0.0
                };
                let mut nearest = f64::INFINITY;
                for other_cluster in 0..k {
                    if other_cluster == cluster || counts[other_cluster] == 0 {
                        continue;
                    }
                    let mean = data
                        .iter()
                        .enumerate()
                        .filter(|(other, _)| assignments[*other] == other_cluster)
                        .map(|(_, other_point)| squared_distance(point, other_point).sqrt())
                        .sum::<f64>()
                        / counts[other_cluster] as f64;
                    nearest = nearest.min(mean);
                }
                if nearest.is_finite() {
                    let denominator = within.max(nearest);
                    if denominator > 0.0 {
                        total += (nearest - within) / denominator;
                    }
                }
            }
            total / data.len() as f64
        };
        let mut text = format!(
            "k = {k}\niterations = {iterations}\ninertia = {inertia:.6}\nsilhouette = {silhouette:.6}\nassignments = {assignments:?}\n"
        );
        for (index, centroid) in centroids.iter().enumerate() {
            let count = counts[index];
            let center = centroid
                .iter()
                .map(|value| format!("{value:.4}"))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!(
                "Cluster {index}: count = {count}, center = [{center}]\n"
            ));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 方差膨胀因子 App。
pub struct VifApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl VifApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for VifApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for VifApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.vif"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "VIF"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "方差膨胀因子"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| {
                matches!(column.role, ColumnRole::X | ColumnRole::Y) && !column.values.is_empty()
            })
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("VIF requires at least two numeric X/Y columns".into());
        }
        let rows = columns
            .iter()
            .map(|(_, values)| values.len())
            .min()
            .unwrap_or(0);
        let mut data = Vec::new();
        for row in 0..rows {
            let values = columns
                .iter()
                .map(|(_, column)| column[row])
                .collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                data.push(values);
            }
        }
        if data.len() < 3 {
            return Err("VIF requires at least three complete rows".into());
        }
        let means = (0..columns.len())
            .map(|column| data.iter().map(|row| row[column]).sum::<f64>() / data.len() as f64)
            .collect::<Vec<_>>();
        let mut text = String::from("VIF\n");
        for target in 0..columns.len() {
            let predictor_indices = (0..columns.len())
                .filter(|index| *index != target)
                .collect::<Vec<_>>();
            let p = predictor_indices.len();
            let mut ata = vec![vec![0.0_f64; p]; p];
            let mut aty = vec![0.0_f64; p];
            let mut sst = 0.0_f64;
            for row in &data {
                let y = row[target] - means[target];
                sst += y * y;
                for (left, left_index) in predictor_indices.iter().enumerate() {
                    let x_left = row[*left_index] - means[*left_index];
                    aty[left] += x_left * y;
                    for (right, right_index) in predictor_indices.iter().enumerate() {
                        let x_right = row[*right_index] - means[*right_index];
                        ata[left][right] += x_left * x_right;
                    }
                }
            }
            let coefficients = solve_linear(&mut ata, &mut aty);
            let r_squared = if let Some(coefficients) = coefficients {
                let mut sse = 0.0_f64;
                for row in &data {
                    let y = row[target] - means[target];
                    let fitted = predictor_indices
                        .iter()
                        .zip(coefficients.iter())
                        .map(|(index, coefficient)| (row[*index] - means[*index]) * coefficient)
                        .sum::<f64>();
                    sse += (y - fitted).powi(2);
                }
                if sst <= f64::EPSILON {
                    return Err("VIF is undefined for a constant column".into());
                }
                1.0 - sse / sst
            } else {
                1.0
            };
            let vif = if 1.0 - r_squared <= 1e-12 {
                f64::INFINITY
            } else {
                1.0 / (1.0 - r_squared)
            };
            if vif.is_finite() {
                text.push_str(&format!("{}: VIF = {vif:.6}\n", columns[target].0));
            } else {
                text.push_str(&format!("{}: VIF = inf\n", columns[target].0));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Breusch-Pagan 异方差检验 App。
pub struct BreuschPaganApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl BreuschPaganApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
        }
    }
}

impl Default for BreuschPaganApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BreuschPaganApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.breusch-pagan"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Breusch-Pagan"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Breusch-Pagan 异方差检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x_values = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y_values = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x_values
            .iter()
            .zip(y_values.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if pairs.len() < 3 {
            return Err("Breusch-Pagan requires at least three finite pairs".into());
        }
        let n = pairs.len() as f64;
        let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / n;
        let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / n;
        let var_x = pairs.iter().map(|(x, _)| (x - mean_x).powi(2)).sum::<f64>();
        if var_x <= f64::EPSILON {
            return Err("Breusch-Pagan requires varying X values".into());
        }
        let covariance = pairs
            .iter()
            .map(|(x, y)| (x - mean_x) * (y - mean_y))
            .sum::<f64>();
        let slope = covariance / var_x;
        let intercept = mean_y - slope * mean_x;
        let squared_residuals = pairs
            .iter()
            .map(|(x, y)| {
                let residual = y - (intercept + slope * x);
                residual * residual
            })
            .collect::<Vec<_>>();
        let mean_squared = squared_residuals.iter().sum::<f64>() / n;
        let auxiliary_covariance = pairs
            .iter()
            .zip(squared_residuals.iter())
            .map(|((x, _), squared)| (x - mean_x) * (squared - mean_squared))
            .sum::<f64>();
        let auxiliary_slope = auxiliary_covariance / var_x;
        let auxiliary_intercept = mean_squared - auxiliary_slope * mean_x;
        let mut sst = 0.0_f64;
        let mut sse = 0.0_f64;
        for ((x, _), squared) in pairs.iter().zip(squared_residuals.iter()) {
            let fitted = auxiliary_intercept + auxiliary_slope * x;
            sst += (squared - mean_squared).powi(2);
            sse += (squared - fitted).powi(2);
        }
        if sst <= f64::EPSILON {
            return Err("Breusch-Pagan is undefined with constant squared residuals".into());
        }
        let r_squared = 1.0 - sse / sst;
        let lm = n * r_squared;
        let p_value = 2.0 * (1.0 - normal_cdf((lm / 2.0).max(0.0).sqrt()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n:.0}\nslope = {slope:.6}\nintercept = {intercept:.6}\nLM = {lm:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Theil-Sen 稳健回归 App。
pub struct TheilSenApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl TheilSenApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
        }
    }
}

impl Default for TheilSenApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for TheilSenApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.theil-sen"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Theil-Sen"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Theil-Sen 稳健线性回归"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x_values = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y_values = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let points = x_values
            .iter()
            .zip(y_values.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Err("Theil-Sen requires at least two finite points".into());
        }
        let mut slopes = Vec::new();
        for left in 0..points.len() {
            for right in (left + 1)..points.len() {
                let dx = points[right].0 - points[left].0;
                if dx.abs() > f64::EPSILON {
                    slopes.push((points[right].1 - points[left].1) / dx);
                }
            }
        }
        let slope = median_value(slopes).ok_or("Theil-Sen requires distinct X values")?;
        let intercepts = points
            .iter()
            .map(|(x, y)| y - slope * x)
            .collect::<Vec<_>>();
        let intercept = median_value(intercepts).unwrap_or(0.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nslope = {slope:.6}\nintercept = {intercept:.6}",
                points.len()
            ),
        );
        Ok(())
    }
}
