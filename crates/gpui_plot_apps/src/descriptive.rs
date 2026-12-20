//! 描述统计与相关性 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// 描述性统计 App。
pub struct DescriptiveStatisticsApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 列名称。
    pub column: String,
}

impl DescriptiveStatisticsApp {
    /// 创建默认 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for DescriptiveStatisticsApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for DescriptiveStatisticsApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.descriptive-statistics"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Descriptive Statistics"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "计算均值、中位数、标准差和分位数"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let result = stats::describe(values).ok_or_else(|| "no finite data".to_string())?;
        let text = format!(
            "N = {}\nMean = {:.6}\nMedian = {:.6}\nStdDev = {:.6}\nQ1 = {:.6}\nQ3 = {:.6}",
            result.count,
            result.mean,
            result.median,
            result.std_dev,
            stats::quantile(values, 0.25).unwrap_or(f64::NAN),
            stats::quantile(values, 0.75).unwrap_or(f64::NAN),
        );
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Pearson 相关 App。
pub struct CorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl CorrelationApp {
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

impl Default for CorrelationApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CorrelationApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.correlation"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Correlation"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "计算 Pearson 相关系数与协方差"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let r = stats::correlation(x, y).ok_or_else(|| "correlation failed".to_string())?;
        let covariance = stats::covariance(x, y).ok_or_else(|| "covariance failed".to_string())?;
        let text = format!("r = {:.6}\ncovariance = {:.6}", r, covariance);
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Spearman 秩相关 App。
pub struct SpearmanApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl SpearmanApp {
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

impl Default for SpearmanApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SpearmanApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.spearman"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Spearman Correlation"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Spearman 秩相关系数"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x
            .iter()
            .zip(y.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if pairs.len() < 2 {
            return Err("Spearman requires at least two finite pairs".into());
        }
        let left = average_ranks(&pairs.iter().map(|pair| pair.0).collect::<Vec<_>>());
        let right = average_ranks(&pairs.iter().map(|pair| pair.1).collect::<Vec<_>>());
        let rho =
            stats::correlation(&left, &right).ok_or_else(|| "correlation failed".to_string())?;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nrho = {rho:.6}", pairs.len()),
        );
        Ok(())
    }
}

/// Kendall tau-b 秩相关 App。
pub struct KendallTauApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl KendallTauApp {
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

impl Default for KendallTauApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KendallTauApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.kendall-tau"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Kendall Tau"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Kendall tau-b 秩相关"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x
            .iter()
            .zip(y.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if pairs.len() < 2 {
            return Err("Kendall tau requires at least two finite pairs".into());
        }
        let mut concordant = 0_i64;
        let mut discordant = 0_i64;
        let mut ties_x = 0_i64;
        let mut ties_y = 0_i64;
        for left in 0..pairs.len() {
            for right in left + 1..pairs.len() {
                let dx = pairs[right].0 - pairs[left].0;
                let dy = pairs[right].1 - pairs[left].1;
                if dx == 0.0 {
                    ties_x += 1;
                }
                if dy == 0.0 {
                    ties_y += 1;
                }
                if dx != 0.0 && dy != 0.0 {
                    if dx * dy > 0.0 {
                        concordant += 1;
                    } else {
                        discordant += 1;
                    }
                }
            }
        }
        let n0 = (pairs.len() * (pairs.len() - 1)) as f64 / 2.0;
        let denominator = ((n0 - ties_x as f64) * (n0 - ties_y as f64)).sqrt();
        if denominator <= f64::EPSILON {
            return Err("Kendall tau denominator is zero".into());
        }
        let tau = (concordant - discordant) as f64 / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\ntau_b = {tau:.6}", pairs.len()),
        );
        Ok(())
    }
}

/// 偏相关 App。
pub struct PartialCorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
    /// 控制变量列。
    pub control: String,
}

impl PartialCorrelationApp {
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
            control: "Z".into(),
        }
    }
}

