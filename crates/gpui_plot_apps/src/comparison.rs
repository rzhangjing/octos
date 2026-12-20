//! 组间比较与分布检验 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// Shapiro-Wilk 正态性检验 App。
pub struct ShapiroWilkApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数值列。
    pub column: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl ShapiroWilkApp {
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

impl Default for ShapiroWilkApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ShapiroWilkApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.shapiro-wilk"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Shapiro-Wilk"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Shapiro-Wilk 正态性检验"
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
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        if n < 3 || n > 5000 {
            return Err("Shapiro-Wilk requires 3 to 5000 values".into());
        }
        let range = values[n - 1] - values[0];
        if range <= f64::EPSILON {
            return Err("Shapiro-Wilk is undefined for constant data".into());
        }
        let scaled = values.iter().map(|value| value / range).collect::<Vec<_>>();
        let mean = scaled.iter().sum::<f64>() / n as f64;
        let centered = scaled.iter().map(|value| value - mean).collect::<Vec<_>>();
        let weights = shapiro_wilk_weights(n);
        let sum_a2 = weights.iter().map(|value| value * value).sum::<f64>();
        let sum_x2 = centered.iter().map(|value| value * value).sum::<f64>();
        let cross = weights
            .iter()
            .zip(centered.iter())
            .map(|(a, x)| a * x)
            .sum::<f64>();
        if sum_x2 <= f64::EPSILON {
            return Err("Shapiro-Wilk is undefined for zero variance".into());
        }
        let product = (sum_a2 * sum_x2).sqrt();
        let w1 = (((product - cross) * (product + cross)) / (sum_a2 * sum_x2)).max(0.0);
        let w = (1.0 - w1).clamp(0.0, 1.0);
        let p_value = if n == 3 {
            (6.0 / std::f64::consts::PI * (w.sqrt().asin() - std::f64::consts::PI / 3.0))
                .clamp(0.0, 1.0)
        } else if w1 <= 0.0 {
            1.0
        } else if n <= 11 {
            let gma = polyval(&[0.459, -2.273], n as f64);
            let mu = polyval(&[-6.714e-4, 0.025054, -0.39978, 0.544], n as f64);
            let sigma = polyval(&[-0.0020322, 0.062767, -0.77857, 1.3822], n as f64).exp();
            let z = (-(gma - w1.ln()).ln() - mu) / sigma;
            1.0 - normal_cdf(z)
        } else {
            let u = (n as f64).ln();
            let mu = polyval(&[0.0038915, -0.083751, -0.31082, -1.5861], u);
            let sigma = polyval(&[0.0030302, -0.082676, -0.4803], u).exp();
            let z = (w1.ln() - mu) / sigma;
            1.0 - normal_cdf(z)
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nW = {w:.6}\np = {p_value:.6}\nalpha = {:.2}\nsignificant = {}",
                self.alpha,
                p_value < self.alpha
            ),
        );
        Ok(())
    }
}

/// Shapiro-Francia 正态性检验 App。
pub struct ShapiroFranciaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数值列。
    pub column: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl ShapiroFranciaApp {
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

impl Default for ShapiroFranciaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ShapiroFranciaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.shapiro-francia"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Shapiro-Francia"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Shapiro-Francia 正态性检验"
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
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        if n < 5 || n > 5000 {
            return Err("Shapiro-Francia requires 5 to 5000 values".into());
        }
        let range = values[n - 1] - values[0];
        if range <= f64::EPSILON {
            return Err("Shapiro-Francia is undefined for constant data".into());
        }
        let scaled = values.iter().map(|value| value / range).collect::<Vec<_>>();
        let mean = scaled.iter().sum::<f64>() / n as f64;
        let centered = scaled.iter().map(|value| value - mean).collect::<Vec<_>>();
        let weights = (1..=n)
            .map(|index| {
                let probability = (index as f64 - 0.375) / (n as f64 + 0.25);
                normal_quantile(probability)
            })
            .collect::<Vec<_>>();
        let sum_a2 = weights.iter().map(|value| value * value).sum::<f64>();
        let sum_x2 = centered.iter().map(|value| value * value).sum::<f64>();
        let cross = weights
            .iter()
            .zip(centered.iter())
            .map(|(a, x)| a * x)
            .sum::<f64>();
        if sum_x2 <= f64::EPSILON {
            return Err("Shapiro-Francia is undefined for zero variance".into());
        }
        let product = (sum_a2 * sum_x2).sqrt();
        let w1 = (((product - cross) * (product + cross)) / (sum_a2 * sum_x2)).max(0.0);
        let w = (1.0 - w1).clamp(0.0, 1.0);
        let p_value = if w1 <= 0.0 {
            1.0
        } else {
            let u = (n as f64).ln();
            let v = u.ln();
            let mu = -1.2725 + 1.0521 * (v - u);
            let sigma = 1.0308 - 0.26758 * (v + 2.0 / u);
            let z = (w1.ln() - mu) / sigma;
            1.0 - normal_cdf(z)
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nW' = {w:.6}\np = {p_value:.6}\nalpha = {:.2}\nsignificant = {}",
                self.alpha,
                p_value < self.alpha
            ),
        );
        Ok(())
    }
}

