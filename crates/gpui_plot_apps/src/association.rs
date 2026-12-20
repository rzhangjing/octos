//! 关联与一致性 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// Cohen's d / Hedges' g 效应量 App。
pub struct CohensDApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl CohensDApp {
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

impl Default for CohensDApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CohensDApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cohens-d"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cohen's d"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Cohen's d / Hedges' g 效应量"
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
            return Err("Cohen's d requires exactly two groups".into());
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
        if first.len() < 2 || second.len() < 2 {
            return Err("Cohen's d requires at least two values per group".into());
        }
        let mean_first = first.iter().sum::<f64>() / first.len() as f64;
        let mean_second = second.iter().sum::<f64>() / second.len() as f64;
        let variance_first = first
            .iter()
            .map(|value| (value - mean_first).powi(2))
            .sum::<f64>()
            / (first.len() - 1) as f64;
        let variance_second = second
            .iter()
            .map(|value| (value - mean_second).powi(2))
            .sum::<f64>()
            / (second.len() - 1) as f64;
        let degrees = (first.len() + second.len() - 2) as f64;
        let pooled_variance = ((first.len() - 1) as f64 * variance_first
            + (second.len() - 1) as f64 * variance_second)
            / degrees;
        if pooled_variance <= f64::EPSILON {
            return Err("Cohen's d is undefined with zero pooled variance".into());
        }
        let pooled_deviation = pooled_variance.sqrt();
        let d = (mean_second - mean_first) / pooled_deviation;
        let total = (first.len() + second.len()) as f64;
        let correction = if total > 3.0 {
            1.0 - 3.0 / (4.0 * total - 9.0)
        } else {
            1.0
        };
        let g = d * correction;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "mean_{} = {mean_first:.6}\nmean_{} = {mean_second:.6}\npooled_sd = {pooled_deviation:.6}\nd = {d:.6}\ng = {g:.6}",
                labels[0], labels[1]
            ),
        );
        Ok(())
    }
}

/// Goodman-Kruskal Gamma 有序关联 App。
pub struct GoodmanKruskalGammaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一数值列。
    pub x: String,
    /// 第二数值列。
    pub y: String,
}

impl GoodmanKruskalGammaApp {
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

impl Default for GoodmanKruskalGammaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for GoodmanKruskalGammaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.goodman-kruskal-gamma"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Goodman-Kruskal Gamma"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Goodman-Kruskal Gamma 有序关联"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let second = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let observations = first
            .iter()
            .zip(second.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if observations.len() < 2 {
            return Err("Goodman-Kruskal Gamma requires at least two pairs".into());
        }
        let mut concordant = 0usize;
        let mut discordant = 0usize;
        for left in 0..observations.len() {
            for right in left + 1..observations.len() {
                let dx = observations[left].0 - observations[right].0;
                let dy = observations[left].1 - observations[right].1;
                if dx == 0.0 || dy == 0.0 {
                    continue;
                }
                if (dx > 0.0 && dy > 0.0) || (dx < 0.0 && dy < 0.0) {
                    concordant += 1;
                } else {
                    discordant += 1;
                }
            }
        }
        if concordant + discordant == 0 {
            return Err("Goodman-Kruskal Gamma is undefined without ranked pairs".into());
        }
        let gamma = (concordant as f64 - discordant as f64) / (concordant + discordant) as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nconcordant = {concordant}\ndiscordant = {discordant}\ngamma = {gamma:.6}",
                observations.len()
            ),
        );
        Ok(())
    }
}

/// Somers' D 有序关联 App。
pub struct SomersDApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一数值列。
    pub x: String,
    /// 第二数值列。
    pub y: String,
}

impl SomersDApp {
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

impl Default for SomersDApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SomersDApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.somers-d"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Somers' D"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Somers' D 有序关联"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let second = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let observations = first
            .iter()
            .zip(second.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if observations.len() < 2 {
            return Err("Somers' D requires at least two pairs".into());
        }
        let mut concordant = 0usize;
        let mut discordant = 0usize;
        let mut ties_x = 0usize;
        let mut ties_y = 0usize;
        for left in 0..observations.len() {
            for right in left + 1..observations.len() {
                let dx = observations[left].0 - observations[right].0;
                let dy = observations[left].1 - observations[right].1;
                if dx == 0.0 && dy == 0.0 {
                    continue;
                }
                if dx == 0.0 {
                    ties_x += 1;
                } else if dy == 0.0 {
                    ties_y += 1;
                } else if (dx > 0.0 && dy > 0.0) || (dx < 0.0 && dy < 0.0) {
                    concordant += 1;
                } else {
                    discordant += 1;
                }
            }
        }
        let dependent_denominator = concordant + discordant + ties_y;
        let independent_denominator = concordant + discordant + ties_x;
        if dependent_denominator == 0 || independent_denominator == 0 {
            return Err("Somers' D is undefined without comparable pairs".into());
        }
        let d_yx = (concordant as f64 - discordant as f64) / dependent_denominator as f64;
        let d_xy = (concordant as f64 - discordant as f64) / independent_denominator as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nconcordant = {concordant}\ndiscordant = {discordant}\nties_x = {ties_x}\nties_y = {ties_y}\nd_yx = {d_yx:.6}\nd_xy = {d_xy:.6}",
                observations.len()
            ),
        );
        Ok(())
    }
}

