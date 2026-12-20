//! 信号处理与数据变换 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// FFT 频谱摘要 App。
pub struct FftApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 显示的峰值数量。
    pub peaks: usize,
}

impl FftApp {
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
            peaks: 5,
        }
    }
}

impl Default for FftApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for FftApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.fft"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "FFT"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "FFT 频谱摘要"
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
        let spectrum = signal::fft(values);
        let mut peaks = spectrum
            .iter()
            .enumerate()
            .map(|(index, (real, imaginary))| (index, real.hypot(*imaginary)))
            .collect::<Vec<_>>();
        peaks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut text = format!("bins = {}\n", spectrum.len());
        for (index, magnitude) in peaks.into_iter().take(self.peaks.max(1)) {
            text.push_str(&format!("bin {index}: {magnitude:.6}\n"));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 移动平均 App。
pub struct MovingAverageApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 窗口大小。
    pub window: usize,
}

impl MovingAverageApp {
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
            window: 5,
        }
    }
}

impl Default for MovingAverageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for MovingAverageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.moving-average"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Moving Average"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "移动平均平滑"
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
        let smoothed = signal::moving_average(values, self.window.max(1));
        let last = smoothed.last().copied().unwrap_or(f64::NAN);
        let first = smoothed.first().copied().unwrap_or(f64::NAN);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "window = {}\ncount = {}\nfirst = {first:.6}\nlast = {last:.6}",
                self.window.max(1),
                smoothed.len()
            ),
        );
        Ok(())
    }
}

/// Z-score 离群点检测 App。
pub struct OutlierApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// Z 阈值。
    pub threshold: f64,
}

impl OutlierApp {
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
            threshold: 3.0,
        }
    }
}

impl Default for OutlierApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for OutlierApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.outliers"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Outlier Detection"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "基于 Z-score 检测离群点"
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
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let mean = finite.iter().sum::<f64>() / finite.len() as f64;
        let variance = finite
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / finite.len() as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let mut text = format!("n = {}\nthreshold = {:.3}\n", finite.len(), self.threshold);
        for (index, value) in values.iter().copied().enumerate() {
            if !value.is_finite() {
                continue;
            }
            let z = (value - mean) / sd;
            if z.abs() > self.threshold {
                text.push_str(&format!("index {index}: value = {value:.6}, z = {z:.6}\n"));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// FFT 低通滤波摘要 App。
pub struct FftLowPassApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 截止频率（bin）。
    pub cutoff: usize,
}

impl FftLowPassApp {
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
            cutoff: 4,
        }
    }
}

impl Default for FftLowPassApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for FftLowPassApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.fft-low-pass"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "FFT Low Pass"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "FFT 低通滤波"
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
        let spectrum = signal::fft_low_pass(values, self.cutoff.max(1));
        let energy = spectrum
            .iter()
            .map(|(real, imaginary)| real.hypot(*imaginary).powi(2))
            .sum::<f64>();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "cutoff = {}\nbins = {}\nenergy = {energy:.6}",
                self.cutoff.max(1),
                spectrum.len()
            ),
        );
        Ok(())
    }
}

/// 自相关分析 App。
pub struct AutocorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 最大滞后。
    pub max_lag: usize,
}

impl AutocorrelationApp {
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
            max_lag: 10,
        }
    }
}

impl Default for AutocorrelationApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for AutocorrelationApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.autocorrelation"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Autocorrelation"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "自相关分析"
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
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let mean = finite.iter().sum::<f64>() / finite.len() as f64;
        let denominator = finite
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f64>();
        if denominator <= f64::EPSILON {
            return Err("zero variance".into());
        }
        let max_lag = self.max_lag.min(finite.len().saturating_sub(1));
        let mut text = format!("n = {}\nmax_lag = {}\n", finite.len(), max_lag);
        for lag in 1..=max_lag {
            let numerator = finite
                .iter()
                .take(finite.len() - lag)
                .enumerate()
                .map(|(index, value)| (value - mean) * (finite[index + lag] - mean))
                .sum::<f64>();
            text.push_str(&format!("lag {lag}: {:.6}\n", numerator / denominator));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 互相关分析 App。
pub struct CrossCorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
    /// 最大滞后。
    pub max_lag: usize,
}

impl CrossCorrelationApp {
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
            max_lag: 10,
        }
    }
}

