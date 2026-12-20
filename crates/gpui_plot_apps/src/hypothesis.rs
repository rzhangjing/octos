//! 假设检验 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// 单样本 Z 检验 App。
pub struct ZTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 假设均值。
    pub mu: f64,
}

impl ZTestApp {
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
            mu: 0.0,
        }
    }
}

impl Default for ZTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ZTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.z-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "One-Sample Z-Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "单样本 Z 检验"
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
            return Err("Z-test requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= 0.0 {
            return Err("variance is zero".into());
        }
        let standard_error = (variance / n as f64).sqrt();
        let z = (mean - self.mu) / standard_error;
        let p = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nmu = {:.6}\nz = {z:.6}\np = {p:.6}",
                self.mu
            ),
        );
        Ok(())
    }
}

/// 均值置信区间 App。
pub struct ConfidenceIntervalApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 置信水平。
    pub confidence: f64,
}

impl ConfidenceIntervalApp {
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
            confidence: 0.95,
        }
    }
}

impl Default for ConfidenceIntervalApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ConfidenceIntervalApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.confidence-interval"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Confidence Interval"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "均值置信区间"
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
            return Err("confidence interval requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance < 0.0 || !variance.is_finite() {
            return Err("invalid variance".into());
        }
        let confidence = self.confidence.clamp(0.5, 0.9999);
        let critical = normal_quantile((1.0 + confidence) / 2.0);
        let margin = critical * (variance / n as f64).sqrt();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nconfidence = {confidence:.4}\nz = {critical:.6}\nlower = {:.6}\nupper = {:.6}",
                mean - margin,
                mean + margin
            ),
        );
        Ok(())
    }
}

/// 卡方拟合优度 App。
pub struct ChiSquareApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 观测值列。
    pub observed: String,
    /// 期望值列。
    pub expected: String,
}

impl ChiSquareApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            observed: "Observed".into(),
            expected: "Expected".into(),
        }
    }
}

impl Default for ChiSquareApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ChiSquareApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.chi-square"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Chi-Square"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "卡方拟合优度检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let observed = table
            .f64(&self.observed)
            .ok_or_else(|| format!("column not found: {}", self.observed))?;
        let expected = table
            .f64(&self.expected)
            .ok_or_else(|| format!("column not found: {}", self.expected))?;
        let mut statistic = 0.0_f64;
        let mut count = 0_usize;
        for (observed, expected) in observed.iter().zip(expected.iter()) {
            if observed.is_finite() && expected.is_finite() && *expected > 0.0 {
                statistic += (observed - expected).powi(2) / expected;
                count += 1;
            }
        }
        if count < 2 {
            return Err("chi-square requires at least two valid pairs".into());
        }
        let degrees = (count - 1) as f64;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {count}\ndf = {:.0}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                degrees
            ),
        );
        Ok(())
    }
}

