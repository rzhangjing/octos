//! T2T 门限：CI 马氏距离 + 物理门限。

use track_core::math::{mahalanobis_squared, norm, predict_position, sub};
use track_core::{AfLamConfig, Covariance3, FusionState, TrackSummary};

/// 通过门限后的度量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairGate {
    /// CI 马氏距离平方。
    pub d2_ci: f64,
    /// CI 协方差行列式的对数。
    pub logdet_ci: f64,
    /// 门限比。
    pub gate_ratio: f64,
    /// 时间差。
    pub time_gap: f64,
    /// 位置差。
    pub position_delta: f64,
    /// 速度差。
    pub velocity_delta: f64,
}

/// 对两条摘要做门限检查。
pub fn gate_summaries(
    left: &TrackSummary,
    right: &TrackSummary,
    config: &AfLamConfig,
) -> Option<PairGate> {
    gate_states(&left.state(), &right.state(), config)
}

/// 返回时间对齐后的位置差、速度差和时间差。
pub fn aligned_kinematics(left: &FusionState, right: &FusionState) -> (f64, f64, f64) {
    let reference_time = left.time.max(right.time);
    let left_position = predict_position(left, reference_time);
    let right_position = predict_position(right, reference_time);
    (
        norm(sub(left_position, right_position)),
        norm(sub(left.velocity, right.velocity)),
        (left.time - right.time).abs(),
    )
}

/// 对两个融合状态做门限检查。
pub fn gate_states(
    left: &FusionState,
    right: &FusionState,
    config: &AfLamConfig,
) -> Option<PairGate> {
    let time_gap = (left.time - right.time).abs();
    if !time_gap.is_finite() || time_gap > config.max_time_gap_s {
        return None;
    }
    // 先外推到同一参考时刻，避免目标运动被误判成位置偏差。
    let reference_time = left.time.max(right.time);
    let left_position = predict_position(left, reference_time);
    let right_position = predict_position(right, reference_time);
    let position_delta = norm(sub(left_position, right_position));
    let velocity_delta = norm(sub(left.velocity, right.velocity));
    let prior = Covariance3::identity(config.position_variance_m2);
    let sigma = (prior.trace() * 2.0).sqrt().max(1.0);
    let physical_gate = config.max_speed_mps * time_gap + config.physical_gate_sigma * sigma;
    if position_delta > physical_gate || velocity_delta > config.max_speed_diff_mps {
        return None;
    }

    let omega = config.fusion_omega.clamp(1e-3, 1.0 - 1e-3);
    let combined = prior
        .scale(1.0 / omega)
        .add(&prior.scale(1.0 / (1.0 - omega)))
        .symmetrize();
    let inverse = combined.inverse().ok()?;
    let d2_ci = mahalanobis_squared(sub(left_position, right_position), &inverse);
    let gate = config.chi2_gate * config.gate_scale;
    if !d2_ci.is_finite() || d2_ci > gate {
        return None;
    }
    PairGate {
        d2_ci,
        logdet_ci: combined.determinant().abs().max(1e-12).ln(),
        gate_ratio: d2_ci / gate.max(1e-9),
        time_gap,
        position_delta,
        velocity_delta,
    }
    .into()
}

/// 通过门限后的特征派生。
pub fn gate_covariance(a: &Covariance3, b: &Covariance3, omega: f64) -> Covariance3 {
    a.scale(1.0 / omega)
        .add(&b.scale(1.0 / (1.0 - omega)))
        .symmetrize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> AfLamConfig {
        AfLamConfig::default()
    }

    fn state(time: f64, x: f64) -> FusionState {
        FusionState::new(time, [x, 0.0, 0.0], [1.0, 0.0, 0.0])
    }

    #[test]
    fn nearby_states_pass() {
        assert!(gate_states(&state(0.0, 0.0), &state(0.0, 3.0), &config()).is_some());
    }

    #[test]
    fn distant_states_fail() {
        assert!(gate_states(&state(0.0, 0.0), &state(0.0, 100_000.0), &config()).is_none());
    }

    #[test]
    fn large_time_gap_fails() {
        assert!(gate_states(&state(0.0, 0.0), &state(100.0, 0.0), &config()).is_none());
    }
}
