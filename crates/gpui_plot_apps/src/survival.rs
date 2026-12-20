//! 生存分析 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// Kaplan-Meier 生存分析 App。
pub struct KaplanMeierApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 时间列。
    pub time: String,
    /// 事件列。
    pub event: String,
}

impl KaplanMeierApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            time: "Time".into(),
            event: "Event".into(),
        }
    }
}

impl Default for KaplanMeierApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for KaplanMeierApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.kaplan-meier"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Kaplan-Meier"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Kaplan-Meier 生存曲线"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let times = table
            .f64(&self.time)
            .ok_or_else(|| format!("column not found: {}", self.time))?;
        let events = table
            .f64(&self.event)
            .ok_or_else(|| format!("column not found: {}", self.event))?;
        let mut observations = times
            .iter()
            .zip(events.iter())
            .filter(|(time, event)| time.is_finite() && event.is_finite())
            .map(|(time, event)| (*time, *event > 0.5))
            .collect::<Vec<_>>();
        if observations.is_empty() {
            return Err("Kaplan-Meier requires observations".into());
        }
        observations.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let total = observations.len();
        let mut survival = 1.0_f64;
        let mut at_risk = total;
        let mut index = 0;
        let mut text = format!("n = {total}\n");
        let mut median_survival = None;
        let mut last_time = 0.0_f64;
        let mut restricted_mean_survival = 0.0_f64;
        while index < observations.len() {
            let time = observations[index].0;
            let mut events_here = 0;
            let mut censored_here = 0;
            while index < observations.len() && (observations[index].0 - time).abs() < 1e-12 {
                if observations[index].1 {
                    events_here += 1;
                } else {
                    censored_here += 1;
                }
                index += 1;
            }
            if events_here > 0 {
                restricted_mean_survival += survival * (time - last_time);
                last_time = time;
                survival *= 1.0 - events_here as f64 / at_risk as f64;
                if median_survival.is_none() && survival <= 0.5 {
                    median_survival = Some(time);
                }
                text.push_str(&format!(
                    "t = {time:.6}, at_risk = {at_risk}, events = {events_here}, survival = {survival:.6}\n"
                ));
            }
            if events_here == 0 {
                restricted_mean_survival += survival * (time - last_time);
                last_time = time;
            }
            at_risk -= events_here + censored_here;
        }
        if let Some(median) = median_survival {
            text.push_str(&format!("median_survival = {median:.6}\n"));
        } else {
            text.push_str("median_survival = inf\n");
        }
        text.push_str(&format!("rmst = {restricted_mean_survival:.6}\n"));
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Log-rank 生存曲线比较 App。
pub struct LogRankApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 时间列。
    pub time: String,
    /// 事件列。
    pub event: String,
    /// 分组列。
    pub group: String,
}

impl LogRankApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            time: "Time".into(),
            event: "Event".into(),
            group: "Group".into(),
        }
    }
}

impl Default for LogRankApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for LogRankApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.log-rank"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Log-Rank"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Log-Rank 生存曲线比较"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let times = table
            .f64(&self.time)
            .ok_or_else(|| format!("column not found: {}", self.time))?;
        let events = table
            .f64(&self.event)
            .ok_or_else(|| format!("column not found: {}", self.event))?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let length = times.len().min(events.len()).min(groups.len());
        let mut labels = Vec::new();
        for group in groups.iter().take(length) {
            if !group.is_empty() && !labels.contains(group) {
                labels.push(group.clone());
            }
        }
        if labels.len() != 2 {
            return Err("log-rank test requires exactly two groups".into());
        }
        labels.sort();
        let mut observations = Vec::new();
        for index in 0..length {
            let time = times[index];
            let event = events[index];
            let group = &groups[index];
            if !time.is_finite() || !event.is_finite() || group.is_empty() {
                continue;
            }
            let group_index = labels.iter().position(|value| value == group).unwrap();
            observations.push((time, event > 0.5, group_index));
        }
        if observations.is_empty() {
            return Err("log-rank test requires observations".into());
        }
        observations.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut risk = [0usize; 2];
        for (_, _, group) in &observations {
            risk[*group] += 1;
        }
        let mut observed_first = 0.0_f64;
        let mut expected_first = 0.0_f64;
        let mut variance = 0.0_f64;
        let mut index = 0;
        while index < observations.len() {
            let time = observations[index].0;
            let mut events_here = [0usize; 2];
            let mut censored_here = [0usize; 2];
            while index < observations.len() && (observations[index].0 - time).abs() < 1e-12 {
                let (_, event, group) = observations[index];
                if event {
                    events_here[group] += 1;
                } else {
                    censored_here[group] += 1;
                }
                index += 1;
            }
            let total_risk = risk[0] + risk[1];
            let total_events = events_here[0] + events_here[1];
            if total_events > 0 && total_risk > 1 {
                let n1 = risk[0] as f64;
                let n2 = risk[1] as f64;
                let d = total_events as f64;
                let n = total_risk as f64;
                observed_first += events_here[0] as f64;
                expected_first += n1 * d / n;
                variance += n1 * n2 * d * (n - d) / (n * n * (n - 1.0));
            }
            risk[0] -= events_here[0] + censored_here[0];
            risk[1] -= events_here[1] + censored_here[1];
        }
        if variance <= f64::EPSILON {
            return Err("log-rank test is undefined with zero variance".into());
        }
        let statistic = (observed_first - expected_first).powi(2) / variance;
        let p_value = regularized_gamma_q(0.5, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nobserved = {observed_first:.6}\nexpected = {expected_first:.6}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                labels.len()
            ),
        );
        Ok(())
    }
}