/// 卡方独立性检验 App。
pub struct ChiSquareIndependenceApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl ChiSquareIndependenceApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for ChiSquareIndependenceApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ChiSquareIndependenceApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.chi-square-independence"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Chi-Square Independence"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "卡方独立性检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        let row_count = row_labels.len();
        let column_count = column_labels.len();
        if row_count < 2 || column_count < 2 {
            return Err("chi-square independence requires at least 2x2 categories".into());
        }
        let mut counts = vec![vec![0.0_f64; column_count]; row_count];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let total = counts.iter().flatten().sum::<f64>();
        let row_totals = counts
            .iter()
            .map(|row| row.iter().sum::<f64>())
            .collect::<Vec<_>>();
        let column_totals = (0..column_count)
            .map(|column| counts.iter().map(|row| row[column]).sum::<f64>())
            .collect::<Vec<_>>();
        let mut statistic = 0.0_f64;
        for row in 0..row_count {
            for column in 0..column_count {
                let expected = row_totals[row] * column_totals[column] / total;
                if expected > 0.0 {
                    statistic += (counts[row][column] - expected).powi(2) / expected;
                }
            }
        }
        let degrees = ((row_count - 1) * (column_count - 1)) as f64;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        let v = (statistic / (total * ((row_count - 1).min(column_count - 1)) as f64))
            .max(0.0)
            .sqrt();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\nrows = {row_count}\ncolumns = {column_count}\ndf = {degrees:.0}\nchi2 = {statistic:.6}\nV = {v:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Friedman 检验 App。
pub struct FriedmanTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl FriedmanTestApp {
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

impl Default for FriedmanTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for FriedmanTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.friedman"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Friedman Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Friedman 秩和检验"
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
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let treatments = columns.len();
        if treatments < 2 {
            return Err("Friedman test requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                blocks.push(values);
            }
        }
        if blocks.len() < 2 {
            return Err("Friedman test requires at least two complete blocks".into());
        }
        let mut rank_sums = vec![0.0_f64; treatments];
        for values in &blocks {
            let mut order = (0..treatments).collect::<Vec<_>>();
            order.sort_by(|left, right| {
                values[*left]
                    .partial_cmp(&values[*right])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut start = 0;
            while start < treatments {
                let mut end = start + 1;
                while end < treatments
                    && (values[order[end]] - values[order[start]]).abs() <= f64::EPSILON
                {
                    end += 1;
                }
                let average_rank = ((start + 1) + end) as f64 / 2.0;
                for index in start..end {
                    rank_sums[order[index]] += average_rank;
                }
                start = end;
            }
        }
        let n = blocks.len() as f64;
        let k = treatments as f64;
        let sum_squares = rank_sums.iter().map(|rank| rank * rank).sum::<f64>();
        let statistic = 12.0 / (n * k * (k + 1.0)) * sum_squares - 3.0 * n * (k + 1.0);
        let degrees = k - 1.0;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nk = {}\ndf = {degrees:.0}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                blocks.len(),
                treatments
            ),
        );
        Ok(())
    }
}

/// Kendall's W 一致性系数 App。
pub struct KendallWApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl KendallWApp {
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

impl Default for KendallWApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KendallWApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.kendall-w"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Kendall's W"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Kendall's W 评分者一致性"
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
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let raters = columns.len();
        if raters < 2 {
            return Err("Kendall's W requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                blocks.push(values);
            }
        }
        if blocks.len() < 2 {
            return Err("Kendall's W requires at least two complete blocks".into());
        }
        let mut rank_sums = vec![0.0_f64; raters];
        for values in &blocks {
            let mut order = (0..raters).collect::<Vec<_>>();
            order.sort_by(|left, right| {
                values[*left]
                    .partial_cmp(&values[*right])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut start = 0;
            while start < raters {
                let mut end = start + 1;
                while end < raters
                    && (values[order[end]] - values[order[start]]).abs() <= f64::EPSILON
                {
                    end += 1;
                }
                let average_rank = ((start + 1) + end) as f64 / 2.0;
                for index in start..end {
                    rank_sums[order[index]] += average_rank;
                }
                start = end;
            }
        }
        let n = blocks.len() as f64;
        let k = raters as f64;
        let mean_rank = n * (k + 1.0) / 2.0;
        let dispersion = rank_sums
            .iter()
            .map(|rank| (rank - mean_rank).powi(2))
            .sum::<f64>();
        let w = 12.0 * dispersion / (n * n * k * (k * k - 1.0));
        let statistic = n * (k - 1.0) * w;
        let degrees = k - 1.0;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nk = {}\ndf = {degrees:.0}\nW = {w:.6}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                blocks.len(),
                raters
            ),
        );
        Ok(())
    }
}

/// Cochran's Q 检验 App。
pub struct CochranQApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CochranQApp {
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

impl Default for CochranQApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CochranQApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cochran-q"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cochran's Q"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Cochran's Q 二元重复测量检验"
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
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let treatments = columns.len();
        if treatments < 2 {
            return Err("Cochran's Q requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                if values.iter().any(|value| {
                    (*value - 0.0).abs() > f64::EPSILON && (*value - 1.0).abs() > f64::EPSILON
                }) {
                    return Err("Cochran's Q requires binary 0/1 values".into());
                }
                blocks.push(values);
            }
        }
        if blocks.len() < 2 {
            return Err("Cochran's Q requires at least two complete blocks".into());
        }
        let mut column_totals = vec![0.0_f64; treatments];
        let mut row_totals = Vec::with_capacity(blocks.len());
        for values in &blocks {
            let row_total = values.iter().sum::<f64>();
            row_totals.push(row_total);
            for (index, value) in values.iter().enumerate() {
                column_totals[index] += *value;
            }
        }
        let k = treatments as f64;
        let column_sum = column_totals.iter().sum::<f64>();
        let column_squares = column_totals.iter().map(|value| value * value).sum::<f64>();
        let row_sum = row_totals.iter().sum::<f64>();
        let row_squares = row_totals.iter().map(|value| value * value).sum::<f64>();
        let denominator = k * row_sum - row_squares;
        if denominator <= f64::EPSILON {
            return Err("Cochran's Q requires variation in row totals".into());
        }
        let q = (k - 1.0) * (k * column_squares - column_sum * column_sum) / denominator;
        let degrees = k - 1.0;
        let p_value = regularized_gamma_q(degrees / 2.0, q / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nk = {}\ndf = {degrees:.0}\nQ = {q:.6}\np = {p_value:.6}",
                blocks.len(),
                treatments
            ),
        );
        Ok(())
    }
}