/// D'Agostino-Pearson 正态性检验 App。
pub struct DagostinoPearsonApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl DagostinoPearsonApp {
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

impl Default for DagostinoPearsonApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for DagostinoPearsonApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.dagostino-pearson"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "D'Agostino-Pearson"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "D'Agostino-Pearson K2 正态性检验"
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
        if n < 10 {
            return Err("D'Agostino-Pearson requires at least ten values".into());
        }
        let nf = n as f64;
        let mean = values.iter().sum::<f64>() / nf;
        let m2 = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / nf;
        let m3 = values
            .iter()
            .map(|value| (value - mean).powi(3))
            .sum::<f64>()
            / nf;
        let m4 = values
            .iter()
            .map(|value| (value - mean).powi(4))
            .sum::<f64>()
            / nf;
        if m2 <= f64::EPSILON {
            return Err("D'Agostino-Pearson requires nonzero variance".into());
        }
        let skewness = m3 / m2.powf(1.5);
        let kurtosis = m4 / m2.powi(2);
        let beta2 = 3.0 * (nf * nf + 27.0 * nf - 70.0) * (nf + 1.0) * (nf + 3.0)
            / ((nf - 2.0) * (nf - 5.0) * (nf - 7.0) * (nf - 9.0));
        let w2 = -1.0 + (2.0 * (beta2 - 1.0)).sqrt();
        if w2 <= 0.0 {
            return Err("D'Agostino skewness correction is undefined".into());
        }
        let delta = 1.0 / (0.5 * w2.ln()).sqrt();
        let alpha = (2.0 / (w2 - 1.0)).sqrt();
        let y = skewness * ((nf + 1.0) * (nf + 3.0) / (6.0 * (nf - 2.0))).sqrt();
        let ratio = y / alpha;
        let z_skewness = delta * (ratio + (ratio * ratio + 1.0).sqrt()).ln();
        let expected_kurtosis = 3.0 * (nf - 1.0) / (nf + 1.0);
        let kurtosis_variance =
            24.0 * nf * (nf - 2.0) * (nf - 3.0) / ((nf + 1.0).powi(2) * (nf + 3.0) * (nf + 5.0));
        let x = (kurtosis - expected_kurtosis) / kurtosis_variance.sqrt();
        let sqrt_beta1 = 6.0 * (nf * nf - 5.0 * nf + 2.0) / ((nf + 7.0) * (nf + 9.0))
            * (6.0 * (nf + 3.0) * (nf + 5.0) / (nf * (nf - 2.0) * (nf - 3.0))).sqrt();
        let a = 6.0
            + 8.0 / sqrt_beta1
                * (2.0 / sqrt_beta1 + (1.0 + 4.0 / (sqrt_beta1 * sqrt_beta1)).sqrt());
        let z_kurtosis = ((1.0 - 2.0 / (9.0 * a))
            - ((1.0 - 2.0 / a) / (1.0 + x * (2.0 / (a - 4.0)).sqrt())).cbrt())
            / (2.0 / (9.0 * a)).sqrt();
        let k2 = z_skewness * z_skewness + z_kurtosis * z_kurtosis;
        let p_value = (-k2 / 2.0).exp();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nskewness = {skewness:.6}\nkurtosis = {kurtosis:.6}\nZ_skew = {z_skewness:.6}\nZ_kurt = {z_kurtosis:.6}\nK2 = {k2:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Scheffé 事后多重比较 App。
pub struct ScheffeTestApp {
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

impl ScheffeTestApp {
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

impl Default for ScheffeTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ScheffeTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.scheffe-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Scheffé Post-hoc"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Scheffé 事后多重比较"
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
        let mut observations = Vec::new();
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
            observations.push((label.clone(), *value));
        }
        labels.sort();
        if labels.len() < 2 {
            return Err("Scheffé test requires at least two groups".into());
        }
        let mut grouped = vec![Vec::new(); labels.len()];
        for (label, value) in observations {
            if let Some(index) = labels.iter().position(|candidate| candidate == &label) {
                grouped[index].push(value);
            }
        }
        let n = grouped.iter().map(Vec::len).sum::<usize>();
        let k = labels.len();
        if n <= k {
            return Err("Scheffé test requires residual degrees of freedom".into());
        }
        let means = grouped
            .iter()
            .map(|values| values.iter().sum::<f64>() / values.len() as f64)
            .collect::<Vec<_>>();
        let sse = grouped
            .iter()
            .zip(means.iter())
            .map(|(values, mean)| {
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        let mse = sse / (n - k) as f64;
        if mse <= f64::EPSILON {
            return Err("Scheffé test is undefined with zero within-group variance".into());
        }
        let df1 = (k - 1) as f64;
        let df2 = (n - k) as f64;
        let mut text = format!("n = {n}\ngroups = {k}\nMSE = {mse:.6}\n");
        for left in 0..k {
            for right in left + 1..k {
                let difference = means[left] - means[right];
                let denominator = mse
                    * (1.0 / grouped[left].len() as f64 + 1.0 / grouped[right].len() as f64)
                    * (k - 1) as f64;
                let f_statistic = difference * difference / denominator;
                let x = df1 * f_statistic / (df1 * f_statistic + df2);
                let p_value = 1.0 - regularized_beta(x, df1 / 2.0, df2 / 2.0);
                text.push_str(&format!(
                    "{} vs {}: F = {f_statistic:.6}, p = {p_value:.6}, significant = {}\n",
                    labels[left],
                    labels[right],
                    p_value < self.alpha
                ));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 单样本 t 检验 App。
pub struct OneSampleTTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 假设均值。
    pub mu: f64,
}

impl OneSampleTTestApp {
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

impl Default for OneSampleTTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for OneSampleTTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.one-sample-t"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "One-Sample t-Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "单样本 t 检验"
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
            return Err("t-test requires at least two values".into());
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
        let t = (mean - self.mu) / (variance / n as f64).sqrt();
        let degrees = (n - 1) as f64;
        let p = regularized_beta(degrees / (degrees + t * t), degrees / 2.0, 0.5);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nmu = {:.6}\ndf = {}\nt = {t:.6}\np = {p:.6}",
                self.mu, degrees
            ),
        );
        Ok(())
    }
}

/// 两样本 F 检验 App。
pub struct FTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一组列。
    pub x: String,
    /// 第二组列。
    pub y: String,
}

impl FTestApp {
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

impl Default for FTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for FTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.f-test"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Two-Sample F-Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "两样本方差 F 检验"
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
        let x = x
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let y = y
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if x.len() < 2 || y.len() < 2 {
            return Err("F-test requires at least two values per group".into());
        }
        let variance = |values: &[f64]| {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / (values.len() - 1) as f64
        };
        let variance_x = variance(&x);
        let variance_y = variance(&y);
        if variance_x <= 0.0 || variance_y <= 0.0 {
            return Err("variance is zero".into());
        }
        let statistic = variance_x / variance_y;
        let df1 = (x.len() - 1) as f64;
        let df2 = (y.len() - 1) as f64;
        let cdf = regularized_beta(
            df1 * statistic / (df1 * statistic + df2),
            df1 / 2.0,
            df2 / 2.0,
        );
        let p_value = 2.0 * cdf.min(1.0 - cdf);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n1 = {}\nn2 = {}\nF = {statistic:.6}\ndf1 = {}\ndf2 = {}\np = {p_value:.6}",
                x.len(),
                y.len(),
                df1,
                df2
            ),
        );
        Ok(())
    }
}