impl Default for PartialCorrelationApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PartialCorrelationApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.partial-correlation"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Partial Correlation"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "控制第三变量的偏相关"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let control = table
            .f64(&self.control)
            .ok_or_else(|| format!("column not found: {}", self.control))?;
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        let mut zs = Vec::new();
        for ((x, y), z) in x.iter().zip(y.iter()).zip(control.iter()) {
            if x.is_finite() && y.is_finite() && z.is_finite() {
                xs.push(*x);
                ys.push(*y);
                zs.push(*z);
            }
        }
        if xs.len() < 3 {
            return Err("partial correlation requires at least three finite rows".into());
        }
        let xy = stats::correlation(&xs, &ys).ok_or_else(|| "correlation failed".to_string())?;
        let xz = stats::correlation(&xs, &zs).ok_or_else(|| "correlation failed".to_string())?;
        let yz = stats::correlation(&ys, &zs).ok_or_else(|| "correlation failed".to_string())?;
        let denominator = ((1.0 - xz * xz) * (1.0 - yz * yz)).sqrt();
        if denominator <= f64::EPSILON {
            return Err("partial correlation denominator is zero".into());
        }
        let partial = (xy - xz * yz) / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nr_xy = {xy:.6}\nr_xy.z = {partial:.6}", xs.len()),
        );
        Ok(())
    }
}

/// 多列 Pearson 相关矩阵 App。
pub struct CorrelationMatrixApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CorrelationMatrixApp {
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

impl Default for CorrelationMatrixApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CorrelationMatrixApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.correlation-matrix"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Correlation Matrix"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "多列 Pearson 相关矩阵"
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
            return Err("correlation matrix requires two numeric columns".into());
        }
        let mut text = String::from("correlation matrix\n");
        for (index, (name, _)) in columns.iter().enumerate() {
            text.push_str(&format!("{name}: "));
            for (column_index, (_, values)) in columns.iter().enumerate() {
                let correlation = stats::correlation(&columns[index].1, values)
                    .ok_or_else(|| "correlation failed".to_string())?;
                let separator = if column_index + 1 == columns.len() {
                    "\n"
                } else {
                    ", "
                };
                text.push_str(&format!("{correlation:.4}{separator}"));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 多列协方差矩阵 App。
pub struct CovarianceMatrixApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CovarianceMatrixApp {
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

impl Default for CovarianceMatrixApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CovarianceMatrixApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.covariance-matrix"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Covariance Matrix"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "多列协方差矩阵"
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
            return Err("covariance matrix requires two numeric columns".into());
        }
        let mut text = String::from("covariance matrix\n");
        for (index, (name, _)) in columns.iter().enumerate() {
            text.push_str(&format!("{name}: "));
            for (column_index, (_, values)) in columns.iter().enumerate() {
                let covariance = stats::covariance(&columns[index].1, values)
                    .ok_or_else(|| "covariance failed".to_string())?;
                let separator = if column_index + 1 == columns.len() {
                    "\n"
                } else {
                    ", "
                };
                text.push_str(&format!("{covariance:.4}{separator}"));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 经验 CDF 摘要 App。
pub struct CdfApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl CdfApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for CdfApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CdfApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cdf"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "CDF"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "经验累积分布摘要"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let count = values.iter().filter(|value| value.is_finite()).count();
        let median = stats::quantile(values, 0.5).ok_or("CDF failed")?;
        let p90 = stats::quantile(values, 0.9).ok_or("CDF failed")?;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {count}\nP50 = {median:.6}\nP90 = {p90:.6}"),
        );
        Ok(())
    }
}

/// 箱体统计 App。
pub struct BoxStatsApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl BoxStatsApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for BoxStatsApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BoxStatsApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.box-stats"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Box Statistics"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "计算 Q1 / Median / Q3 / IQR"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let q1 = stats::quantile(values, 0.25).ok_or("box statistics failed")?;
        let median = stats::quantile(values, 0.5).ok_or("box statistics failed")?;
        let q3 = stats::quantile(values, 0.75).ok_or("box statistics failed")?;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "Q1 = {q1:.6}\nMedian = {median:.6}\nQ3 = {q3:.6}\nIQR = {:.6}",
                q3 - q1
            ),
        );
        Ok(())
    }
}

/// 直方图摘要 App。
pub struct HistogramApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 分箱数。
    pub bins: usize,
}

impl HistogramApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            bins: 8,
        }
    }
}

