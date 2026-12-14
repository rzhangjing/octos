//! 三维位置、协方差和马氏距离等基础数学。

use crate::TrackError;

/// 三维向量。
pub type Vector3 = [f64; 3];

/// 三维协方差矩阵。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Covariance3 {
    /// 行优先矩阵。
    pub m: [[f64; 3]; 3],
}

impl Covariance3 {
    /// 全零协方差。
    pub const fn zero() -> Self {
        Self { m: [[0.0; 3]; 3] }
    }

    /// 单位协方差乘以统一方差。
    pub fn identity(variance: f64) -> Self {
        Self {
            m: [
                [variance, 0.0, 0.0],
                [0.0, variance, 0.0],
                [0.0, 0.0, variance],
            ],
        }
    }

    /// 对角协方差。
    pub fn diagonal(diagonal: Vector3) -> Self {
        Self {
            m: [
                [diagonal[0], 0.0, 0.0],
                [0.0, diagonal[1], 0.0],
                [0.0, 0.0, diagonal[2]],
            ],
        }
    }

    /// 迹。
    pub fn trace(&self) -> f64 {
        self.m[0][0] + self.m[1][1] + self.m[2][2]
    }

    /// 行列式。
    pub fn determinant(&self) -> f64 {
        let a = self.m;
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    }

    /// 对称化，消除数值累积造成的微小非对称。
    pub fn symmetrize(&self) -> Self {
        let a = self.m;
        Self {
            m: [
                [
                    a[0][0],
                    (a[0][1] + a[1][0]) * 0.5,
                    (a[0][2] + a[2][0]) * 0.5,
                ],
                [
                    (a[1][0] + a[0][1]) * 0.5,
                    a[1][1],
                    (a[1][2] + a[2][1]) * 0.5,
                ],
                [
                    (a[2][0] + a[0][2]) * 0.5,
                    (a[2][1] + a[1][2]) * 0.5,
                    a[2][2],
                ],
            ],
        }
    }

    /// 加法。
    pub fn add(&self, other: &Self) -> Self {
        let mut out = Self::zero();
        for i in 0..3 {
            for j in 0..3 {
                out.m[i][j] = self.m[i][j] + other.m[i][j];
            }
        }
        out
    }

    /// 减法。
    pub fn sub(&self, other: &Self) -> Self {
        let mut out = Self::zero();
        for i in 0..3 {
            for j in 0..3 {
                out.m[i][j] = self.m[i][j] - other.m[i][j];
            }
        }
        out
    }

    /// 数乘。
    pub fn scale(&self, factor: f64) -> Self {
        let mut out = *self;
        for i in 0..3 {
            for j in 0..3 {
                out.m[i][j] *= factor;
            }
        }
        out
    }

    /// 协方差乘向量。
    pub fn mul_vec(&self, vector: Vector3) -> Vector3 {
        [
            self.m[0][0] * vector[0] + self.m[0][1] * vector[1] + self.m[0][2] * vector[2],
            self.m[1][0] * vector[0] + self.m[1][1] * vector[1] + self.m[1][2] * vector[2],
            self.m[2][0] * vector[0] + self.m[2][1] * vector[1] + self.m[2][2] * vector[2],
        ]
    }

    /// 求逆；对接近奇异的矩阵先加小正则项。
    pub fn inverse(&self) -> Result<Self, TrackError> {
        let det = self.determinant();
        if det.is_finite() && det.abs() > 1e-12 {
            return Ok(self.inverse_unchecked(det));
        }
        let regularized = self.add(&Self::identity(1e-3));
        let det = regularized.determinant();
        if det.is_finite() && det.abs() > 1e-15 {
            return Ok(regularized.inverse_unchecked(det));
        }
        Err(TrackError::SingularCovariance)
    }