/// 双因素方差分析 App。
pub struct TwoWayAnovaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 因素 A 列。
    pub factor_a: String,
    /// 因素 B 列。
    pub factor_b: String,
    /// 响应值列。
    pub value: String,
}

impl TwoWayAnovaApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            factor_a: "A".into(),
            factor_b: "B".into(),
            value: "Y".into(),
        }
    }
}

impl Default for TwoWayAnovaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for TwoWayAnovaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.two-way-anova"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Two-Way ANOVA"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "双因素方差分析（平衡重复设计）"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let a_values = table
            .column(&self.factor_a)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("factor A column not found: {}", self.factor_a))?;
        let b_values = table
            .column(&self.factor_b)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("factor B column not found: {}", self.factor_b))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut cells: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
        for index in 0..values.len() {
            let Some(value) = values.get(index).copied().filter(|value| value.is_finite()) else {
                continue;
            };
            let (Some(a), Some(b)) = (a_values.get(index), b_values.get(index)) else {
                continue;
            };
            cells.entry((a.clone(), b.clone())).or_default().push(value);
        }
        let a_levels = cells
            .keys()
            .map(|(a, _)| a.clone())
            .collect::<BTreeSet<_>>();
        let b_levels = cells
            .keys()
            .map(|(_, b)| b.clone())
            .collect::<BTreeSet<_>>();
        if a_levels.len() < 2 || b_levels.len() < 2 {
            return Err("two-way ANOVA requires at least two levels per factor".into());
        }
        let replication = cells.values().next().map(Vec::len).unwrap_or(0);
        if cells.len() != a_levels.len() * b_levels.len()
            || cells.values().any(|values| values.len() != replication)
        {
            return Err("two-way ANOVA requires a balanced design".into());
        }
        if replication < 2 {
            return Err("two-way ANOVA requires replication".into());
        }
        let mut cell_mean = BTreeMap::new();
        let mut a_sum = BTreeMap::new();
        let mut b_sum = BTreeMap::new();
        let mut grand_sum = 0.0_f64;
        for ((a, b), values) in &cells {
            let sum = values.iter().sum::<f64>();
            cell_mean.insert((a.clone(), b.clone()), sum / values.len() as f64);
            *a_sum.entry(a.clone()).or_insert(0.0) += sum;
            *b_sum.entry(b.clone()).or_insert(0.0) += sum;
            grand_sum += sum;
        }
        let total = cells.values().map(Vec::len).sum::<usize>() as f64;
        let grand = grand_sum / total;
        let a_count = a_levels.len() as f64;
        let b_count = b_levels.len() as f64;
        let m = replication as f64;
        let a_mean = a_sum
            .into_iter()
            .map(|(a, sum)| (a, sum / (b_count * m)))
            .collect::<BTreeMap<_, _>>();
        let b_mean = b_sum
            .into_iter()
            .map(|(b, sum)| (b, sum / (a_count * m)))
            .collect::<BTreeMap<_, _>>();
        let ss_a = b_count
            * m
            * a_mean
                .values()
                .map(|mean| (mean - grand).powi(2))
                .sum::<f64>();
        let ss_b = a_count
            * m
            * b_mean
                .values()
                .map(|mean| (mean - grand).powi(2))
                .sum::<f64>();
        let ss_ab = m * cells
            .iter()
            .map(|((a, b), _)| {
                let cell = cell_mean[&(a.clone(), b.clone())];
                (cell - a_mean[a] - b_mean[b] + grand).powi(2)
            })
            .sum::<f64>();
        let ss_error = cells
            .iter()
            .map(|((a, b), values)| {
                let mean = cell_mean[&(a.clone(), b.clone())];
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        let df_a = a_count - 1.0;
        let df_b = b_count - 1.0;
        let df_ab = df_a * df_b;
        let df_error = a_count * b_count * (m - 1.0);
        let ms_error = ss_error / df_error;
        if ms_error <= 0.0 {
            return Err("error mean square is zero".into());
        }
        let f_a = (ss_a / df_a) / ms_error;
        let f_b = (ss_b / df_b) / ms_error;
        let f_ab = (ss_ab / df_ab) / ms_error;
        let p_a = f_survival(f_a, df_a, df_error);
        let p_b = f_survival(f_b, df_b, df_error);
        let p_ab = f_survival(f_ab, df_ab, df_error);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\nF_A = {f_a:.6}\np_A = {p_a:.6}\nF_B = {f_b:.6}\np_B = {p_b:.6}\nF_AB = {f_ab:.6}\np_AB = {p_ab:.6}"
            ),
        );
        Ok(())
    }
}

