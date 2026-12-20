//! 线性与多项式最小二乘拟合。

/// 线性拟合结果。
#[derive(Clone, Debug)]
pub struct LinearFit {
    /// 斜率。
    pub slope: f64,
    /// 截距。
    pub intercept: f64,
    /// 决定系数 R²。
    pub r_squared: f64,
    /// 残差。
    pub residuals: Vec<f64>,
}

impl LinearFit {
    /// 预测值。
    /// 输入：`self`、`x`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn predict(&self, x: f64) -> f64 {
        self.slope * x + self.intercept
    }
}

/// 线性最小二乘拟合 y = slope * x + intercept。
/// 输入：`x`、`y`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn linear(x: &[f64], y: &[f64]) -> Option<LinearFit> {
    let count = x.len().min(y.len());
    if count < 2 {
        return None;
    }
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    let mut sum_xx = 0.0;
    let mut sum_xy = 0.0;
    for index in 0..count {
        let x_value = x[index];
        let y_value = y[index];
        if !x_value.is_finite() || !y_value.is_finite() {
            continue;
        }
        sum_x += x_value;
        sum_y += y_value;
        sum_xx += x_value * x_value;
        sum_xy += x_value * y_value;
    }
    let denominator = count as f64 * sum_xx - sum_x * sum_x;
    if denominator.abs() < 1e-12 {
        return None;
    }
    let slope = (count as f64 * sum_xy - sum_x * sum_y) / denominator;
    let intercept = (sum_y - slope * sum_x) / count as f64;
    let residuals = (0..count)
        .map(|index| y[index] - (slope * x[index] + intercept))
        .collect::<Vec<_>>();
    let mean_y = sum_y / count as f64;
    let total = (0..count)
        .map(|index| (y[index] - mean_y) * (y[index] - mean_y))
        .sum::<f64>();
    let residual = residuals.iter().map(|value| value * value).sum::<f64>();
    let r_squared = if total > 0.0 {
        1.0 - residual / total
    } else {
        1.0
    };
    Some(LinearFit {
        slope,
        intercept,
        r_squared,
        residuals,
    })
}

/// 多项式拟合结果；`coefficients[0]` 为常数项。
#[derive(Clone, Debug)]
pub struct PolynomialFit {
    /// 系数，按升幂排列。
    pub coefficients: Vec<f64>,
    /// 决定系数。
    pub r_squared: f64,
    /// 残差。
    pub residuals: Vec<f64>,
}

impl PolynomialFit {
    /// 计算多项式值。
    /// 输入：`self`、`x`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn predict(&self, x: f64) -> f64 {
        self.coefficients
            .iter()
            .rev()
            .fold(0.0, |value, coefficient| value * x + coefficient)
    }
}

/// 多项式最小二乘拟合。
/// 输入：`x`、`y`、`degree`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn polynomial(x: &[f64], y: &[f64], degree: usize) -> Option<PolynomialFit> {
    let count = x.len().min(y.len());
    if count == 0 || degree > count.saturating_sub(1) {
        return None;
    }
    let size = degree + 1;
    let mut matrix = vec![vec![0.0; size + 1]; size];
    for row in 0..size {
        for column in 0..size {
            matrix[row][column] = (0..count)
                .map(|index| x[index].powi((row + column) as i32))
                .sum();
        }
        matrix[row][size] = (0..count)
            .map(|index| y[index] * x[index].powi(row as i32))
            .sum();
    }
    let coefficients = solve(matrix)?;
    let residuals = (0..count)
        .map(|index| {
            let prediction = coefficients
                .iter()
                .rev()
                .fold(0.0, |value, coefficient| value * x[index] + coefficient);
            y[index] - prediction
        })
        .collect::<Vec<_>>();
    let mean_y = y[..count].iter().sum::<f64>() / count as f64;
    let total = (0..count)
        .map(|index| (y[index] - mean_y) * (y[index] - mean_y))
        .sum::<f64>();
    let residual = residuals.iter().map(|value| value * value).sum::<f64>();
    let r_squared = if total > 0.0 {
        1.0 - residual / total
    } else {
        1.0
    };
    Some(PolynomialFit {
        coefficients,
        r_squared,
        residuals,
    })
}

/// 非线性拟合结果。
#[derive(Clone, Debug)]
pub struct NonlinearFit {
    /// 拟合参数。
    pub params: Vec<f64>,
    /// 决定系数。
    pub r_squared: f64,
    /// 残差。
    pub residuals: Vec<f64>,
}

/// 高斯峰拟合：baseline + amplitude * exp(-0.5 * ((x - center) / sigma)^2)。
/// 输入：`x`、`y`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn gaussian(x: &[f64], y: &[f64]) -> Option<NonlinearFit> {
    let initial = peak_initial(x, y)?;
    fit_nonlinear(x, y, initial, gaussian_model)
}

