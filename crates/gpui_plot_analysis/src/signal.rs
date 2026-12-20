//! 基础信号处理。

/// 简单移动平均。
/// 输入：`values`、`window`。
/// 返回：返回 `Vec<f64>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn moving_average(values: &[f64], window: usize) -> Vec<f64> {
    if window <= 1 {
        return values.to_vec();
    }
    let half = window / 2;
    (0..values.len())
        .map(|index| {
            let start = index.saturating_sub(half);
            let end = (index + half + 1).min(values.len());
            values[start..end].iter().sum::<f64>() / (end - start) as f64
        })
        .collect()
}

/// 局部峰值；返回索引。
/// 输入：`values`、`min_height`、`min_distance`。
/// 返回：返回 `Vec<usize>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn find_peaks(values: &[f64], min_height: f64, min_distance: usize) -> Vec<usize> {
    let min_distance = min_distance.max(1);
    let mut peaks = Vec::new();
    for index in 1..values.len().saturating_sub(1) {
        let current = values[index];
        if current < min_height {
            continue;
        }
        if current > values[index - 1] && current >= values[index + 1] {
            if peaks
                .last()
                .is_none_or(|last| index - *last >= min_distance)
            {
                peaks.push(index);
            }
        }
    }
    peaks
}

/// 计算离散傅里叶变换；输出长度为 2 的幂，返回 (re, im) 列表。
/// 输入：`values`。
/// 返回：返回 `Vec<(f64, f64)>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn fft(values: &[f64]) -> Vec<(f64, f64)> {
    let size = values.len().next_power_of_two();
    let mut real = vec![0.0; size];
    let mut imag = vec![0.0; size];
    real[..values.len()].copy_from_slice(values);
    let mut reordered = 0usize;
    for index in 1..size {
        let mut bit = size >> 1;
        while reordered & bit != 0 {
            reordered ^= bit;
            bit >>= 1;
        }
        reordered ^= bit;
        if index < reordered {
            real.swap(index, reordered);
            imag.swap(index, reordered);
        }
    }
    let mut length = 2;
    while length <= size {
        for start in (0..size).step_by(length) {
            for offset in 0..length / 2 {
                let even = start + offset;
                let odd = even + length / 2;
                let angle = -2.0 * std::f64::consts::PI * offset as f64 / length as f64;
                let (wi, wr) = angle.sin_cos();
                let tr = real[odd] * wr - imag[odd] * wi;
                let ti = real[odd] * wi + imag[odd] * wr;
                real[odd] = real[even] - tr;
                imag[odd] = imag[even] - ti;
                real[even] += tr;
                imag[even] += ti;
            }
        }
        length *= 2;
    }
    real.into_iter().zip(imag).collect()
}

/// 带通/低通形式的简单阈值：保留幅度大于阈值的频率。
/// 输入：`values`、`cutoff`。
/// 返回：返回 `Vec<(f64, f64)>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn fft_low_pass(values: &[f64], cutoff: usize) -> Vec<(f64, f64)> {
    fft(values)
        .into_iter()
        .enumerate()
        .map(
            |(index, value)| {
                if index <= cutoff { value } else { (0.0, 0.0) }
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `moving_average_smooths_values` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn moving_average_smooths_values() {
        let result = moving_average(&[1.0, 2.0, 3.0, 4.0], 3);
        assert_eq!(result[0], 1.5);
        assert_eq!(result[1], 2.0);
    }

    /// 功能：验证 `peaks_finds_local_maximum` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn peaks_finds_local_maximum() {
        let peaks = find_peaks(&[0.0, 1.0, 0.0, 2.0, 0.0], 0.5, 1);
        assert_eq!(peaks, vec![1, 3]);
    }

    /// 功能：验证 `fft_has_dc_component` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn fft_has_dc_component() {
        let result = fft(&[1.0, 1.0, 1.0, 1.0]);
        assert!((result[0].0 - 4.0).abs() < 1e-9);
    }
}