/// Levene 方差齐性检验 App。
pub struct LeveneTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl LeveneTestApp {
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

impl Default for LeveneTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for LeveneTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.levene"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Levene Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Levene 方差齐性检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        if groups.len() < 2 {
            return Err("Levene test requires at least two groups".into());
        }
        let deviations = groups
            .iter()
            .map(|values| {
                let clean = values
                    .iter()
                    .copied()
                    .filter(|value| value.is_finite())
                    .collect::<Vec<_>>();
                if clean.is_empty() {
                    return Vec::new();
                }
                let mean = clean.iter().sum::<f64>() / clean.len() as f64;
                clean.iter().map(|value| (value - mean).abs()).collect()
            })
            .collect::<Vec<_>>();
        if deviations.iter().any(Vec::is_empty) {
            return Err("Levene test requires non-empty groups".into());
        }
        let total = deviations.iter().map(Vec::len).sum::<usize>();
        let groups_count = deviations.len();
        if total <= groups_count {
            return Err("Levene test requires more observations than groups".into());
        }
        let grand = deviations.iter().flatten().sum::<f64>() / total as f64;
        let ss_between = deviations
            .iter()
            .map(|values| {
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                values.len() as f64 * (mean - grand).powi(2)
            })
            .sum::<f64>();
        let ss_within = deviations
            .iter()
            .map(|values| {
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        let df_between = (groups_count - 1) as f64;
        let df_within = (total - groups_count) as f64;
        let ms_within = ss_within / df_within;
        if ms_within <= 0.0 {
            return Err("Levene test within-group variance is zero".into());
        }
        let statistic = (ss_between / df_between) / ms_within;
        let p_value = f_survival(statistic, df_between, df_within);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total}\ngroups = {groups_count}\nF = {statistic:.6}\ndf1 = {df_between:.0}\ndf2 = {df_within:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Bartlett 方差齐性检验 App。
pub struct BartlettTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl BartlettTestApp {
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

impl Default for BartlettTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BartlettTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.bartlett"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Bartlett Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Bartlett 方差齐性检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .map(|values| {
                values
                    .into_iter()
                    .filter(|value| value.is_finite())
                    .collect::<Vec<_>>()
            })
            .filter(|values| !values.is_empty())
            .collect::<Vec<_>>();
        if groups.len() < 2 {
            return Err("Bartlett test requires at least two groups".into());
        }
        if groups.iter().any(|values| values.len() < 2) {
            return Err("Bartlett test requires at least two values per group".into());
        }
        let variances = groups
            .iter()
            .map(|values| {
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
                    / (values.len() - 1) as f64
            })
            .collect::<Vec<_>>();
        if variances.iter().any(|variance| *variance <= 0.0) {
            return Err("Bartlett test requires positive variances".into());
        }
        let total = groups.iter().map(Vec::len).sum::<usize>();
        let k = groups.len();
        let df_between = (k - 1) as f64;
        let df_within = (total - k) as f64;
        let pooled = groups
            .iter()
            .zip(&variances)
            .map(|(values, variance)| (values.len() - 1) as f64 * variance)
            .sum::<f64>()
            / df_within;
        let statistic = df_within * pooled.ln()
            - groups
                .iter()
                .zip(&variances)
                .map(|(values, variance)| (values.len() - 1) as f64 * variance.ln())
                .sum::<f64>();
        let correction = 1.0
            + (1.0 / (3.0 * df_between))
                * (groups
                    .iter()
                    .map(|values| 1.0 / (values.len() - 1) as f64)
                    .sum::<f64>()
                    - 1.0 / df_within);
        let bartlett = statistic / correction;
        let p_value = regularized_gamma_q(df_between / 2.0, bartlett / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total}\ngroups = {k}\nB = {bartlett:.6}\ndf = {df_between:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// 单因素方差分析 App。
pub struct OneWayAnovaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl OneWayAnovaApp {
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

impl Default for OneWayAnovaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for OneWayAnovaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.one-way-anova"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "One-Way ANOVA"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "单因素方差分析 F 值"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let groups = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let count = groups.len().min(values.len());
        let mut buckets: Vec<(String, Vec<f64>)> = Vec::new();
        for index in 0..count {
            let value = values[index];
            if !value.is_finite() {
                continue;
            }
            let group = groups[index].clone();
            if let Some((_, bucket)) = buckets.iter_mut().find(|(name, _)| *name == group) {
                bucket.push(value);
            } else {
                buckets.push((group, vec![value]));
            }
        }
        if buckets.len() < 2 {
            return Err("ANOVA requires at least two groups".into());
        }
        let total_count = buckets
            .iter()
            .map(|(_, values)| values.len())
            .sum::<usize>();
        let grand_mean = buckets
            .iter()
            .flat_map(|(_, values)| values.iter().copied())
            .sum::<f64>()
            / total_count as f64;
        let mut between = 0.0_f64;
        let mut within = 0.0_f64;
        for (_, values) in &buckets {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            between += values.len() as f64 * (mean - grand_mean).powi(2);
            within += values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>();
        }
        let df_between = (buckets.len() - 1) as f64;
        let df_within = (total_count - buckets.len()) as f64;
        if df_within <= 0.0 || within <= 0.0 {
            return Err("ANOVA within-group variance is zero".into());
        }
        let f = (between / df_between) / (within / df_within);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nn = {total_count}\nSS between = {between:.6}\nSS within = {within:.6}\nF = {f:.6}",
                buckets.len()
            ),
        );
        Ok(())
    }
}