    fn inverse_unchecked(&self, det: f64) -> Self {
        let a = self.m;
        let inv_det = 1.0 / det;
        let mut out = Self::zero();
        out.m[0][0] = (a[1][1] * a[2][2] - a[1][2] * a[2][1]) * inv_det;
        out.m[0][1] = (a[0][2] * a[2][1] - a[0][1] * a[2][2]) * inv_det;
        out.m[0][2] = (a[0][1] * a[1][2] - a[0][2] * a[1][1]) * inv_det;
        out.m[1][0] = (a[1][2] * a[2][0] - a[1][0] * a[2][2]) * inv_det;
        out.m[1][1] = (a[0][0] * a[2][2] - a[0][2] * a[2][0]) * inv_det;
        out.m[1][2] = (a[0][2] * a[1][0] - a[0][0] * a[1][2]) * inv_det;
        out.m[2][0] = (a[1][0] * a[2][1] - a[1][1] * a[2][0]) * inv_det;
        out.m[2][1] = (a[0][1] * a[2][0] - a[0][0] * a[2][1]) * inv_det;
        out.m[2][2] = (a[0][0] * a[1][1] - a[0][1] * a[1][0]) * inv_det;
        out.symmetrize()
    }
}

/// 向量加法。
pub fn add(a: Vector3, b: Vector3) -> Vector3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// 向量减法。
pub fn sub(a: Vector3, b: Vector3) -> Vector3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// 向量数乘。
pub fn scale(a: Vector3, factor: f64) -> Vector3 {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}

/// 点积。
pub fn dot(a: Vector3, b: Vector3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 模长。
pub fn norm(a: Vector3) -> f64 {
    dot(a, a).sqrt()
}

/// 马氏距离平方。
pub fn mahalanobis_squared(delta: Vector3, covariance_inverse: &Covariance3) -> f64 {
    dot(delta, covariance_inverse.mul_vec(delta)).max(0.0)
}

/// 用速度把状态位置外推到指定时间。
pub fn predict_position(state: &crate::FusionState, time: f64) -> Vector3 {
    add(state.position, scale(state.velocity, time - state.time))
}

/// 航向角，单位弧度；只使用水平分量。
pub fn heading(velocity: Vector3) -> f64 {
    velocity[1].atan2(velocity[0])
}

/// 航向差的绝对值，折叠到 `[0, π]`。
pub fn heading_difference(a: Vector3, b: Vector3) -> f64 {
    let mut difference = (heading(a) - heading(b)).abs();
    let pi = std::f64::consts::PI;
    while difference > pi {
        difference = (difference - 2.0 * pi).abs();
    }
    difference
}

/// 矩阵乘法，测试和融合内部使用。
pub fn multiply(a: &Covariance3, b: &Covariance3) -> Covariance3 {
    let mut out = Covariance3::zero();
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                out.m[i][j] += a.m[i][k] * b.m[k][j];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_round_trip() {
        let covariance = Covariance3 {
            m: [[4.0, 1.0, 0.0], [1.0, 3.0, 1.0], [0.0, 1.0, 2.0]],
        };
        let inverse = covariance.inverse().unwrap();
        let product = crate::math::multiply(&covariance, &inverse);
        for i in 0..3 {
            for j in 0..3 {
                let expected = if i == j { 1.0 } else { 0.0 };
                assert!((product.m[i][j] - expected).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn singular_covariance_is_regularized() {
        let covariance = Covariance3::zero();
        assert!(covariance.inverse().is_ok());
    }

    #[test]
    fn mahalanobis_is_zero_for_zero_delta() {
        let inverse = Covariance3::identity(2.0);
        assert_eq!(mahalanobis_squared([0.0; 3], &inverse), 0.0);
    }

    #[test]
    fn heading_difference_is_folded() {
        let a = [1.0, 0.0, 0.0];
        let b = [-1.0, 0.0, 0.0];
        assert!((heading_difference(a, b) - std::f64::consts::PI).abs() < 1e-9);
    }
}