/// McNemar 配对二元检验 App。
pub struct McNemarApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl McNemarApp {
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

impl Default for McNemarApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for McNemarApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.mcnemar"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "McNemar"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "McNemar 配对二元检验"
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
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .take(2)
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("McNemar requires two Y columns".into());
        }
        let rows = columns[0].len().min(columns[1].len());
        let (mut b, mut c) = (0.0_f64, 0.0_f64);
        for row in 0..rows {
            let x = columns[0][row];
            let y = columns[1][row];
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let is_binary = |value: f64| {
                (value - 0.0).abs() <= f64::EPSILON || (value - 1.0).abs() <= f64::EPSILON
            };
            if !is_binary(x) || !is_binary(y) {
                return Err("McNemar requires binary 0/1 values".into());
            }
            if (x - 1.0).abs() <= f64::EPSILON && y.abs() <= f64::EPSILON {
                b += 1.0;
            } else if x.abs() <= f64::EPSILON && (y - 1.0).abs() <= f64::EPSILON {
                c += 1.0;
            }
        }
        let discordant = b + c;
        if discordant <= f64::EPSILON {
            return Err("McNemar requires at least one discordant pair".into());
        }
        let statistic = (b - c).abs() - 1.0;
        let statistic = statistic * statistic / discordant;
        let p_value = regularized_gamma_q(0.5, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {rows}\nb = {b:.0}\nc = {c:.0}\nchi2 = {statistic:.6}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// 双比例 Z 检验 App。
pub struct TwoProportionZTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl TwoProportionZTestApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for TwoProportionZTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for TwoProportionZTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.two-proportion-z"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Two-Proportion Z-Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "双比例 Z 检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        if row_labels.len() != 2 || column_labels.len() != 2 {
            return Err("two-proportion z-test requires exactly 2x2 categories".into());
        }
        let mut counts = [[0.0_f64; 2]; 2];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let a = counts[0][0];
        let b = counts[0][1];
        let c = counts[1][0];
        let d = counts[1][1];
        let first_n = a + b;
        let second_n = c + d;
        if first_n <= 0.0 || second_n <= 0.0 {
            return Err("two-proportion z-test requires non-empty groups".into());
        }
        let first_p = a / first_n;
        let second_p = c / second_n;
        let pooled = (a + c) / (first_n + second_n);
        let standard_error = (pooled * (1.0 - pooled) * (1.0 / first_n + 1.0 / second_n)).sqrt();
        if standard_error <= f64::EPSILON {
            return Err("two-proportion z-test is undefined with zero variance".into());
        }
        let z = (first_p - second_p) / standard_error;
        let p_value = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "a = {a:.0}\nb = {b:.0}\nc = {c:.0}\nd = {d:.0}\np1 = {first_p:.6}\np2 = {second_p:.6}\nz = {z:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// 风险差 / NNT App。
pub struct RiskDifferenceApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl RiskDifferenceApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for RiskDifferenceApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for RiskDifferenceApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.risk-difference"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Risk Difference"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Risk Difference / NNT"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        if row_labels.len() != 2 || column_labels.len() != 2 {
            return Err("risk difference requires exactly 2x2 categories".into());
        }
        let mut counts = [[0.0_f64; 2]; 2];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let a = counts[0][0];
        let b = counts[0][1];
        let c = counts[1][0];
        let d = counts[1][1];
        let first_n = a + b;
        let second_n = c + d;
        if first_n <= 0.0 || second_n <= 0.0 {
            return Err("risk difference requires non-empty groups".into());
        }
        let first_p = a / first_n;
        let second_p = c / second_n;
        let difference = first_p - second_p;
        let standard_error =
            (first_p * (1.0 - first_p) / first_n + second_p * (1.0 - second_p) / second_n).sqrt();
        let lower = difference - 1.96 * standard_error;
        let upper = difference + 1.96 * standard_error;
        let nnt = if difference.abs() <= f64::EPSILON {
            "inf".to_string()
        } else {
            format!("{:.4}", 1.0 / difference.abs())
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "a = {a:.0}\nb = {b:.0}\nc = {c:.0}\nd = {d:.0}\np1 = {first_p:.6}\np2 = {second_p:.6}\nRD = {difference:.6}\nCI_low = {lower:.6}\nCI_high = {upper:.6}\nNNT = {nnt}"
            ),
        );
        Ok(())
    }
}