/// 双样本 t 检验 App。
pub struct TwoSampleTTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl TwoSampleTTestApp {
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

impl Default for TwoSampleTTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for TwoSampleTTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.two-sample-t"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Two-Sample t-Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Welch 双样本 t 检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let groups = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let count = groups.len().min(values.len());
        let mut buckets: Vec<(String, Vec<f64>)> = Vec::new();
        for index in 0..count {
            let value = values[index];
            if !value.is_finite() {
                continue;
            }
            let group = groups[index].clone();
            if let Some((_, bucket)) = buckets.iter_mut().find(|(name, _)| *name == group) {
                bucket.push(value);
            } else {
                buckets.push((group, vec![value]));
            }
        }
        if buckets.len() != 2 {
            return Err("two-sample t-test requires exactly two groups".into());
        }
        let (_, a) = &buckets[0];
        let (_, b) = &buckets[1];
        if a.len() < 2 || b.len() < 2 {
            return Err("each group needs at least two values".into());
        }
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        let variance = |values: &[f64]| {
            let mean = mean(values);
            values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / (values.len() - 1) as f64
        };
        let mean_a = mean(a);
        let mean_b = mean(b);
        let var_a = variance(a);
        let var_b = variance(b);
        let n_a = a.len() as f64;
        let n_b = b.len() as f64;
        let se = (var_a / n_a + var_b / n_b).sqrt();
        if se <= 0.0 {
            return Err("standard error is zero".into());
        }
        let t = (mean_a - mean_b) / se;
        let numerator = (var_a / n_a + var_b / n_b).powi(2);
        let denominator = (var_a / n_a).powi(2) / (n_a - 1.0) + (var_b / n_b).powi(2) / (n_b - 1.0);
        let df = numerator / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n1 = {}, n2 = {}\nmean1 = {mean_a:.6}\nmean2 = {mean_b:.6}\nt = {t:.6}\ndf = {df:.6}",
                a.len(),
                b.len()
            ),
        );
        Ok(())
    }
}

