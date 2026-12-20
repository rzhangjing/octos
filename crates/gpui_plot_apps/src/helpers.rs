//! PlotApp 内部共享辅助函数。

use crate::prelude::*;

/// 功能：rgb转换为hsv（`rgb_to_hsv`）。
/// 输入：`r`、`g`、`b`。
/// 返回：返回 `(f32, f32, f32)`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r = r / 255.0;
    let g = g / 255.0;
    let b = b / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta <= f32::EPSILON {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let hue = hue.rem_euclid(360.0);
    let saturation = if max <= f32::EPSILON {
        0.0
    } else {
        delta / max
    };
    (hue, saturation, max)
}

/// 功能：hsv转换为rgb（`hsv_to_rgb`）。
/// 输入：`hue`、`saturation`、`value`。
/// 返回：返回 `(u8, u8, u8)`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> (u8, u8, u8) {
    let c = value * saturation;
    let x = c * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = value - c;
    let (r, g, b) = match hue {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).clamp(0.0, 255.0) as u8,
    )
}

/// 功能：执行峰值拟合（`run_peak_fit`）。
/// 输入：`context`、`workbook`、`worksheet`、`x_column`、`y_column`、`gaussian`。
/// 返回：成功时返回结果，失败时返回 PlotError。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn run_peak_fit(
    context: &mut AppRunContext,
    workbook: &str,
    worksheet: &str,
    x_column: &str,
    y_column: &str,
    gaussian: bool,
) -> Result<(), PlotError> {
    let table = find_table(&context.project, workbook, worksheet)?;
    let x = table
        .f64(x_column)
        .ok_or_else(|| format!("column not found: {x_column}"))?;
    let y = table
        .f64(y_column)
        .ok_or_else(|| format!("column not found: {y_column}"))?;
    let fit = if gaussian {
        fit::gaussian(x, y)
    } else {
        fit::lorentzian(x, y)
    }
    .ok_or_else(|| "peak fit failed".to_string())?;
    let text = format!(
        "amplitude = {:.6}\ncenter = {:.6}\nwidth = {:.6}\nbaseline = {:.6}\nR² = {:.6}",
        fit.params[0], fit.params[1], fit.params[2], fit.params[3], fit.r_squared
    );
    context.push_result(
        context_app_id(gaussian),
        if gaussian {
            "Gaussian Fit"
        } else {
            "Lorentzian Fit"
        },
        text,
    );
    Ok(())
}

/// 功能：处理 context_app_id 相关逻辑（`context_app_id`）。
/// 输入：`gaussian`。
/// 返回：返回 `&'static str`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn context_app_id(gaussian: bool) -> &'static str {
    if gaussian {
        "builtin.gaussian-fit"
    } else {
        "builtin.lorentzian-fit"
    }
}

/// 功能：处理 escape_csv 相关逻辑（`escape_csv`）。
/// 输入：`value`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// 功能：处理 escape_json 相关逻辑（`escape_json`）。
/// 输入：`value`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn escape_json(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character < '\u{20}' => {
                output.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => output.push(character),
        }
    }
    output
}

/// 功能：平均ranks（`average_ranks`）。
/// 输入：`values`。
/// 返回：返回 `Vec<f64>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn average_ranks(values: &[f64]) -> Vec<f64> {
    let mut order = (0..values.len()).collect::<Vec<_>>();
    order.sort_by(|left, right| {
        values[*left]
            .partial_cmp(&values[*right])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut ranks = vec![0.0_f64; values.len()];
    let mut index = 0;
    while index < order.len() {
        let mut end = index + 1;
        while end < order.len() && values[order[end]] == values[order[index]] {
            end += 1;
        }
        let rank = (index + end + 1) as f64 / 2.0;
        for &position in &order[index..end] {
            ranks[position] = rank;
        }
        index = end;
    }
    ranks
}

/// 功能：处理 normal_cdf 相关逻辑（`normal_cdf`）。
/// 输入：`z`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf_approx(z / std::f64::consts::SQRT_2))
}

/// 功能：处理 erf_approx 相关逻辑（`erf_approx`）。
/// 输入：`x`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