/// 二项检验 App。
pub struct BinomialTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 二分类结果列。
    pub column: String,
    /// 零假设比例。
    pub p: f64,
}

impl BinomialTestApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Outcome".into(),
            p: 0.5,
        }
    }
}

impl Default for BinomialTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BinomialTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.binomial-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Binomial Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "精确二项检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        if self.p <= 0.0 || self.p >= 1.0 {
            return Err("binomial test requires 0 < p < 1".into());
        }
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let mut labels = Vec::new();
        for outcome in outcomes {
            if outcome.is_empty() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
        }
        if labels.len() != 2 {
            return Err("binomial test requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let total = outcomes.iter().filter(|value| !value.is_empty()).count();
        let successes = outcomes.iter().filter(|value| *value == positive).count();
        if total == 0 {
            return Err("binomial test requires observations".into());
        }
        let observed_probability = binomial_pmf(total, successes, self.p);
        let mut p_value = 0.0_f64;
        for count in 0..=total {
            let probability = binomial_pmf(total, count, self.p);
            if probability <= observed_probability + 1e-12 {
                p_value += probability;
            }
        }
        let p_value = p_value.clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total}\nsuccesses = {successes}\np0 = {:.6}\np_hat = {:.6}\np = {p_value:.6}",
                self.p,
                successes as f64 / total as f64
            ),
        );
        Ok(())
    }
}

/// 符号检验 App。
pub struct SignTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl SignTestApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            first: "X".into(),
            second: "Y".into(),
        }
    }
}

impl Default for SignTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SignTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.sign-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Sign Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "配对符号检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.first)
            .ok_or_else(|| format!("column not found: {}", self.first))?;
        let second = table
            .f64(&self.second)
            .ok_or_else(|| format!("column not found: {}", self.second))?;
        let mut positive = 0usize;
        let mut negative = 0usize;
        for (left, right) in first.iter().zip(second.iter()) {
            if !left.is_finite() || !right.is_finite() {
                continue;
            }
            if left > right {
                positive += 1;
            } else if left < right {
                negative += 1;
            }
        }
        let n = positive + negative;
        if n == 0 {
            return Err("sign test requires at least one nonzero difference".into());
        }
        let observed = binomial_pmf(n, positive, 0.5);
        let mut p_value = 0.0_f64;
        for count in 0..=n {
            let probability = binomial_pmf(n, count, 0.5);
            if probability <= observed + 1e-12 {
                p_value += probability;
            }
        }
        let p_value = p_value.clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {n}\npositive = {positive}\nnegative = {negative}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// 点二列相关 App。
pub struct PointBiserialApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 二分类分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl PointBiserialApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
        }
    }
}