/// 配对 t 检验 App。
pub struct PairedTTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl PairedTTestApp {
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

impl Default for PairedTTestApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PairedTTestApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.paired-t"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Paired t-Test"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "配对样本 t 检验"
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
        let differences = first
            .iter()
            .zip(second.iter())
            .map(|(a, b)| a - b)
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = differences.len();
        if n < 2 {
            return Err("paired t-test requires at least two pairs".into());
        }
        let mean = differences.iter().sum::<f64>() / n as f64;
        let variance = differences
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let t = mean / (sd / (n as f64).sqrt());
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean difference = {mean:.6}\nsd = {sd:.6}\nt = {t:.6}\ndf = {}",
                n - 1
            ),
        );
        Ok(())
    }
}

/// Mann-Whitney U 检验 App。
pub struct MannWhitneyApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl MannWhitneyApp {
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

impl Default for MannWhitneyApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for MannWhitneyApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.mann-whitney"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Mann-Whitney U"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Mann-Whitney U 秩和检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let labels = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut samples = labels
            .into_iter()
            .zip(values.iter().copied())
            .filter(|(_, value)| value.is_finite())
            .collect::<Vec<_>>();
        if samples.is_empty() {
            return Err("no data".into());
        }
        samples.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut groups = Vec::new();
        for (label, _) in &samples {
            if !groups.contains(label) {
                groups.push(label.clone());
                if groups.len() > 2 {
                    return Err("Mann-Whitney requires exactly two groups".into());
                }
            }
        }
        if groups.len() != 2 {
            return Err("Mann-Whitney requires exactly two groups".into());
        }
        let (first, second) = (groups[0].clone(), groups[1].clone());
        let n1 = samples.iter().filter(|(label, _)| *label == first).count() as f64;
        let n2 = samples.iter().filter(|(label, _)| *label == second).count() as f64;
        if n1 < 2.0 || n2 < 2.0 {
            return Err("each group needs at least two values".into());
        }
        let mut rank_sum_first = 0.0_f64;
        let mut index = 0usize;
        while index < samples.len() {
            let mut end = index + 1;
            while end < samples.len() && samples[end].1 == samples[index].1 {
                end += 1;
            }
            let average_rank = (index + 1 + end) as f64 / 2.0;
            for sample in &samples[index..end] {
                if sample.0 == first {
                    rank_sum_first += average_rank;
                }
            }
            index = end;
        }
        let u1 = rank_sum_first - n1 * (n1 + 1.0) / 2.0;
        let u2 = n1 * n2 - u1;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n1 = {n1}, n2 = {n2}\nU1 = {u1:.6}\nU2 = {u2:.6}\nU = {:.6}",
                u1.min(u2)
            ),
        );
        Ok(())
    }
}

