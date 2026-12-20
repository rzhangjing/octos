//! 回归分析 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// 线性拟合 App。
pub struct LinearFitApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}
impl LinearFitApp {
    /// 创建默认 App。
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

impl Default for LinearFitApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for LinearFitApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.linear-fit"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Linear Fit"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "最小二乘线性拟合 y = slope * x + intercept"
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
        let fit = fit::linear(x, y).ok_or_else(|| "linear fit failed".to_string())?;
        let text = format!(
            "y = {:.6} * x + {:.6}\nR² = {:.6}",
            fit.slope, fit.intercept, fit.r_squared
        );
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 多元线性回归 App。
pub struct MultipleRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 因变量列；其余数值列作为自变量。
    pub y: String,
}

impl MultipleRegressionApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            y: "Y".into(),
        }
    }
}

impl Default for MultipleRegressionApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for MultipleRegressionApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.multiple-regression"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Multiple Regression"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "多元线性最小二乘回归"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let predictors = table
            .columns
            .iter()
            .filter(|column| column.name != self.y)
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if predictors.is_empty() {
            return Err("multiple regression requires at least one predictor".into());
        }
        let mut rows = Vec::new();
        for index in 0..y.len() {
            if !y[index].is_finite() {
                continue;
            }
            let mut xs = Vec::with_capacity(predictors.len());
            let mut valid = true;
            for (_, values) in &predictors {
                match values.get(index) {
                    Some(value) if value.is_finite() => xs.push(*value),
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if valid {
                rows.push((xs, y[index]));
            }
        }
        let p = predictors.len() + 1;
        if rows.len() < p {
            return Err("multiple regression requires more rows than predictors".into());
        }
        let mut ata = vec![vec![0.0_f64; p]; p];
        let mut aty = vec![0.0_f64; p];
        for (xs, value) in &rows {
            let mut row = Vec::with_capacity(p);
            row.push(1.0);
            row.extend_from_slice(xs);
            for left in 0..p {
                aty[left] += row[left] * value;
                for right in 0..p {
                    ata[left][right] += row[left] * row[right];
                }
            }
        }
        let coefficients =
            solve_linear(&mut ata, &mut aty).ok_or_else(|| "singular design matrix".to_string())?;
        let mean = rows.iter().map(|row| row.1).sum::<f64>() / rows.len() as f64;
        let total = rows.iter().map(|row| (row.1 - mean).powi(2)).sum::<f64>();
        let residual = rows
            .iter()
            .map(|(xs, value)| {
                let predicted = coefficients[0]
                    + xs.iter()
                        .zip(coefficients.iter().skip(1))
                        .map(|(x, coefficient)| x * coefficient)
                        .sum::<f64>();
                (value - predicted).powi(2)
            })
            .sum::<f64>();
        let r_squared = if total > 0.0 {
            1.0 - residual / total
        } else {
            1.0
        };
        let mut text = format!("n = {}\nintercept = {:.6}\n", rows.len(), coefficients[0]);
        for ((name, _), coefficient) in predictors.iter().zip(coefficients.iter().skip(1)) {
            text.push_str(&format!("{name} = {coefficient:.6}\n"));
        }
        text.push_str(&format!("R² = {r_squared:.6}"));
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 逻辑回归 App（单数值预测变量）。
pub struct LogisticRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 预测变量列。
    pub x: String,
    /// 二分类结果列。
    pub outcome: String,
}

impl LogisticRegressionApp {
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
            outcome: "Outcome".into(),
        }
    }
}