impl Default for PointBiserialApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PointBiserialApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.point-biserial"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Point-Biserial"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "点二列相关"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (label, value) in groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
        {
            if label.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(label) {
                labels.push(label.clone());
            }
            pairs.push((label.clone(), *value));
        }
        if labels.len() != 2 {
            return Err("point-biserial correlation requires exactly two groups".into());
        }
        labels.sort();
        let first = pairs
            .iter()
            .filter(|(label, _)| label == &labels[0])
            .map(|(_, value)| *value)
            .collect::<Vec<_>>();
        let second = pairs
            .iter()
            .filter(|(label, _)| label == &labels[1])
            .map(|(_, value)| *value)
            .collect::<Vec<_>>();
        if first.is_empty() || second.is_empty() {
            return Err("point-biserial correlation requires both groups".into());
        }
        let n = (first.len() + second.len()) as f64;
        let mean_first = first.iter().sum::<f64>() / first.len() as f64;
        let mean_second = second.iter().sum::<f64>() / second.len() as f64;
        let overall_mean = (first.iter().sum::<f64>() + second.iter().sum::<f64>()) / n;
        let variance = first
            .iter()
            .chain(second.iter())
            .map(|value| (value - overall_mean).powi(2))
            .sum::<f64>()
            / n;
        if variance <= f64::EPSILON {
            return Err("point-biserial correlation is undefined with zero variance".into());
        }
        let r = (mean_second - mean_first) / variance.sqrt()
            * (first.len() as f64 * second.len() as f64).sqrt()
            / n;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n:.0}\nn_{} = {}\nn_{} = {}\nmean_{} = {mean_first:.6}\nmean_{} = {mean_second:.6}\nr = {r:.6}",
                labels[0],
                first.len(),
                labels[1],
                second.len(),
                labels[0],
                labels[1]
            ),
        );
        Ok(())
    }
}

/// Cochran-Armitage 趋势检验 App。
pub struct CochranArmitageApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 二分类结果列。
    pub outcome: String,
}

impl CochranArmitageApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            outcome: "Outcome".into(),
        }
    }
}

impl Default for CochranArmitageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CochranArmitageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cochran-armitage"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cochran-Armitage"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Cochran-Armitage 趋势检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let length = groups.len().min(outcomes.len());
        let mut group_labels: Vec<String> = Vec::new();
        let mut outcome_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let group = &groups[index];
            let outcome = &outcomes[index];
            if group.is_empty() || outcome.is_empty() {
                continue;
            }
            if !group_labels.contains(group) {
                group_labels.push(group.clone());
            }
            if !outcome_labels.contains(outcome) {
                outcome_labels.push(outcome.clone());
            }
        }
        if group_labels.len() < 2 || outcome_labels.len() != 2 {
            return Err(
                "Cochran-Armitage requires at least two groups and exactly two outcomes".into(),
            );
        }
        group_labels.sort();
        outcome_labels.sort();
        let positive = &outcome_labels[1];
        let mut totals = vec![0.0_f64; group_labels.len()];
        let mut positives = vec![0.0_f64; group_labels.len()];
        for index in 0..length {
            let group = &groups[index];
            let outcome = &outcomes[index];
            if group.is_empty() || outcome.is_empty() {
                continue;
            }
            let group_index = group_labels
                .iter()
                .position(|value| value == group)
                .unwrap();
            totals[group_index] += 1.0;
            if outcome == positive {
                positives[group_index] += 1.0;
            }
        }
        let total_n = totals.iter().sum::<f64>();
        let total_positive = positives.iter().sum::<f64>();
        if total_n <= 0.0 || total_positive <= 0.0 || total_positive >= total_n {
            return Err("Cochran-Armitage requires both outcome classes".into());
        }
        let proportion = total_positive / total_n;
        let mut numerator = 0.0_f64;
        let mut score_sum = 0.0_f64;
        let mut weighted_score_sum = 0.0_f64;
        let mut weighted_score_square_sum = 0.0_f64;
        for (index, total) in totals.iter().enumerate() {
            let score = (index + 1) as f64;
            numerator += (positives[index] - total * proportion) * score;
            score_sum += total * score;
            weighted_score_sum += total * score;
            weighted_score_square_sum += total * score * score;
        }
        let variance = proportion
            * (1.0 - proportion)
            * (weighted_score_square_sum - score_sum * weighted_score_sum / total_n);
        if variance <= f64::EPSILON {
            return Err("Cochran-Armitage is undefined with zero variance".into());
        }
        let z = numerator / variance.sqrt();
        let p_value = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\npositive = {positive}\nz = {z:.6}\np = {p_value:.6}",
                group_labels.len()
            ),
        );
        Ok(())
    }
}

/// Mood 中位数检验 App。
pub struct MoodMedianApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl MoodMedianApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
        }
    }
}