/// Kruskal-Wallis 检验 App。
pub struct KruskalWallisApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl KruskalWallisApp {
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

impl Default for KruskalWallisApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KruskalWallisApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.kruskal-wallis"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Kruskal-Wallis"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Kruskal-Wallis 非参数检验"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let labels = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut samples = labels
            .into_iter()
            .zip(values.iter().copied())
            .filter(|(_, value)| value.is_finite())
            .collect::<Vec<_>>();
        if samples.is_empty() {
            return Err("no data".into());
        }
        samples.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut groups = Vec::new();
        for (label, _) in &samples {
            if !groups.contains(label) {
                groups.push(label.clone());
            }
        }
        if groups.len() < 2 {
            return Err("Kruskal-Wallis requires at least two groups".into());
        }
        let n = samples.len() as f64;
        let mut rank_sums = vec![0.0_f64; groups.len()];
        let mut counts = vec![0usize; groups.len()];
        let mut index = 0usize;
        while index < samples.len() {
            let mut end = index + 1;
            while end < samples.len() && samples[end].1 == samples[index].1 {
                end += 1;
            }
            let average_rank = (index + 1 + end) as f64 / 2.0;
            for (label, _) in &samples[index..end] {
                if let Some(group_index) = groups.iter().position(|group| group == label) {
                    rank_sums[group_index] += average_rank;
                    counts[group_index] += 1;
                }
            }
            index = end;
        }
        let sum = rank_sums
            .iter()
            .zip(counts.iter())
            .map(|(rank_sum, count)| rank_sum.powi(2) / *count as f64)
            .sum::<f64>();
        let h = 12.0 / (n * (n + 1.0)) * sum - 3.0 * (n + 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nn = {n}\nH = {h:.6}\ndf = {}",
                groups.len(),
                groups.len() - 1
            ),
        );
        Ok(())
    }
}

/// Wilcoxon 符号秩检验 App。
pub struct WilcoxonSignedRankApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl WilcoxonSignedRankApp {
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

impl Default for WilcoxonSignedRankApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for WilcoxonSignedRankApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.wilcoxon"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Wilcoxon Signed-Rank"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Wilcoxon 符号秩检验"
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
        let mut differences = first
            .iter()
            .zip(second.iter())
            .map(|(a, b)| a - b)
            .filter(|value| value.is_finite() && *value != 0.0)
            .collect::<Vec<_>>();
        if differences.is_empty() {
            return Err("Wilcoxon requires non-zero differences".into());
        }
        differences.sort_by(|a, b| {
            a.abs()
                .partial_cmp(&b.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut positive = 0.0_f64;
        let mut negative = 0.0_f64;
        let mut index = 0usize;
        while index < differences.len() {
            let mut end = index + 1;
            while end < differences.len() && differences[end].abs() == differences[index].abs() {
                end += 1;
            }
            let average_rank = (index + 1 + end) as f64 / 2.0;
            for difference in &differences[index..end] {
                if *difference > 0.0 {
                    positive += average_rank;
                } else {
                    negative += average_rank;
                }
            }
            index = end;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nW+ = {positive:.6}\nW- = {negative:.6}\nW = {:.6}",
                differences.len(),
                positive.min(negative)
            ),
        );
        Ok(())
    }
}