impl Default for HistogramApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for HistogramApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.histogram"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Histogram"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "计算直方图分箱计数"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let bins = self.bins.max(1);
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let min = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let max = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !min.is_finite() || !max.is_finite() {
            return Err("histogram requires finite data".into());
        }
        let span = if max > min { max - min } else { 1.0 };
        let mut counts = vec![0usize; bins];
        for value in finite {
            let index = (((value - min) / span) * bins as f64)
                .floor()
                .clamp(0.0, (bins - 1) as f64) as usize;
            counts[index] += 1;
        }
        let mut text = format!("min = {min:.6}\nmax = {max:.6}\n");
        for (index, count) in counts.iter().enumerate() {
            let start = min + span * index as f64 / bins as f64;
            let end = min + span * (index + 1) as f64 / bins as f64;
            text.push_str(&format!("[{start:.3}, {end:.3}) = {count}\n"));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 偏度 / 峰度 App。
pub struct SkewnessKurtosisApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl SkewnessKurtosisApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for SkewnessKurtosisApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SkewnessKurtosisApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.skewness-kurtosis"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Skewness / Kurtosis"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "计算偏度与峰度"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = values.len();
        if n < 2 {
            return Err("skewness/kurtosis requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / n as f64;
        let std_dev = variance.sqrt();
        if std_dev <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let skewness = values
            .iter()
            .map(|value| ((value - mean) / std_dev).powi(3))
            .sum::<f64>()
            / n as f64;
        let kurtosis = values
            .iter()
            .map(|value| ((value - mean) / std_dev).powi(4))
            .sum::<f64>()
            / n as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nskewness = {skewness:.6}\nexcess kurtosis = {:.6}",
                kurtosis - 3.0
            ),
        );
        Ok(())
    }
}

/// Jarque-Bera 正态性检验 App。
pub struct JarqueBeraApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl JarqueBeraApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for JarqueBeraApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for JarqueBeraApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.jarque-bera"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Jarque-Bera"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Jarque-Bera 正态性检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = values.len();
        if n < 2 {
            return Err("Jarque-Bera requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / n as f64;
        if variance <= 0.0 {
            return Err("variance is zero".into());
        }
        let std_dev = variance.sqrt();
        let skewness = values
            .iter()
            .map(|value| ((value - mean) / std_dev).powi(3))
            .sum::<f64>()
            / n as f64;
        let kurtosis = values
            .iter()
            .map(|value| ((value - mean) / std_dev).powi(4))
            .sum::<f64>()
            / n as f64;
        let excess = kurtosis - 3.0;
        let statistic = n as f64 / 6.0 * (skewness.powi(2) + excess.powi(2) / 4.0);
        let p_value = (-statistic / 2.0).exp();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nskewness = {skewness:.6}\nkurtosis = {kurtosis:.6}\nJB = {statistic:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Durbin-Watson 统计 App。
pub struct DurbinWatsonApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列（通常为残差）。
    pub column: String,
}

impl DurbinWatsonApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for DurbinWatsonApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for DurbinWatsonApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.durbin-watson"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Durbin-Watson"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Durbin-Watson 自相关统计"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if values.len() < 2 {
            return Err("Durbin-Watson requires at least two values".into());
        }
        let numerator = values
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).powi(2))
            .sum::<f64>();
        let denominator = values.iter().map(|value| value.powi(2)).sum::<f64>();
        if denominator <= f64::EPSILON {
            return Err("Durbin-Watson denominator is zero".into());
        }
        let statistic = numerator / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nDW = {statistic:.6}", values.len()),
        );
        Ok(())
    }
}

/// Wald-Wolfowitz 游程检验 App。
pub struct RunsTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl RunsTestApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for RunsTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for RunsTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.runs-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Runs Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Wald-Wolfowitz 游程检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let mut values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if values.len() < 3 {
            return Err("runs test requires at least three values".into());
        }
        let median = if values.len() % 2 == 0 {
            (values[values.len() / 2 - 1] + values[values.len() / 2]) / 2.0
        } else {
            values[values.len() / 2]
        };
        let sequence = values
            .iter()
            .filter(|value| **value != median)
            .map(|value| *value > median)
            .collect::<Vec<_>>();
        if sequence.len() < 2 {
            return Err("runs test requires values on both sides of the median".into());
        }
        let above = sequence.iter().filter(|value| **value).count() as f64;
        let below = sequence.len() as f64 - above;
        let runs = 1 + sequence
            .windows(2)
            .filter(|pair| pair[0] != pair[1])
            .count();
        let total = above + below;
        let mean = 1.0 + 2.0 * above * below / total;
        let variance = 2.0 * above * below * (2.0 * above * below - above - below)
            / (total * total * (total - 1.0));
        let z = if variance > 0.0 {
            (runs as f64 - mean) / variance.sqrt()
        } else {
            0.0
        };
        let p = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nruns = {runs}\nz = {z:.6}\np = {p:.6}",
                sequence.len()
            ),
        );
        Ok(())
    }
}