impl Default for LogisticRegressionApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for LogisticRegressionApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.logistic-regression"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Logistic Regression"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "逻辑回归（单数值预测变量）"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let predictor = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let mut labels = Vec::new();
        let mut observations = Vec::new();
        for (outcome, value) in outcomes
            .iter()
            .zip(predictor.iter())
            .take(outcomes.len().min(predictor.len()))
        {
            if outcome.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
            observations.push((*value, outcome.clone()));
        }
        if labels.len() != 2 {
            return Err("Logistic regression requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let positive_count = observations
            .iter()
            .filter(|(_, label)| label == positive)
            .count();
        let negative_count = observations.len() - positive_count;
        if positive_count == 0 || negative_count == 0 {
            return Err("Logistic regression requires both outcome classes".into());
        }
        let mut intercept = ((positive_count as f64 + 0.5) / (negative_count as f64 + 0.5)).ln();
        let mut slope = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let mut gradient_intercept = 0.0_f64;
            let mut gradient_slope = 0.0_f64;
            let mut hessian_intercept = 0.0_f64;
            let mut hessian_cross = 0.0_f64;
            let mut hessian_slope = 0.0_f64;
            for (value, label) in &observations {
                let target = if label == positive { 1.0 } else { 0.0 };
                let linear = (intercept + slope * value).clamp(-30.0, 30.0);
                let probability = 1.0 / (1.0 + (-linear).exp());
                let residual = target - probability;
                let weight = probability * (1.0 - probability);
                gradient_intercept += residual;
                gradient_slope += value * residual;
                hessian_intercept += weight;
                hessian_cross += value * weight;
                hessian_slope += value * value * weight;
            }
            let determinant = hessian_intercept * hessian_slope - hessian_cross * hessian_cross;
            if determinant.abs() <= 1e-12 {
                break;
            }
            let delta_intercept =
                (hessian_slope * gradient_intercept - hessian_cross * gradient_slope) / determinant;
            let delta_slope = (hessian_intercept * gradient_slope
                - hessian_cross * gradient_intercept)
                / determinant;
            intercept -= delta_intercept;
            slope -= delta_slope;
            if delta_intercept.abs().max(delta_slope.abs()) <= 1e-8 {
                converged = true;
                break;
            }
        }
        let mut log_likelihood = 0.0_f64;
        for (value, label) in &observations {
            let target = if label == positive { 1.0 } else { 0.0 };
            let linear = (intercept + slope * value).clamp(-30.0, 30.0);
            let probability = (1.0 / (1.0 + (-linear).exp())).clamp(1e-12, 1.0 - 1e-12);
            log_likelihood += target * probability.ln() + (1.0 - target) * (1.0 - probability).ln();
        }
        let baseline_probability = positive_count as f64 / observations.len() as f64;
        let null_log_likelihood = positive_count as f64 * baseline_probability.ln()
            + negative_count as f64 * (1.0 - baseline_probability).ln();
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 4.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "positive = {positive}\nn = {}\nn_positive = {positive_count}\nn_negative = {negative_count}\niterations = {iterations}\nconverged = {converged}\nintercept = {intercept:.6}\nslope = {slope:.6}\nOR = {:.6}\nlog_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nAIC = {aic:.6}",
                observations.len(),
                slope.exp()
            ),
        );
        Ok(())
    }
}

/// Poisson 回归 App（单数值预测变量、log 链接）。
pub struct PoissonRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 预测变量列。
    pub x: String,
    /// 计数结果列。
    pub count: String,
}

impl PoissonRegressionApp {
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
            count: "Y".into(),
        }
    }
}

impl Default for PoissonRegressionApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PoissonRegressionApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.poisson-regression"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Poisson Regression"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Poisson 回归（单数值预测变量）"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let predictor = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let counts = table
            .f64(&self.count)
            .ok_or_else(|| format!("column not found: {}", self.count))?;
        let observations = predictor
            .iter()
            .zip(counts.iter())
            .take(predictor.len().min(counts.len()))
            .filter(|(value, count)| value.is_finite() && count.is_finite() && **count >= 0.0)
            .map(|(value, count)| (*value, *count))
            .collect::<Vec<_>>();
        if observations.len() < 2 {
            return Err("Poisson regression requires at least two observations".into());
        }
        let mean =
            observations.iter().map(|(_, count)| *count).sum::<f64>() / observations.len() as f64;
        if mean <= 0.0 {
            return Err("Poisson regression requires positive counts".into());
        }
        let mut intercept = mean.ln();
        let mut slope = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let mut gradient_intercept = 0.0_f64;
            let mut gradient_slope = 0.0_f64;
            let mut hessian_intercept = 0.0_f64;
            let mut hessian_cross = 0.0_f64;
            let mut hessian_slope = 0.0_f64;
            for (value, count) in &observations {
                let linear = (intercept + slope * value).clamp(-30.0, 30.0);
                let mean_value = linear.exp();
                let residual = count - mean_value;
                gradient_intercept += residual;
                gradient_slope += value * residual;
                hessian_intercept += mean_value;
                hessian_cross += value * mean_value;
                hessian_slope += value * value * mean_value;
            }
            let determinant = hessian_intercept * hessian_slope - hessian_cross * hessian_cross;
            if determinant.abs() <= 1e-12 {
                break;
            }
            let delta_intercept =
                (hessian_slope * gradient_intercept - hessian_cross * gradient_slope) / determinant;
            let delta_slope = (hessian_intercept * gradient_slope
                - hessian_cross * gradient_intercept)
                / determinant;
            intercept -= delta_intercept;
            slope -= delta_slope;
            if delta_intercept.abs().max(delta_slope.abs()) <= 1e-8 {
                converged = true;
                break;
            }
        }
        let mut log_likelihood = 0.0_f64;
        for (value, count) in &observations {
            let linear = (intercept + slope * value).clamp(-30.0, 30.0);
            let mean_value = linear.exp();
            log_likelihood += count * mean_value.ln() - mean_value - ln_gamma(count + 1.0);
        }
        let mean_count =
            observations.iter().map(|(_, count)| *count).sum::<f64>() / observations.len() as f64;
        let null_log_likelihood = observations
            .iter()
            .map(|(_, count)| count * mean_count.ln() - mean_count - ln_gamma(count + 1.0))
            .sum::<f64>();
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 4.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\niterations = {iterations}\nconverged = {converged}\nintercept = {intercept:.6}\nslope = {slope:.6}\nIRR = {:.6}\nlog_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nAIC = {aic:.6}",
                observations.len(),
                slope.exp()
            ),
        );
        Ok(())
    }
}