/// Lorentzian 峰拟合：baseline + amplitude / (1 + ((x - center) / gamma)^2)。
/// 输入：`x`、`y`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn lorentzian(x: &[f64], y: &[f64]) -> Option<NonlinearFit> {
    let initial = peak_initial(x, y)?;
    fit_nonlinear(x, y, initial, lorentzian_model)
}

/// 计算高斯模型。
/// 输入：`x`、`params`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn gaussian_model(x: f64, params: &[f64]) -> f64 {
    if params.len() < 4 || params[2].abs() <= 1e-12 {
        return 0.0;
    }
    let z = (x - params[1]) / params[2];
    params[3] + params[0] * (-0.5 * z * z).exp()
}

/// 计算 Lorentzian 模型。
/// 输入：`x`、`params`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn lorentzian_model(x: f64, params: &[f64]) -> f64 {
    if params.len() < 4 || params[2].abs() <= 1e-12 {
        return 0.0;
    }
    let z = (x - params[1]) / params[2];
    params[3] + params[0] / (1.0 + z * z)
}

/// 功能：峰值initial（`peak_initial`）。
/// 输入：`x`、`y`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn peak_initial(x: &[f64], y: &[f64]) -> Option<[f64; 4]> {
    let count = x.len().min(y.len());
    if count < 4 {
        return None;
    }
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut max_index = 0;
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    for index in 0..count {
        if !x[index].is_finite() || !y[index].is_finite() {
            continue;
        }
        min_y = min_y.min(y[index]);
        if y[index] > max_y {
            max_y = y[index];
            max_index = index;
        }
        min_x = min_x.min(x[index]);
        max_x = max_x.max(x[index]);
    }
    if !min_y.is_finite() || !max_y.is_finite() || max_y <= min_y {
        return None;
    }
    let center = x[max_index];
    let width = ((max_x - min_x) / 4.0).max(1e-6);
    Some([max_y - min_y, center, width, min_y])
}

/// 功能：拟合nonlinear（`fit_nonlinear`）。
/// 输入：无。
/// 返回：无返回值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn fit_nonlinear(
    x: &[f64],
    y: &[f64],
    initial: [f64; 4],
    model: fn(f64, &[f64]) -> f64,
) -> Option<NonlinearFit> {
    let count = x.len().min(y.len());
    if count < 4 {
        return None;
    }
    let params = initial.to_vec();
    let mut params = params;
    let mut lambda = 1e-3;
    let mut current_sse = sse(x, y, &params, model);
    for _ in 0..100 {
        let jacobian = jacobian(x, y, &params, model);
        let mut normal = vec![vec![0.0; 4]; 4];
        let mut rhs = vec![0.0; 4];
        for row in 0..4 {
            normal[row][row] += lambda;
            for column in 0..4 {
                for index in 0..count {
                    normal[row][column] += jacobian[index][row] * jacobian[index][column];
                }
            }
            for index in 0..count {
                rhs[row] -= jacobian[index][row] * (model(x[index], &params) - y[index]);
            }
        }
        let delta = solve_system(normal, rhs)?;
        let mut next = params.clone();
        for (value, step) in next.iter_mut().zip(delta.iter().copied()) {
            *value += step;
        }
        next[2] = next[2].abs().max(1e-9);
        let next_sse = sse(x, y, &next, model);
        if next_sse < current_sse {
            params = next;
            current_sse = next_sse;
            lambda *= 0.5;
            if delta.iter().map(|step| step.abs()).fold(0.0_f64, f64::max) < 1e-9 {
                break;
            }
        } else {
            lambda *= 5.0;
            if lambda > 1e10 {
                break;
            }
        }
    }
    let residuals = (0..count)
        .map(|index| y[index] - model(x[index], &params))
        .collect::<Vec<_>>();
    let mean_y = y[..count].iter().sum::<f64>() / count as f64;
    let total = (0..count)
        .map(|index| (y[index] - mean_y) * (y[index] - mean_y))
        .sum::<f64>();
    let residual_sum = residuals.iter().map(|value| value * value).sum::<f64>();
    Some(NonlinearFit {
        params,
        r_squared: if total > 0.0 {
            1.0 - residual_sum / total
        } else {
            1.0
        },
        residuals,
    })
}

/// 功能：处理 sse 相关逻辑（`sse`）。
/// 输入：`x`、`y`、`params`、`model`。
/// 返回：返回 `f64`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn sse(x: &[f64], y: &[f64], params: &[f64], model: fn(f64, &[f64]) -> f64) -> f64 {
    x.iter()
        .zip(y)
        .map(|(x, y)| {
            let residual = y - model(*x, params);
            residual * residual
        })
        .sum()
}