impl Default for CrossCorrelationApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CrossCorrelationApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cross-correlation"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cross Correlation"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "互相关分析"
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
            return Err("cross correlation requires at least two finite pairs".into());
        }
        let mean_x = pairs.iter().map(|pair| pair.0).sum::<f64>() / pairs.len() as f64;
        let mean_y = pairs.iter().map(|pair| pair.1).sum::<f64>() / pairs.len() as f64;
        let sum_x = pairs
            .iter()
            .map(|pair| (pair.0 - mean_x).powi(2))
            .sum::<f64>();
        let sum_y = pairs
            .iter()
            .map(|pair| (pair.1 - mean_y).powi(2))
            .sum::<f64>();
        let denominator = (sum_x * sum_y).sqrt();
        if denominator <= f64::EPSILON {
            return Err("zero variance".into());
        }
        let max_lag = self.max_lag.min(pairs.len().saturating_sub(1));
        let mut text = format!("n = {}\nmax_lag = {}\n", pairs.len(), max_lag);
        for lag in 0..=max_lag {
            let numerator = (0..pairs.len() - lag)
                .map(|index| (pairs[index].0 - mean_x) * (pairs[index + lag].1 - mean_y))
                .sum::<f64>();
            text.push_str(&format!("lag {lag}: {:.6}\n", numerator / denominator));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Ljung-Box 自相关检验 App。
pub struct LjungBoxApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 最大滞后。
    pub max_lag: usize,
}

impl LjungBoxApp {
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
            max_lag: 10,
        }
    }
}

impl Default for LjungBoxApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for LjungBoxApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.ljung-box"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Ljung-Box"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Ljung-Box 自相关检验"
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
        if values.len() < 3 {
            return Err("Ljung-Box requires at least three values".into());
        }
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let denominator = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>();
        if denominator <= f64::EPSILON {
            return Err("zero variance".into());
        }
        let max_lag = self.max_lag.min(values.len() - 1);
        let mut sum = 0.0_f64;
        for lag in 1..=max_lag {
            let numerator = (0..values.len() - lag)
                .map(|index| (values[index] - mean) * (values[index + lag] - mean))
                .sum::<f64>();
            let correlation = numerator / denominator;
            sum += correlation * correlation / (values.len() - lag) as f64;
        }
        let statistic = values.len() as f64 * (values.len() as f64 + 2.0) * sum;
        let p_value = regularized_gamma_q(max_lag as f64 / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmax_lag = {max_lag}\nQ = {statistic:.6}\np = {p_value:.6}",
                values.len()
            ),
        );
        Ok(())
    }
}

/// Mann-Kendall 趋势检验 App。
pub struct MannKendallApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl MannKendallApp {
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

impl Default for MannKendallApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for MannKendallApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.mann-kendall"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Mann-Kendall"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Mann-Kendall 趋势检验"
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
            return Err("Mann-Kendall requires at least two values".into());
        }
        let mut statistic = 0_i64;
        for left in 0..n {
            for right in left + 1..n {
                let difference = values[right] - values[left];
                if difference > 0.0 {
                    statistic += 1;
                } else if difference < 0.0 {
                    statistic -= 1;
                }
            }
        }
        let mut sorted = values;
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut variance = (n * (n - 1) * (2 * n + 5)) as f64 / 18.0;
        let mut index = 0;
        while index < sorted.len() {
            let mut end = index + 1;
            while end < sorted.len() && sorted[end] == sorted[index] {
                end += 1;
            }
            let count = (end - index) as f64;
            variance -= count * (count - 1.0) * (2.0 * count + 5.0) / 18.0;
            index = end;
        }
        if variance <= 0.0 {
            return Err("Mann-Kendall variance is zero".into());
        }
        let z = if statistic > 0 {
            (statistic as f64 - 1.0) / variance.sqrt()
        } else if statistic < 0 {
            (statistic as f64 + 1.0) / variance.sqrt()
        } else {
            0.0
        };
        let p_value = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {n}\nS = {statistic}\nz = {z:.6}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// 数值积分 App。
pub struct IntegrateApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl IntegrateApp {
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

impl Default for IntegrateApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for IntegrateApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.integrate"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Integrate"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "梯形法数值积分"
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
        let mut points = x
            .iter()
            .zip(y.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Err("integrate requires at least two finite points".into());
        }
        points.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let area = points
            .windows(2)
            .map(|pair| (pair[1].0 - pair[0].0) * (pair[0].1 + pair[1].1) / 2.0)
            .sum::<f64>();
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\narea = {area:.6}", points.len()),
        );
        Ok(())
    }
}

/// 数值微分 App。
pub struct DerivativeApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl DerivativeApp {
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

impl Default for DerivativeApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for DerivativeApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.derivative"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Derivative"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "相邻点数值微分"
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
        let mut points = x
            .iter()
            .zip(y.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Err("derivative requires at least two finite points".into());
        }
        points.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let slopes = points
            .windows(2)
            .filter(|pair| (pair[1].0 - pair[0].0).abs() > f64::EPSILON)
            .map(|pair| (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0))
            .collect::<Vec<_>>();
        if slopes.is_empty() {
            return Err("derivative requires distinct X values".into());
        }
        let min = slopes.iter().copied().fold(f64::INFINITY, f64::min);
        let max = slopes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean = slopes.iter().sum::<f64>() / slopes.len() as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmin = {min:.6}\nmax = {max:.6}\nmean = {mean:.6}",
                slopes.len()
            ),
        );
        Ok(())
    }
}