/// Probit 回归 App（单数值预测变量）。
pub struct ProbitRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 预测变量列。
    pub x: String,
    /// 二分类结果列。
    pub outcome: String,
}

impl ProbitRegressionApp {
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
            outcome: "Outcome".into(),
        }
    }
}

impl Default for ProbitRegressionApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ProbitRegressionApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.probit-regression"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Probit Regression"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Probit 回归（单数值预测变量）"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let predictor = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let mut labels = Vec::new();
        let mut observations = Vec::new();
        for (outcome, value) in outcomes
            .iter()
            .zip(predictor.iter())
            .take(outcomes.len().min(predictor.len()))
        {
            if outcome.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
            observations.push((*value, outcome.clone()));
        }
        if labels.len() != 2 {
            return Err("Probit regression requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let positive_count = observations
            .iter()
            .filter(|(_, label)| label == positive)
            .count();
        let negative_count = observations.len() - positive_count;
        if positive_count == 0 || negative_count == 0 {
            return Err("Probit regression requires both outcome classes".into());
        }
        let mut intercept = 0.0_f64;
        let mut slope = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let mut a00 = 0.0_f64;
            let mut a01 = 0.0_f64;
            let mut a11 = 0.0_f64;
            let mut rhs0 = 0.0_f64;
            let mut rhs1 = 0.0_f64;
            for (value, label) in &observations {
                let target = if label == positive { 1.0 } else { 0.0 };
                let linear = (intercept + slope * value).clamp(-8.0, 8.0);
                let probability = normal_cdf(linear).clamp(1e-12, 1.0 - 1e-12);
                let density = (-0.5 * linear * linear).exp() / (2.0 * std::f64::consts::PI).sqrt();
                let weight = density * density / (probability * (1.0 - probability));
                let working = linear + (target - probability) / density;
                a00 += weight;
                a01 += value * weight;
                a11 += value * value * weight;
                rhs0 += weight * working;
                rhs1 += value * weight * working;
            }
            let determinant = a00 * a11 - a01 * a01;
            if determinant.abs() <= 1e-12 {
                break;
            }
            let new_intercept = (a11 * rhs0 - a01 * rhs1) / determinant;
            let new_slope = (a00 * rhs1 - a01 * rhs0) / determinant;
            let delta = (new_intercept - intercept)
                .abs()
                .max((new_slope - slope).abs());
            intercept = new_intercept;
            slope = new_slope;
            if delta <= 1e-8 {
                converged = true;
                break;
            }
        }
        let intercept = if intercept.abs() < 5e-7 {
            0.0
        } else {
            intercept
        };
        let slope = if slope.abs() < 5e-7 { 0.0 } else { slope };
        let mut log_likelihood = 0.0_f64;
        for (value, label) in &observations {
            let target = if label == positive { 1.0 } else { 0.0 };
            let linear = (intercept + slope * value).clamp(-8.0, 8.0);
            let probability = normal_cdf(linear).clamp(1e-12, 1.0 - 1e-12);
            log_likelihood += target * probability.ln() + (1.0 - target) * (1.0 - probability).ln();
        }
        let baseline_probability = positive_count as f64 / observations.len() as f64;
        let null_log_likelihood = positive_count as f64 * baseline_probability.ln()
            + negative_count as f64 * (1.0 - baseline_probability).ln();
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 4.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "positive = {positive}\nn = {}\nn_positive = {positive_count}\nn_negative = {negative_count}\niterations = {iterations}\nconverged = {converged}\nintercept = {intercept:.6}\nslope = {slope:.6}\nOR = {:.6}\nlog_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nAIC = {aic:.6}",
                observations.len(),
                slope.exp()
            ),
        );
        Ok(())
    }
}