impl Default for MoodMedianApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for MoodMedianApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.mood-median"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Mood's Median"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Mood 中位数检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (label, value) in groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
        {
            if label.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(label) {
                labels.push(label.clone());
            }
            pairs.push((label.clone(), *value));
        }
        if labels.len() < 2 {
            return Err("Mood median test requires at least two groups".into());
        }
        let median = median_value(pairs.iter().map(|(_, value)| *value).collect())
            .ok_or("Mood median test requires values")?;
        let mut above = vec![0.0_f64; labels.len()];
        let mut not_above = vec![0.0_f64; labels.len()];
        for (label, value) in &pairs {
            let index = labels
                .iter()
                .position(|candidate| candidate == label)
                .unwrap();
            if *value > median {
                above[index] += 1.0;
            } else {
                not_above[index] += 1.0;
            }
        }
        let total_above = above.iter().sum::<f64>();
        let total_not_above = not_above.iter().sum::<f64>();
        let total = total_above + total_not_above;
        if total_above <= 0.0 || total_not_above <= 0.0 {
            return Err("Mood median test requires values above and below the median".into());
        }
        let mut statistic = 0.0_f64;
        for index in 0..labels.len() {
            let group_total = above[index] + not_above[index];
            let expected_above = group_total * total_above / total;
            let expected_not_above = group_total * total_not_above / total;
            if expected_above <= f64::EPSILON || expected_not_above <= f64::EPSILON {
                continue;
            }
            statistic += (above[index] - expected_above).powi(2) / expected_above;
            statistic += (not_above[index] - expected_not_above).powi(2) / expected_not_above;
        }
        let degrees = (labels.len() - 1) as f64;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nmedian = {median:.6}\nchi2 = {statistic:.6}\ndf = {degrees:.0}\np = {p_value:.6}",
                labels.len()
            ),
        );
        Ok(())
    }
}

/// Kuiper 正态性检验 App。
pub struct KuiperApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl KuiperApp {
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

impl Default for KuiperApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KuiperApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.kuiper"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Kuiper"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Kuiper 正态性检验"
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
        let n = values.len();
        if n < 3 {
            return Err("Kuiper requires at least three values".into());
        }
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= f64::EPSILON {
            return Err("Kuiper requires nonzero variance".into());
        }
        let standard_deviation = variance.sqrt();
        let mut d_plus = 0.0_f64;
        let mut d_minus = 0.0_f64;
        for (index, value) in values.iter().enumerate() {
            let cdf = normal_cdf((value - mean) / standard_deviation);
            let position = (index + 1) as f64 / n as f64;
            d_plus = d_plus.max(position - cdf);
            d_minus = d_minus.max(cdf - index as f64 / n as f64);
        }
        let statistic = d_plus + d_minus;
        let lambda = statistic * ((n as f64).sqrt() + 0.155 + 0.24 / (n as f64).sqrt());
        let mut p_value = 0.0_f64;
        for index in 1..=100 {
            let j = index as f64;
            let term =
                (4.0 * j * j * lambda * lambda - 1.0) * (-2.0 * j * j * lambda * lambda).exp();
            p_value += term;
            if term.abs() < 1e-15 {
                break;
            }
        }
        p_value = (2.0 * p_value).clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nD_plus = {d_plus:.6}\nD_minus = {d_minus:.6}\nV = {statistic:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Grubbs 离群值检验 App。
pub struct GrubbsTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数值列。
    pub column: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl GrubbsTestApp {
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
            alpha: 0.05,
        }
    }
}

impl Default for GrubbsTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for GrubbsTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.grubbs-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Grubbs' Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Grubbs 离群值检验"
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
        if n < 3 {
            return Err("Grubbs' test requires at least three values".into());
        }
        if !(self.alpha > 0.0 && self.alpha < 1.0) {
            return Err("Grubbs' test requires alpha in (0, 1)".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= f64::EPSILON {
            return Err("Grubbs' test is undefined with zero variance".into());
        }
        let deviation = variance.sqrt();
        let (index, maximum) = values
            .iter()
            .enumerate()
            .map(|(index, value)| (index, (value - mean).abs()))
            .max_by(|left, right| {
                left.1
                    .partial_cmp(&right.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or((0, 0.0));
        let statistic = maximum / deviation;
        let degrees = (n - 2) as f64;
        let critical_t = student_t_quantile(1.0 - self.alpha / (2.0 * n as f64), degrees);
        let critical = ((n - 1) as f64 / (n as f64).sqrt())
            * (critical_t * critical_t / (degrees + critical_t * critical_t)).sqrt();
        let significant = statistic > critical;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nstd_dev = {deviation:.6}\noutlier_index = {index}\nG = {statistic:.6}\nG_critical = {critical:.6}\nsignificant = {significant}"
            ),
        );
        Ok(())
    }
}

/// Dunn 事后多重比较 App。
pub struct DunnTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl DunnTestApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
            alpha: 0.05,
        }
    }
}