/// 功能：normal分位数（`normal_quantile`）。
/// 输入：`probability`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn normal_quantile(probability: f64) -> f64 {
    let probability = probability.clamp(1e-12, 1.0 - 1e-12);
    let mut low = -10.0_f64;
    let mut high = 10.0_f64;
    for _ in 0..100 {
        let middle = (low + high) / 2.0;
        if normal_cdf(middle) < probability {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) * 0.5
}

/// 功能：中位数值（`median_value`）。
/// 输入：`values`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn median_value(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[middle])
    } else {
        Some((values[middle - 1] + values[middle]) / 2.0)
    }
}

/// 功能：处理 squared_distance 相关逻辑（`squared_distance`）。
/// 输入：`left`、`right`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn squared_distance(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .zip(right.iter())
        .map(|(left, right)| (left - right).powi(2))
        .sum()
}

/// 功能：处理 jacobi_eigen 相关逻辑（`jacobi_eigen`）。
/// 输入：`matrix`。
/// 返回：返回 `Vec<(f64, Vec<f64>)>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn jacobi_eigen(mut matrix: Vec<Vec<f64>>) -> Vec<(f64, Vec<f64>)> {
    let n = matrix.len();
    let mut vectors = vec![vec![0.0_f64; n]; n];
    for (index, row) in vectors.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for _ in 0..100 * n * n {
        let mut p = 0;
        let mut q = 1;
        let mut maximum = 0.0_f64;
        for (row, values) in matrix.iter().enumerate() {
            for (column, value) in values.iter().enumerate().skip(row + 1) {
                if value.abs() > maximum {
                    maximum = value.abs();
                    p = row;
                    q = column;
                }
            }
        }
        if maximum <= 1e-12 {
            break;
        }
        let entry = matrix[p][q];
        let theta = (matrix[q][q] - matrix[p][p]) / (2.0 * entry);
        let sign = if theta >= 0.0 { 1.0 } else { -1.0 };
        let tangent = sign / (theta.abs() + (theta * theta + 1.0).sqrt());
        let cosine = 1.0 / (tangent * tangent + 1.0).sqrt();
        let sine = tangent * cosine;
        let diagonal_p = matrix[p][p];
        let diagonal_q = matrix[q][q];
        matrix[p][p] = diagonal_p - tangent * entry;
        matrix[q][q] = diagonal_q + tangent * entry;
        matrix[p][q] = 0.0;
        matrix[q][p] = 0.0;
        for index in 0..n {
            if index == p || index == q {
                continue;
            }
            let value_p = matrix[index][p];
            let value_q = matrix[index][q];
            let new_p = cosine * value_p - sine * value_q;
            let new_q = sine * value_p + cosine * value_q;
            matrix[index][p] = new_p;
            matrix[p][index] = new_p;
            matrix[index][q] = new_q;
            matrix[q][index] = new_q;
        }
        for row in &mut vectors {
            let value_p = row[p];
            let value_q = row[q];
            row[p] = cosine * value_p - sine * value_q;
            row[q] = sine * value_p + cosine * value_q;
        }
    }
    let mut result = (0..n)
        .map(|column| {
            let vector = (0..n).map(|row| vectors[row][column]).collect::<Vec<_>>();
            (matrix[column][column], vector)
        })
        .collect::<Vec<_>>();
    result.sort_by(|left, right| {
        right
            .0
            .partial_cmp(&left.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (_, vector) in &mut result {
        let largest = vector
            .iter()
            .copied()
            .max_by(|left, right| {
                left.abs()
                    .partial_cmp(&right.abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0.0);
        if largest < 0.0 {
            for value in vector.iter_mut() {
                *value = -*value;
            }
        }
    }
    result
}

/// 功能：处理 binomial_pmf 相关逻辑（`binomial_pmf`）。
/// 输入：`n`、`k`、`p`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn binomial_pmf(n: usize, k: usize, p: f64) -> f64 {
    let n = n as f64;
    let k = k as f64;
    let log_combination = ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0);
    (log_combination + k * p.ln() + (n - k) * (1.0 - p).ln()).exp()
}

/// 功能：处理 student_t_cdf 相关逻辑（`student_t_cdf`）。
/// 输入：`t`、`degrees`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn student_t_cdf(t: f64, degrees: f64) -> f64 {
    let x = degrees / (degrees + t * t);
    let beta = regularized_beta(x, degrees / 2.0, 0.5);
    if t >= 0.0 {
        1.0 - 0.5 * beta
    } else {
        0.5 * beta
    }
}

/// 功能：studentt分位数（`student_t_quantile`）。
/// 输入：`probability`、`degrees`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn student_t_quantile(probability: f64, degrees: f64) -> f64 {
    if probability == 0.5 {
        return 0.0;
    }
    if probability <= 0.5 {
        return -student_t_quantile(1.0 - probability, degrees);
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    while student_t_cdf(high, degrees) < probability && high < 1e6 {
        high *= 2.0;
    }
    for _ in 0..100 {
        let middle = (low + high) * 0.5;
        if student_t_cdf(middle, degrees) < probability {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) * 0.5
}

/// 功能：处理 polyval 相关逻辑（`polyval`）。
/// 输入：`coefficients`、`x`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn polyval(coefficients: &[f64], x: f64) -> f64 {
    coefficients
        .iter()
        .fold(0.0_f64, |acc, coefficient| acc * x + coefficient)
}

/// 功能：处理 shapiro_wilk_weights 相关逻辑（`shapiro_wilk_weights`）。
/// 输入：`n`。
/// 返回：返回 `Vec<f64>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn shapiro_wilk_weights(n: usize) -> Vec<f64> {
    let nh = n / 2;
    let mut weights = vec![0.0_f64; n];
    if n == 3 {
        let value = 0.5_f64.sqrt();
        weights[0] = -value;
        weights[2] = value;
        return weights;
    }
    let mut m = Vec::with_capacity(nh);
    for index in 1..=nh {
        let probability = (index as f64 - 0.375) / (n as f64 + 0.25);
        m.push(normal_quantile(probability));
    }
    let sum_m2 = 2.0 * m.iter().map(|value| value * value).sum::<f64>();
    let root_sum_m2 = sum_m2.sqrt();
    let rsn = 1.0 / (n as f64).sqrt();
    let a1 = polyval(
        &[-2.706056, 4.434685, -2.07119, -0.147981, 0.221157, 0.0],
        rsn,
    ) - m[0] / root_sum_m2;
    let mut ah = Vec::with_capacity(nh);
    if n > 5 {
        let a2 = polyval(
            &[-3.582633, 5.682633, -1.752461, -0.293762, 0.042981, 0.0],
            rsn,
        ) - m[1] / root_sum_m2;
        let factor = ((sum_m2 - 2.0 * m[0] * m[0] - 2.0 * m[1] * m[1])
            / (1.0 - 2.0 * a1 * a1 - 2.0 * a2 * a2))
            .sqrt();
        ah.push(a1);
        ah.push(a2);
        for value in m.iter().skip(2) {
            ah.push(-value / factor);
        }
    } else {
        let factor = ((sum_m2 - 2.0 * m[0] * m[0]) / (1.0 - 2.0 * a1 * a1)).sqrt();
        ah.push(a1);
        for value in m.iter().skip(1) {
            ah.push(-value / factor);
        }
    }
    for (index, value) in ah.iter().enumerate() {
        weights[index] = -value;
        weights[n - 1 - index] = *value;
    }
    weights
}