/// 功能：处理 jacobian 相关逻辑（`jacobian`）。
/// 输入：`x`、`y`、`params`、`model`。
/// 返回：返回 `Vec<[f64; 4]>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn jacobian(x: &[f64], y: &[f64], params: &[f64], model: fn(f64, &[f64]) -> f64) -> Vec<[f64; 4]> {
    let mut result = Vec::with_capacity(x.len().min(y.len()));
    for index in 0..x.len().min(y.len()) {
        let mut row = [0.0; 4];
        for parameter in 0..4 {
            let step = 1e-6 * params[parameter].abs().max(1.0);
            let mut forward = params.to_vec();
            forward[parameter] += step;
            row[parameter] = (model(x[index], &forward) - model(x[index], params)) / step;
        }
        result.push(row);
    }
    result
}

/// 功能：处理 solve 相关逻辑（`solve`）。
/// 输入：`matrix`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn solve(mut matrix: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let size = matrix.len();
    for column in 0..size {
        let mut pivot = column;
        for row in column + 1..size {
            if matrix[row][column].abs() > matrix[pivot][column].abs() {
                pivot = row;
            }
        }
        if matrix[pivot][column].abs() < 1e-12 {
            return None;
        }
        matrix.swap(column, pivot);
        let divisor = matrix[column][column];
        for value in &mut matrix[column][column..] {
            *value /= divisor;
        }
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            if factor == 0.0 {
                continue;
            }
            for index in column..=size {
                matrix[row][index] -= factor * matrix[column][index];
            }
        }
    }
    Some((0..size).map(|row| matrix[row][size]).collect())
}

/// 功能：处理 solve_system 相关逻辑（`solve_system`）。
/// 输入：`matrix`、`rhs`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn solve_system(mut matrix: Vec<Vec<f64>>, mut rhs: Vec<f64>) -> Option<Vec<f64>> {
    let size = matrix.len();
    for column in 0..size {
        let mut pivot = column;
        for row in column + 1..size {
            if matrix[row][column].abs() > matrix[pivot][column].abs() {
                pivot = row;
            }
        }
        if matrix[pivot][column].abs() < 1e-18 {
            return None;
        }
        matrix.swap(column, pivot);
        rhs.swap(column, pivot);
        let divisor = matrix[column][column];
        for index in column..size {
            matrix[column][index] /= divisor;
        }
        rhs[column] /= divisor;
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            if factor == 0.0 {
                continue;
            }
            for index in column..size {
                matrix[row][index] -= factor * matrix[column][index];
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    Some(rhs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `linear_fit_recovers_line` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn linear_fit_recovers_line() {
        let x = vec![0.0, 1.0, 2.0, 3.0];
        let y = vec![1.0, 3.0, 5.0, 7.0];
        let fit = linear(&x, &y).unwrap();
        assert!((fit.slope - 2.0).abs() < 1e-9);
        assert!((fit.intercept - 1.0).abs() < 1e-9);
        assert!((fit.r_squared - 1.0).abs() < 1e-9);
    }

    /// 功能：验证 `polynomial_fit_recovers_quadratic` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn polynomial_fit_recovers_quadratic() {
        let x = vec![-2.0, -1.0, 0.0, 1.0, 2.0];
        let y = x
            .iter()
            .map(|value| value * value + 2.0)
            .collect::<Vec<_>>();
        let fit = polynomial(&x, &y, 2).unwrap();
        assert!((fit.predict(3.0) - 11.0).abs() < 1e-9);
    }

    /// 功能：验证 `gaussian_fit_recovers_peak` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn gaussian_fit_recovers_peak() {
        let x = (0..80).map(|index| index as f64 * 0.1).collect::<Vec<_>>();
        let y = x
            .iter()
            .map(|value| 2.0 + 4.0 * (-0.5 * ((value - 4.0) / 0.6).powi(2)).exp())
            .collect::<Vec<_>>();
        let fit = gaussian(&x, &y).unwrap();
        assert!((fit.params[0] - 4.0).abs() < 0.15);
        assert!((fit.params[1] - 4.0).abs() < 0.05);
        assert!((fit.params[3] - 2.0).abs() < 0.1);
        assert!(fit.r_squared > 0.99);
    }

    /// 功能：验证 `lorentzian_fit_recovers_peak` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn lorentzian_fit_recovers_peak() {
        let x = (0..80).map(|index| index as f64 * 0.1).collect::<Vec<_>>();
        let y = x
            .iter()
            .map(|value| 1.0 + 5.0 / (1.0 + ((value - 3.0) / 0.4).powi(2)))
            .collect::<Vec<_>>();
        let fit = lorentzian(&x, &y).unwrap();
        assert!((fit.params[1] - 3.0).abs() < 0.1);
        assert!(fit.r_squared > 0.98);
    }
}
