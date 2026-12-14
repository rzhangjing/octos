//! 协方差交叉（CI）与已知互相关（BSC）融合。

use track_core::math::{add, predict_position, scale, sub};
use track_core::{Covariance3, FusionState, TrackError};

/// 融合参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FusionEngine {
    /// CI 权重，`0.5` 表示两个输入等权。
    pub omega: f64,
    /// 输入没有协方差时使用的固定先验协方差。
    pub covariance: Covariance3,
}

impl Default for FusionEngine {
    fn default() -> Self {
        Self {
            omega: 0.5,
            covariance: Covariance3::identity(100.0),
        }
    }
}

impl FusionEngine {
    /// 创建融合引擎并校验权重。
    pub fn new(omega: f64) -> Result<Self, TrackError> {
        if !(0.0..=1.0).contains(&omega) {
            return Err(TrackError::InvalidConfig(
                "fusion omega must be in [0,1]".into(),
            ));
        }
        Ok(Self {
            omega,
            covariance: Covariance3::identity(100.0),
        })
    }

    /// 创建融合引擎并指定固定先验协方差。
    pub fn with_covariance(omega: f64, covariance: Covariance3) -> Result<Self, TrackError> {
        let mut engine = Self::new(omega)?;
        engine.covariance = covariance;
        Ok(engine)
    }

    /// 使用配置权重进行 CI 融合。
    pub fn fuse(&self, a: &FusionState, b: &FusionState) -> Result<FusionState, TrackError> {
        self.fuse_weighted(a, b, self.omega)
    }

    /// 指定权重的 CI 融合。
    pub fn fuse_weighted(
        &self,
        a: &FusionState,
        b: &FusionState,
        omega: f64,
    ) -> Result<FusionState, TrackError> {
        if !(0.0..=1.0).contains(&omega) {
            return Err(TrackError::InvalidConfig(
                "CI omega must be in [0,1]".into(),
            ));
        }
        let a_inv = self.covariance.inverse()?;
        let b_inv = self.covariance.inverse()?;
        let information = a_inv.scale(omega).add(&b_inv.scale(1.0 - omega));
        let covariance = information.inverse()?.symmetrize();
        let weighted_a = a_inv.mul_vec(a.position);
        let weighted_b = b_inv.mul_vec(b.position);
        let position = covariance.mul_vec(add(
            scale(weighted_a, omega),
            scale(weighted_b, 1.0 - omega),
        ));
        let velocity = add(scale(a.velocity, omega), scale(b.velocity, 1.0 - omega));
        Ok(FusionState::new(b.time.max(a.time), position, velocity))
    }

    /// 已知互协方差的 BSC 融合。
    ///
    /// `cross_covariance = Cov(a,b)`；要求互协方差与两个边缘协方差一致。
    pub fn fuse_bsc(
        &self,
        a: &FusionState,
        b: &FusionState,
        cross_covariance: &Covariance3,
    ) -> Result<FusionState, TrackError> {
        let reference_time = a.time.max(b.time);
        let a_position = predict_position(a, reference_time);
        let b_position = predict_position(b, reference_time);
        let cross = *cross_covariance;
        let cross_t = transpose(&cross);
        let sum = self
            .covariance
            .add(&self.covariance)
            .sub(&cross)
            .sub(&cross_t);
        let sum_inv = sum.inverse()?;
        let left = self.covariance.sub(&cross);
        let gain = multiply(&left, &sum_inv);
        let delta = sub(b_position, a_position);
        let position = add(a_position, gain.mul_vec(delta));
        Ok(FusionState::new(b.time.max(a.time), position, b.velocity))
    }

    /// 对一个融合航迹追加一帧成员状态。
    pub fn fuse_into(
        &self,
        fused: &mut track_core::FusedTrack,
        member: &FusionState,
        omega: f64,
    ) -> Result<(), TrackError> {
        let next = self.fuse_weighted(&fused.state, member, omega)?;
        fused.push_history(next);
        Ok(())
    }
}

/// 协方差转置。
pub fn transpose(matrix: &Covariance3) -> Covariance3 {
    let m = matrix.m;
    Covariance3 {
        m: [
            [m[0][0], m[1][0], m[2][0]],
            [m[0][1], m[1][1], m[2][1]],
            [m[0][2], m[1][2], m[2][2]],
        ],
    }
}

/// 矩阵乘法，BSC 使用。
pub fn multiply(a: &Covariance3, b: &Covariance3) -> Covariance3 {
    track_core::math::multiply(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{Covariance3, FusionState};

    fn state(x: f64) -> FusionState {
        FusionState::new(0.0, [x, 0.0, 0.0], [0.0; 3])
    }

    #[test]
    fn ci_position_is_between_inputs() {
        let engine = FusionEngine::default();
        let fused = engine.fuse(&state(0.0), &state(10.0)).unwrap();
        assert!((fused.position[0] - 5.0).abs() < 1e-9);
    }

    #[test]
    fn ci_uses_equal_information_for_equal_covariance() {
        let engine = FusionEngine::default();
        let fused = engine.fuse(&state(0.0), &state(8.0)).unwrap();
        assert!((fused.position[0] - 4.0).abs() < 1e-9);
    }

    #[test]
    fn bsc_matches_ci_for_zero_cross_covariance() {
        let engine = FusionEngine::default();
        let a = state(0.0);
        let b = state(8.0);
        let bsc = engine.fuse_bsc(&a, &b, &Covariance3::zero()).unwrap();
        assert!((bsc.position[0] - 4.0).abs() < 1e-9);
    }

    #[test]
    fn invalid_omega_is_rejected() {
        assert!(FusionEngine::new(1.2).is_err());
    }
}