/// 功能：处理 regularized_gamma_q 相关逻辑（`regularized_gamma_q`）。
/// 输入：`a`、`x`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn regularized_gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x < a + 1.0 {
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut delta = sum;
        for _ in 0..200 {
            ap += 1.0;
            delta *= x / ap;
            sum += delta;
            if delta.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        let p = sum * (-x + a * x.ln() - ln_gamma(a)).exp();
        (1.0 - p).clamp(0.0, 1.0)
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-30;
        let mut d = 1.0 / b;
        let mut h = d;
        for index in 1..200 {
            let an = -(index as f64) * (index as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < 1e-30 {
                d = 1e-30;
            }
            c = b + an / c;
            if c.abs() < 1e-30 {
                c = 1e-30;
            }
            d = 1.0 / d;
            let factor = d * c;
            h *= factor;
            if (factor - 1.0).abs() < 1e-15 {
                break;
            }
        }
        ((-x + a * x.ln() - ln_gamma(a)).exp() * h).clamp(0.0, 1.0)
    }
}

/// 功能：处理 ln_gamma 相关逻辑（`ln_gamma`）。
/// 输入：`x`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn ln_gamma(x: f64) -> f64 {
    let coefficients = [
        76.18009172947146,
        -86.50532032941677,
        24.01409824083091,
        -1.231739572450155,
        0.1208650973866179e-2,
        -0.5395239384953e-5,
    ];
    let mut y = x;
    let mut temp = x + 5.5;
    temp -= (x + 0.5) * temp.ln();
    let mut series = 1.000000000190015;
    for coefficient in coefficients {
        y += 1.0;
        series += coefficient / y;
    }
    -temp + (2.5066282746310005 * series / x).ln()
}