impl Default for DunnTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for DunnTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.dunn-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Dunn's Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Dunn 事后多重比较"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let observations = groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
            .filter(|(label, value)| !label.is_empty() && value.is_finite())
            .map(|(label, value)| (label.clone(), *value))
            .collect::<Vec<_>>();
        let n = observations.len();
        if n < 2 {
            return Err("Dunn's test requires at least two observations".into());
        }
        let mut labels = Vec::new();
        for (label, _) in &observations {
            if !labels.contains(label) {
                labels.push(label.clone());
            }
        }
        labels.sort();
        if labels.len() < 2 {
            return Err("Dunn's test requires at least two groups".into());
        }
        let mut order = observations.iter().enumerate().collect::<Vec<_>>();
        order.sort_by(|left, right| {
            left.1
                .1
                .partial_cmp(&right.1.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut ranks = vec![0.0_f64; n];
        let mut tie_sum = 0.0_f64;
        let mut index = 0;
        while index < n {
            let mut end = index + 1;
            while end < n && (order[end].1.1 - order[index].1.1).abs() < 1e-12 {
                end += 1;
            }
            let average = (index + 1 + end) as f64 * 0.5;
            for position in index..end {
                ranks[order[position].0] = average;
            }
            let tied = (end - index) as f64;
            if tied > 1.0 {
                tie_sum += tied * tied * tied - tied;
            }
            index = end;
        }
        let variance_factor =
            n as f64 * (n as f64 + 1.0) / 12.0 - tie_sum / (12.0 * (n - 1) as f64);
        if variance_factor <= f64::EPSILON {
            return Err("Dunn's test is undefined with zero rank variance".into());
        }
        let mut counts = vec![0usize; labels.len()];
        let mut means = vec![0.0_f64; labels.len()];
        for (index, (label, _)) in observations.iter().enumerate() {
            let group_index = labels
                .iter()
                .position(|candidate| candidate == label)
                .unwrap_or(0);
            counts[group_index] += 1;
            means[group_index] += ranks[index];
        }
        for (mean, count) in means.iter_mut().zip(counts.iter()) {
            *mean /= *count as f64;
        }
        let pair_count = labels.len() * (labels.len() - 1) / 2;
        let mut text = format!(
            "n = {n}\ngroups = {}\nalpha = {:.2}\n",
            labels.len(),
            self.alpha
        );
        for ((label, mean), count) in labels.iter().zip(means.iter()).zip(counts.iter()) {
            text.push_str(&format!("{label}: n = {count}, mean_rank = {mean:.6}\n"));
        }
        for left in 0..labels.len() {
            for right in left + 1..labels.len() {
                let difference = means[left] - means[right];
                let denominator = (variance_factor
                    * (1.0 / counts[left] as f64 + 1.0 / counts[right] as f64))
                    .sqrt();
                if denominator <= f64::EPSILON {
                    continue;
                }
                let z = difference / denominator;
                let p = (2.0 * (1.0 - normal_cdf(z.abs())) * pair_count as f64).min(1.0);
                text.push_str(&format!(
                    "{} vs {}: z = {z:.6}, p = {p:.6}, significant = {}\n",
                    labels[left],
                    labels[right],
                    p < self.alpha
                ));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Anderson-Darling 正态性检验 App。
pub struct AndersonDarlingApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl AndersonDarlingApp {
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

impl Default for AndersonDarlingApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for AndersonDarlingApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.anderson-darling"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Anderson-Darling"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Anderson-Darling 正态性检验"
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
        let n = values.len();
        if n < 3 {
            return Err("Anderson-Darling requires at least three values".into());
        }
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= f64::EPSILON {
            return Err("Anderson-Darling requires nonzero variance".into());
        }
        let standard_deviation = variance.sqrt();
        let mut sum = 0.0_f64;
        for index in 0..n {
            let lower =
                normal_cdf((values[index] - mean) / standard_deviation).clamp(1e-15, 1.0 - 1e-15);
            let upper = normal_cdf((values[n - 1 - index] - mean) / standard_deviation)
                .clamp(1e-15, 1.0 - 1e-15);
            let coefficient = (2 * (index + 1) - 1) as f64;
            sum += coefficient * (lower.ln() + (1.0 - upper).ln());
        }
        let statistic = -(n as f64) - sum / n as f64;
        let adjusted = statistic * (1.0 + 0.75 / n as f64 + 2.25 / (n * n) as f64);
        let p_value = if adjusted >= 0.6 {
            (1.2937 - 5.709 * adjusted + 0.0186 * adjusted * adjusted).exp()
        } else if adjusted > 0.34 {
            (0.9177 - 4.279 * adjusted - 1.38 * adjusted * adjusted).exp()
        } else if adjusted > 0.2 {
            1.0 - (-8.318 + 42.796 * adjusted - 59.938 * adjusted * adjusted).exp()
        } else {
            1.0 - (-13.436 + 101.14 * adjusted - 223.73 * adjusted * adjusted).exp()
        }
        .clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nsd = {standard_deviation:.6}\nA2 = {statistic:.6}\nA2_adj = {adjusted:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Pettitt 变点检验 App。
pub struct PettittApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl PettittApp {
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

impl Default for PettittApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PettittApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.pettitt"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Pettitt"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Pettitt 非参数变点检验"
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
        if n < 3 {
            return Err("Pettitt requires at least three values".into());
        }
        let mut best_index = 0usize;
        let mut best_statistic = 0.0_f64;
        for split in 1..n {
            let mut statistic = 0.0_f64;
            for left in 0..split {
                for right in split..n {
                    let difference = values[right] - values[left];
                    if difference > 0.0 {
                        statistic += 1.0;
                    } else if difference < 0.0 {
                        statistic -= 1.0;
                    }
                }
            }
            if statistic.abs() > best_statistic {
                best_statistic = statistic.abs();
                best_index = split;
            }
        }
        let n = n as f64;
        let p_value = (2.0 * (-6.0 * best_statistic * best_statistic / (n * n * n + n * n)).exp())
            .clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n:.0}\nchange_index = {best_index}\nK = {best_statistic:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// 两样本 Kolmogorov-Smirnov 检验 App。
pub struct KsTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一组列。
    pub x: String,
    /// 第二组列。
    pub y: String,
}

impl KsTestApp {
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

impl Default for KsTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KsTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.ks-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Two-Sample K-S"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "两样本 Kolmogorov-Smirnov 检验"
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
        let mut x = x
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let mut y = y
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if x.len() < 2 || y.len() < 2 {
            return Err("K-S test requires at least two values per sample".into());
        }
        x.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        y.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n1 = x.len();
        let n2 = y.len();
        let mut i = 0;
        let mut j = 0;
        let mut distance = 0.0_f64;
        while i < n1 || j < n2 {
            let next = if i < n1 && (j >= n2 || x[i] < y[j]) {
                x[i]
            } else {
                y[j]
            };
            while i < n1 && x[i] <= next {
                i += 1;
            }
            while j < n2 && y[j] <= next {
                j += 1;
            }
            distance = distance.max((i as f64 / n1 as f64 - j as f64 / n2 as f64).abs());
        }
        let effective = (n1 * n2) as f64 / (n1 + n2) as f64;
        let lambda = (effective.sqrt() + 0.12 + 0.11 / effective.sqrt()) * distance;
        let mut sum = 0.0;
        for index in 1..=100 {
            let term = (-2.0 * (index as f64).powi(2) * lambda * lambda).exp();
            if index % 2 == 1 {
                sum += term;
            } else {
                sum -= term;
            }
            if term < 1e-15 {
                break;
            }
        }
        let p_value = (2.0 * sum).clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!("n1 = {n1}\nn2 = {n2}\nD = {distance:.6}\np = {p_value:.6}"),
        );
        Ok(())
    }
}
