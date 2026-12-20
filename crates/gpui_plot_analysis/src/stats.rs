//! 描述性统计。

/// 描述性统计结果。
#[derive(Clone, Debug, PartialEq)]
pub struct DescriptiveStats {
    /// 样本数。
    pub count: usize,
    /// 最小值。
    pub min: f64,
    /// 最大值。
    pub max: f64,
    /// 均值。
    pub mean: f64,
    /// 中位数。
    pub median: f64,
    /// 方差。
    pub variance: f64,
    /// 标准差。
    pub std_dev: f64,
    /// 标准误。
    pub std_error: f64,
}

/// 描述性统计。
/// 输入：`values`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn describe(values: &[f64]) -> Option<DescriptiveStats> {
    let values = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect::<Vec<_>>();
    let count = values.len();
    if count == 0 {
        return None;
    }
    let mean = values.iter().sum::<f64>() / count as f64;
    let variance = if count > 1 {
        values
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f64>()
            / (count - 1) as f64
    } else {
        0.0
    };
    let mut sorted = values;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let min = sorted[0];
    let max = sorted[count - 1];
    let median = quantile_sorted(&sorted, 0.5).unwrap_or(mean);
    Some(DescriptiveStats {
        count,
        min,
        max,
        mean,
        median,
        variance,
        std_dev: variance.sqrt(),
        std_error: (variance / count as f64).sqrt(),
    })
}

/// 计算分位数，输入可未排序。
/// 输入：`values`、`q`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn quantile(values: &[f64], q: f64) -> Option<f64> {
    let mut sorted = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect::<Vec<_>>();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    quantile_sorted(&sorted, q)
}

/// 样本协方差；仅使用两个序列都有限的配对。
/// 输入：`x`、`y`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn covariance(x: &[f64], y: &[f64]) -> Option<f64> {
    let pairs = x
        .iter()
        .copied()
        .zip(y.iter().copied())
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .collect::<Vec<_>>();
    if pairs.len() < 2 {
        return None;
    }
    let mean_x = pairs.iter().map(|(a, _)| *a).sum::<f64>() / pairs.len() as f64;
    let mean_y = pairs.iter().map(|(_, b)| *b).sum::<f64>() / pairs.len() as f64;
    Some(
        pairs
            .iter()
            .map(|(a, b)| (a - mean_x) * (b - mean_y))
            .sum::<f64>()
            / (pairs.len() - 1) as f64,
    )
}

/// Pearson 相关系数。
/// 输入：`x`、`y`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn correlation(x: &[f64], y: &[f64]) -> Option<f64> {
    let pairs = x
        .iter()
        .copied()
        .zip(y.iter().copied())
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .collect::<Vec<_>>();
    if pairs.len() < 2 {
        return None;
    }
    let mean_x = pairs.iter().map(|(a, _)| *a).sum::<f64>() / pairs.len() as f64;
    let mean_y = pairs.iter().map(|(_, b)| *b).sum::<f64>() / pairs.len() as f64;
    let numerator = pairs
        .iter()
        .map(|(a, b)| (a - mean_x) * (b - mean_y))
        .sum::<f64>();
    let denominator = (pairs
        .iter()
        .map(|(a, _)| (a - mean_x) * (a - mean_x))
        .sum::<f64>()
        * pairs
            .iter()
            .map(|(_, b)| (b - mean_y) * (b - mean_y))
            .sum::<f64>())
    .sqrt();
    if denominator <= f64::EPSILON {
        None
    } else {
        Some((numerator / denominator).clamp(-1.0, 1.0))
    }
}

/// 功能：分位数sorted（`quantile_sorted`）。
/// 输入：`sorted`、`q`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn quantile_sorted(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    if sorted.len() == 1 {
        return Some(sorted[0]);
    }
    let position = (sorted.len() - 1) as f64 * q.clamp(0.0, 1.0);
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let fraction = position - lower as f64;
    Some(sorted[lower] * (1.0 - fraction) + sorted[upper] * fraction)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `descriptive_statistics` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn descriptive_statistics() {
        let stats = describe(&[1.0, 2.0, 3.0, 4.0]).unwrap();
        assert_eq!(stats.count, 4);
        assert_eq!(stats.min, 1.0);
        assert_eq!(stats.max, 4.0);
        assert_eq!(stats.mean, 2.5);
        assert_eq!(stats.median, 2.5);
    }

    /// 功能：验证 `quantile_uses_linear_interpolation` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn quantile_uses_linear_interpolation() {
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.5), Some(2.5));
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.25), Some(1.75));
    }

    /// 功能：验证 `covariance_and_correlation` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn covariance_and_correlation() {
        let x = [1.0, 2.0, 3.0, 4.0];
        let y = [2.0, 4.0, 6.0, 8.0];
        assert!((covariance(&x, &y).unwrap() - 3.333_333_333_333_333).abs() < 1e-9);
        assert!((correlation(&x, &y).unwrap() - 1.0).abs() < 1e-9);
    }
}