/// 功能：处理 regularized_beta 相关逻辑（`regularized_beta`）。
/// 输入：`x`、`a`、`b`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let beta = ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b);
    let front = (beta + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(a, b, x) / a
    } else {
        (1.0 - front * beta_fraction(b, a, 1.0 - x) / b).clamp(0.0, 1.0)
    }
}

/// 功能：处理 beta_fraction 相关逻辑（`beta_fraction`）。
/// 输入：`a`、`b`、`x`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn beta_fraction(a: f64, b: f64, x: f64) -> f64 {
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < 1e-30 {
        d = 1e-30;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..200 {
        let m2 = 2 * m;
        let mut coefficient = m as f64 * (b - m as f64) * x / ((qam + m2 as f64) * (a + m2 as f64));
        d = 1.0 + coefficient * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + coefficient / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        h *= d * c;
        coefficient =
            -(a + m as f64) * (qab + m as f64) * x / ((a + m2 as f64) * (qap + m2 as f64));
        d = 1.0 + coefficient * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + coefficient / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        let factor = d * c;
        h *= factor;
        if (factor - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// 功能：处理 f_survival 相关逻辑（`f_survival`）。
/// 输入：`statistic`、`df1`、`df2`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn f_survival(statistic: f64, df1: f64, df2: f64) -> f64 {
    let cdf = regularized_beta(
        df1 * statistic / (df1 * statistic + df2),
        df1 / 2.0,
        df2 / 2.0,
    );
    (1.0 - cdf).clamp(0.0, 1.0)
}

/// 功能：solve线性（`solve_linear`）。
/// 输入：`matrix`、`rhs`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn solve_linear(matrix: &mut [Vec<f64>], rhs: &mut [f64]) -> Option<Vec<f64>> {
    let n = matrix.len();
    for column in 0..n {
        let pivot = (column..n).max_by(|left, right| {
            matrix[*left][column]
                .abs()
                .partial_cmp(&matrix[*right][column].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if matrix[pivot][column].abs() <= f64::EPSILON {
            return None;
        }
        matrix.swap(column, pivot);
        rhs.swap(column, pivot);
        let pivot_value = matrix[column][column];
        for row in column + 1..n {
            let factor = matrix[row][column] / pivot_value;
            matrix[row][column] = 0.0;
            for target in column + 1..n {
                matrix[row][target] -= factor * matrix[column][target];
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    let mut solution = vec![0.0_f64; n];
    for row in (0..n).rev() {
        let mut value = rhs[row];
        for column in row + 1..n {
            value -= matrix[row][column] * solution[column];
        }
        solution[row] = value / matrix[row][row];
    }
    Some(solution)
}

/// 功能：find表格（`find_table`）。
/// 输入：`project`、`workbook`、`worksheet`。
/// 返回：成功时返回结果，失败时返回 PlotError。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
pub(super) fn find_table<'a>(
    project: &'a Project,
    workbook: &str,
    worksheet: &str,
) -> Result<&'a gpui_plot_core::DataTable, PlotError> {
    let books = if workbook.is_empty() {
        project.workbooks.first().ok_or("project has no workbook")?
    } else {
        project
            .workbook(workbook)
            .ok_or_else(|| format!("workbook not found: {workbook}"))?
    };
    let sheet = if worksheet.is_empty() {
        books
            .worksheets
            .first()
            .ok_or("workbook has no worksheet")?
    } else {
        books
            .worksheet(worksheet)
            .ok_or_else(|| format!("worksheet not found: {worksheet}"))?
    };
    Ok(&sheet.table)
}