/// Yule's Q / Phi 2×2 分类关联 App。
pub struct YulesQApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一分类列。
    pub x: String,
    /// 第二分类列。
    pub y: String,
}

impl YulesQApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "Group".into(),
            y: "Outcome".into(),
        }
    }
}

impl Default for YulesQApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for YulesQApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.yules-q"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Yule's Q"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Yule's Q 与 Phi 2×2 关联"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .column(&self.x)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.x))?;
        let second = table
            .column(&self.y)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.y))?;
        let mut first_labels = Vec::new();
        let mut second_labels = Vec::new();
        for (left, right) in first.iter().zip(second.iter()) {
            if left.is_empty() || right.is_empty() {
                continue;
            }
            if !first_labels.contains(left) {
                first_labels.push(left.clone());
            }
            if !second_labels.contains(right) {
                second_labels.push(right.clone());
            }
        }
        if first_labels.len() != 2 || second_labels.len() != 2 {
            return Err("Yule's Q requires two categories in each column".into());
        }
        first_labels.sort();
        second_labels.sort();
        let mut counts = [[0usize; 2]; 2];
        for (left, right) in first.iter().zip(second.iter()) {
            let Some(row) = first_labels.iter().position(|label| label == left) else {
                continue;
            };
            let Some(column) = second_labels.iter().position(|label| label == right) else {
                continue;
            };
            counts[row][column] += 1;
        }
        let (a, b, c, d) = (
            counts[0][0] as f64,
            counts[0][1] as f64,
            counts[1][0] as f64,
            counts[1][1] as f64,
        );
        let q_denominator = a * d + b * c;
        if q_denominator <= f64::EPSILON {
            return Err("Yule's Q is undefined with zero denominator".into());
        }
        let q = (a * d - b * c) / q_denominator;
        let phi_denominator = ((a + b) * (c + d) * (a + c) * (b + d)).sqrt();
        if phi_denominator <= f64::EPSILON {
            return Err("Phi coefficient is undefined with zero denominator".into());
        }
        let phi = (a * d - b * c) / phi_denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("a = {a}\nb = {b}\nc = {c}\nd = {d}\nQ = {q:.6}\nphi = {phi:.6}"),
        );
        Ok(())
    }
}

/// Cronbach's Alpha 信度系数 App。
pub struct CronbachAlphaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CronbachAlphaApp {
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

impl Default for CronbachAlphaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CronbachAlphaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cronbach-alpha"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cronbach's Alpha"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Cronbach's Alpha 信度系数"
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
        let items = columns.len();
        if items < 2 {
            return Err("Cronbach's alpha requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut totals = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                totals.push(values.iter().sum::<f64>());
            }
        }
        if totals.len() < 2 {
            return Err("Cronbach's alpha requires at least two complete rows".into());
        }
        let variance = |values: &[f64]| {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / values.len() as f64
        };
        let mut item_variance = 0.0_f64;
        for column in 0..items {
            let values = (0..rows)
                .filter(|row| columns.iter().all(|column| column[*row].is_finite()))
                .map(|row| columns[column][row])
                .collect::<Vec<_>>();
            item_variance += variance(&values);
        }
        let total_variance = variance(&totals);
        if total_variance <= f64::EPSILON {
            return Err("Cronbach's alpha requires total score variance".into());
        }
        let k = items as f64;
        let alpha = k / (k - 1.0) * (1.0 - item_variance / total_variance);
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nk = {items}\nalpha = {alpha:.6}", totals.len()),
        );
        Ok(())
    }
}

/// Cohen's Kappa 一致性系数 App。
pub struct CohenKappaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 评分者 1 列。
    pub row: String,
    /// 评分者 2 列。
    pub column: String,
}

impl CohenKappaApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Rater1".into(),
            column: "Rater2".into(),
        }
    }
}