/// Cox 比例风险回归 App（单协变量，Breslow ties）。
pub struct CoxRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 时间列。
    pub time: String,
    /// 事件列。
    pub event: String,
    /// 协变量列。
    pub x: String,
}

impl CoxRegressionApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            time: "Time".into(),
            event: "Event".into(),
            x: "X".into(),
        }
    }
}

impl Default for CoxRegressionApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CoxRegressionApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cox-regression"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cox Regression"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Cox 比例风险回归（单协变量）"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let times = table
            .f64(&self.time)
            .ok_or_else(|| format!("column not found: {}", self.time))?;
        let events = table
            .f64(&self.event)
            .ok_or_else(|| format!("column not found: {}", self.event))?;
        let predictors = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let mut observations = times
            .iter()
            .zip(events.iter())
            .zip(predictors.iter())
            .filter(|((time, event), x)| time.is_finite() && event.is_finite() && x.is_finite())
            .map(|((time, event), x)| (*time, *event > 0.5, *x))
            .collect::<Vec<_>>();
        let event_count = observations.iter().filter(|(_, event, _)| *event).count();
        if observations.len() < 2 || event_count == 0 {
            return Err("Cox regression requires observations and events".into());
        }
        observations.sort_by(|left, right| {
            right
                .0
                .partial_cmp(&left.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let evaluate = |beta: f64| -> (f64, f64, f64) {
            let mut score = 0.0_f64;
            let mut information = 0.0_f64;
            let mut log_likelihood = 0.0_f64;
            let mut sum_weight = 0.0_f64;
            let mut sum_weight_x = 0.0_f64;
            let mut sum_weight_x2 = 0.0_f64;
            let mut index = 0;
            while index < observations.len() {
                let time = observations[index].0;
                let mut events_here = 0usize;
                let mut event_x = 0.0_f64;
                while index < observations.len() && (observations[index].0 - time).abs() < 1e-12 {
                    let x = observations[index].2;
                    let weight = (beta * x).clamp(-30.0, 30.0).exp();
                    sum_weight += weight;
                    sum_weight_x += weight * x;
                    sum_weight_x2 += weight * x * x;
                    if observations[index].1 {
                        events_here += 1;
                        event_x += x;
                    }
                    index += 1;
                }
                if events_here > 0 {
                    let count = events_here as f64;
                    let mean_x = sum_weight_x / sum_weight;
                    score += event_x - count * mean_x;
                    information += count * (sum_weight_x2 / sum_weight - mean_x * mean_x);
                    log_likelihood += beta * event_x - count * sum_weight.ln();
                }
            }
            (score, information, log_likelihood)
        };
        let mut beta = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let (score, information, _) = evaluate(beta);
            if information <= 1e-12 {
                break;
            }
            let delta = score / information;
            beta += delta;
            if delta.abs() <= 1e-8 {
                converged = true;
                break;
            }
        }
        let (_, _, log_likelihood) = evaluate(beta);
        let mut comparable = 0.0_f64;
        let mut concordant = 0.0_f64;
        for left in 0..observations.len() {
            for right in left + 1..observations.len() {
                let (left_time, left_event, left_x) = observations[left];
                let (right_time, right_event, right_x) = observations[right];
                if (left_time - right_time).abs() < 1e-12 {
                    continue;
                }
                let (earlier_event, earlier_x, later_x) = if left_time < right_time {
                    (left_event, left_x, right_x)
                } else {
                    (right_event, right_x, left_x)
                };
                if !earlier_event {
                    continue;
                }
                let earlier_risk = (beta * earlier_x).exp();
                let later_risk = (beta * later_x).exp();
                comparable += 1.0;
                if earlier_risk > later_risk {
                    concordant += 1.0;
                } else if (earlier_risk - later_risk).abs() < 1e-12 {
                    concordant += 0.5;
                }
            }
        }
        let concordance = if comparable > 0.0 {
            concordant / comparable
        } else {
            0.5
        };
        let (_, _, null_log_likelihood) = evaluate(0.0);
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 2.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nevents = {event_count}\niterations = {iterations}\nconverged = {converged}\nbeta = {beta:.6}\nHR = {:.6}\nlog_partial_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nconcordance = {concordance:.6}\nAIC = {aic:.6}",
                observations.len(),
                beta.exp()
            ),
        );
        Ok(())
    }
}