/// 累积和 App。
pub struct CumulativeSumApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl CumulativeSumApp {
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

impl Default for CumulativeSumApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CumulativeSumApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cumulative-sum"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Cumulative Sum"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "累积和"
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
        if values.is_empty() {
            return Err("cumulative sum requires data".into());
        }
        let mut total = 0.0_f64;
        for value in &values {
            total += value;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nsum = {total:.6}", values.len()),
        );
        Ok(())
    }
}

/// CUSUM 累积和控制图 App。
pub struct CusumApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 目标值。
    pub target: f64,
    /// 参考增量。
    pub k: f64,
}

impl CusumApp {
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
            target: 0.0,
            k: 0.5,
        }
    }
}

impl Default for CusumApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CusumApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cusum"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "CUSUM"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "CUSUM 累积和控制图"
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
        if values.is_empty() {
            return Err("CUSUM requires data".into());
        }
        let mut positive = 0.0_f64;
        let mut negative = 0.0_f64;
        let mut max_positive = 0.0_f64;
        let mut max_negative = 0.0_f64;
        for value in values.iter().copied() {
            positive = (positive + value - self.target - self.k).max(0.0);
            negative = (negative + value - self.target + self.k).min(0.0);
            max_positive = max_positive.max(positive);
            max_negative = max_negative.min(negative);
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\ntarget = {:.6}\nk = {:.6}\ncusum_pos = {max_positive:.6}\ncusum_neg = {max_negative:.6}",
                values.len(),
                self.target,
                self.k
            ),
        );
        Ok(())
    }
}

/// EWMA 指数加权移动平均 App。
pub struct EwmaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 平滑系数。
    pub lambda: f64,
}

impl EwmaApp {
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
            lambda: 0.2,
        }
    }
}

impl Default for EwmaApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for EwmaApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.ewma"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "EWMA"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "指数加权移动平均"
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
        if values.is_empty() {
            return Err("EWMA requires data".into());
        }
        let lambda = self.lambda.clamp(0.0, 1.0);
        let mut current = values[0];
        for value in values.iter().copied().skip(1) {
            current = lambda * value + (1.0 - lambda) * current;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nlambda = {lambda:.4}\nfinal = {current:.6}",
                values.len()
            ),
        );
        Ok(())
    }
}

/// Z-score 标准化 App。
pub struct StandardizeApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl StandardizeApp {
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

impl Default for StandardizeApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for StandardizeApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.standardize"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Standardize"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Z-score 标准化"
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
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let mean = finite.iter().sum::<f64>() / finite.len() as f64;
        let variance = finite
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / finite.len() as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let min = finite
            .iter()
            .map(|value| (value - mean) / sd)
            .fold(f64::INFINITY, f64::min);
        let max = finite
            .iter()
            .map(|value| (value - mean) / sd)
            .fold(f64::NEG_INFINITY, f64::max);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmean = {mean:.6}\nsd = {sd:.6}\nz range = [{min:.6}, {max:.6}]",
                finite.len()
            ),
        );
        Ok(())
    }
}

/// 最小-最大归一化 App。
pub struct NormalizeApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl NormalizeApp {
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

impl Default for NormalizeApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for NormalizeApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.normalize"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Normalize"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "最小-最大归一化"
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
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let min = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let max = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let range = max - min;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmin = {min:.6}\nmax = {max:.6}\nrange = {range:.6}",
                finite.len()
            ),
        );
        Ok(())
    }
}

/// 过程能力 Cpk App。
pub struct CpkApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 规格下限。
    pub lower: f64,
    /// 规格上限。
    pub upper: f64,
}

impl CpkApp {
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
            lower: 0.0,
            upper: 1.0,
        }
    }
}

impl Default for CpkApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CpkApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.cpk"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Process Capability"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "计算 Cp / Cpk"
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
            return Err("Cpk requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (values.len() - 1) as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let cp = (self.upper - self.lower) / (6.0 * sd);
        let cpk = ((self.upper - mean) / (3.0 * sd)).min((mean - self.lower) / (3.0 * sd));
        context.push_result(
            self.id(),
            self.name(),
            format!("mean = {mean:.6}\nsd = {sd:.6}\nCp = {cp:.6}\nCpk = {cpk:.6}"),
        );
        Ok(())
    }
}