impl Default for CohenKappaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CohenKappaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cohen-kappa"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cohen's Kappa"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Cohen's Kappa 评分者一致性"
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
        let mut pairs = Vec::new();
        for index in 0..length {
            if rows[index].is_empty() || columns[index].is_empty() {
                continue;
            }
            pairs.push((rows[index].clone(), columns[index].clone()));
        }
        if pairs.len() < 2 {
            return Err("Cohen's kappa requires at least two rated pairs".into());
        }
        let mut labels: Vec<String> = Vec::new();
        for (first, second) in &pairs {
            if !labels.contains(first) {
                labels.push(first.clone());
            }
            if !labels.contains(second) {
                labels.push(second.clone());
            }
        }
        let categories = labels.len();
        if categories < 2 {
            return Err("Cohen's kappa requires at least two categories".into());
        }
        let mut counts = vec![vec![0.0_f64; categories]; categories];
        for (first, second) in &pairs {
            let row = labels.iter().position(|label| label == first).unwrap();
            let column = labels.iter().position(|label| label == second).unwrap();
            counts[row][column] += 1.0;
        }
        let total = pairs.len() as f64;
        let agreement = (0..categories)
            .map(|index| counts[index][index])
            .sum::<f64>()
            / total;
        let row_totals = counts
            .iter()
            .map(|row| row.iter().sum::<f64>())
            .collect::<Vec<_>>();
        let column_totals = (0..categories)
            .map(|column| counts.iter().map(|row| row[column]).sum::<f64>())
            .collect::<Vec<_>>();
        let expected = (0..categories)
            .map(|index| row_totals[index] * column_totals[index])
            .sum::<f64>()
            / (total * total);
        if (1.0 - expected).abs() <= f64::EPSILON {
            return Err("Cohen's kappa is undefined when expected agreement is 1".into());
        }
        let kappa = (agreement - expected) / (1.0 - expected);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\ncategories = {categories}\npo = {agreement:.6}\npe = {expected:.6}\nkappa = {kappa:.6}"
            ),
        );
        Ok(())
    }
}

/// 2x2 表的 Odds Ratio / Relative Risk App。
pub struct OddsRatioApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl OddsRatioApp {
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

impl Default for OddsRatioApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for OddsRatioApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.odds-ratio"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Odds Ratio"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Odds Ratio / Relative Risk / 95% CI"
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
            return Err("odds ratio requires exactly 2x2 categories".into());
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
        let (mut a, mut b, mut c, mut d) = (counts[0][0], counts[0][1], counts[1][0], counts[1][1]);
        if a == 0.0 || b == 0.0 || c == 0.0 || d == 0.0 {
            a += 0.5;
            b += 0.5;
            c += 0.5;
            d += 0.5;
        }
        let odds_ratio = (a * d) / (b * c);
        let risk_ratio = (a / (a + b)) / (c / (c + d));
        let log_or = odds_ratio.ln();
        let standard_error = (1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d).sqrt();
        let lower = (log_or - 1.96 * standard_error).exp();
        let upper = (log_or + 1.96 * standard_error).exp();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "a = {a:.1}\nb = {b:.1}\nc = {c:.1}\nd = {d:.1}\nOR = {odds_ratio:.6}\nRR = {risk_ratio:.6}\nCI_low = {lower:.6}\nCI_high = {upper:.6}"
            ),
        );
        Ok(())
    }
}

/// Fisher 精确检验 App。
pub struct FisherExactApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl FisherExactApp {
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

impl Default for FisherExactApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for FisherExactApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.fisher-exact"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Fisher Exact"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Fisher 精确检验"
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
            return Err("Fisher exact requires exactly 2x2 categories".into());
        }
        let mut table_2x2 = [[0.0_f64; 2]; 2];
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
            table_2x2[row_index][column_index] += 1.0;
        }
        let a = table_2x2[0][0];
        let b = table_2x2[0][1];
        let c = table_2x2[1][0];
        let d = table_2x2[1][1];
        let row_1 = a + b;
        let row_2 = c + d;
        let column_1 = a + c;
        let total = row_1 + row_2;
        let log_choose =
            |n: f64, k: f64| ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0);
        let probability = |value: f64| {
            (log_choose(row_1, value) + log_choose(row_2, column_1 - value)
                - log_choose(total, column_1))
            .exp()
        };
        let observed = probability(a);
        let start = (0.0_f64).max(column_1 - row_2);
        let end = row_1.min(column_1);
        let mut p_value = 0.0_f64;
        let mut value = start;
        while value <= end + 1e-9 {
            let current = probability(value);
            if current <= observed * (1.0 + 1e-12) {
                p_value += current;
            }
            value += 1.0;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\na = {a:.0}\nb = {b:.0}\nc = {c:.0}\nd = {d:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Lin 一致性相关系数 App。
pub struct LinCccApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl LinCccApp {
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

impl Default for LinCccApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for LinCccApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.lin-ccc"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Lin's CCC"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Lin 一致性相关系数"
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
        if pairs.len() < 2 {
            return Err("Lin's CCC requires at least two finite pairs".into());
        }
        let n = pairs.len() as f64;
        let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / n;
        let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / n;
        let var_x = pairs.iter().map(|(x, _)| (x - mean_x).powi(2)).sum::<f64>() / n;
        let var_y = pairs.iter().map(|(_, y)| (y - mean_y).powi(2)).sum::<f64>() / n;
        let covariance = pairs
            .iter()
            .map(|(x, y)| (x - mean_x) * (y - mean_y))
            .sum::<f64>()
            / n;
        let denominator = var_x + var_y + (mean_x - mean_y).powi(2);
        if denominator <= f64::EPSILON {
            return Err("Lin's CCC is undefined with zero variance".into());
        }
        let ccc = 2.0 * covariance / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {n:.0}\nmean_x = {mean_x:.6}\nmean_y = {mean_y:.6}\nCCC = {ccc:.6}"),
        );
        Ok(())
    }
}

/// Bland-Altman 一致性分析 App。
pub struct BlandAltmanApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl BlandAltmanApp {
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

impl Default for BlandAltmanApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BlandAltmanApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.bland-altman"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Bland-Altman"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Bland-Altman 一致性分析"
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
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| left - right)
            .collect::<Vec<_>>();
        let n = differences.len();
        if n < 2 {
            return Err("Bland-Altman requires at least two finite pairs".into());
        }
        let mean_difference = differences.iter().sum::<f64>() / n as f64;
        let variance = differences
            .iter()
            .map(|difference| (difference - mean_difference).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        let standard_deviation = variance.sqrt();
        let lower = mean_difference - 1.96 * standard_deviation;
        let upper = mean_difference + 1.96 * standard_deviation;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean_diff = {mean_difference:.6}\nsd_diff = {standard_deviation:.6}\nlower = {lower:.6}\nupper = {upper:.6}"
            ),
        );
        Ok(())
    }
}

/// ROC AUC App。
pub struct RocAucApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 二分类结果列。
    pub outcome: String,
    /// 得分列。
    pub score: String,
}

impl RocAucApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            outcome: "Outcome".into(),
            score: "Y".into(),
        }
    }
}

impl Default for RocAucApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for RocAucApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.roc-auc"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "ROC AUC"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "ROC 曲线下面积"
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
        let scores = table
            .f64(&self.score)
            .ok_or_else(|| format!("column not found: {}", self.score))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (outcome, score) in outcomes
            .iter()
            .zip(scores.iter())
            .take(outcomes.len().min(scores.len()))
        {
            if outcome.is_empty() || !score.is_finite() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
            pairs.push((outcome.clone(), *score));
        }
        if labels.len() != 2 {
            return Err("ROC AUC requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let negatives = pairs
            .iter()
            .filter(|(label, _)| label != positive)
            .map(|(_, score)| *score)
            .collect::<Vec<_>>();
        let positives = pairs
            .iter()
            .filter(|(label, _)| label == positive)
            .map(|(_, score)| *score)
            .collect::<Vec<_>>();
        if positives.is_empty() || negatives.is_empty() {
            return Err("ROC AUC requires both positive and negative samples".into());
        }
        let mut auc = 0.0_f64;
        for positive_score in &positives {
            for negative_score in &negatives {
                if positive_score > negative_score {
                    auc += 1.0;
                } else if positive_score == negative_score {
                    auc += 0.5;
                }
            }
        }
        auc /= (positives.len() * negatives.len()) as f64;
        let mut sorted_pairs = pairs;
        sorted_pairs.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let total_positives = positives.len() as f64;
        let mut true_positives = 0.0_f64;
        let mut false_positives = 0.0_f64;
        let mut previous_recall = 0.0_f64;
        let mut average_precision = 0.0_f64;
        let mut index = 0;
        while index < sorted_pairs.len() {
            let score = sorted_pairs[index].1;
            let mut positives_here = 0.0_f64;
            let mut negatives_here = 0.0_f64;
            while index < sorted_pairs.len() && (sorted_pairs[index].1 - score).abs() < 1e-12 {
                if &sorted_pairs[index].0 == positive {
                    positives_here += 1.0;
                } else {
                    negatives_here += 1.0;
                }
                index += 1;
            }
            true_positives += positives_here;
            false_positives += negatives_here;
            let precision = true_positives / (true_positives + false_positives);
            let recall = true_positives / total_positives;
            average_precision += (recall - previous_recall) * precision;
            previous_recall = recall;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "positive = {positive}\nn_positive = {}\nn_negative = {}\nAUC = {auc:.6}\nAP = {average_precision:.6}",
                positives.len(),
                negatives.len()
            ),
        );
        Ok(())
    }
}
