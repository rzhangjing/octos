//! 候选边特征提取。

use track_core::math::{heading_difference, norm};
use track_core::{PairFeatures, TrackSummary};

use crate::gate::PairGate;
use crate::summary::keyframe_hausdorff;

/// 从两条摘要和门限结果生成成对特征。
pub fn extract_pair_features(
    left: &TrackSummary,
    right: &TrackSummary,
    gate: &PairGate,
    local_density: f64,
    candidate_count: f64,
    position_scale_m: f64,
    velocity_scale_mps: f64,
) -> PairFeatures {
    let shape = keyframe_hausdorff(&left.keyframes, &right.keyframes);
    PairFeatures {
        d2_ci: gate.d2_ci,
        logdet_ci: gate.logdet_ci,
        gate_ratio: gate.gate_ratio,
        position_delta: gate.position_delta / position_scale_m,
        velocity_delta: gate.velocity_delta / velocity_scale_mps,
        heading_delta: heading_difference(left.velocity, right.velocity),
        speed_delta: (norm(left.velocity) - norm(right.velocity)).abs() / velocity_scale_mps,
        time_gap: gate.time_gap,
        shape_distance: if shape.is_finite() {
            shape / position_scale_m
        } else {
            10.0
        },
        source_overlap: if left.source == right.source {
            1.0
        } else {
            0.0
        },
        local_density,
        candidate_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{FusionState, SourceId, TrackId};

    fn summary(x: f64) -> TrackSummary {
        let state = FusionState::new(0.0, [x, 0.0, 0.0], [1.0, 0.0, 0.0]);
        TrackSummary {
            id: TrackId(1),
            source: SourceId(1),
            time: 0.0,
            position: state.position,
            velocity: state.velocity,
            keyframes: vec![state],
            point_count: 1,
        }
    }

    fn gate() -> PairGate {
        PairGate {
            d2_ci: 0.0,
            logdet_ci: 0.0,
            gate_ratio: 0.0,
            time_gap: 0.0,
            position_delta: 0.0,
            velocity_delta: 0.0,
        }
    }

    #[test]
    fn density_and_source_are_extracted() {
        let features = extract_pair_features(
            &summary(0.0),
            &summary(0.0),
            &gate(),
            2.0,
            3.0,
            1_000.0,
            100.0,
        );
        assert_eq!(features.local_density, 2.0);
        assert_eq!(features.candidate_count, 3.0);
        assert_eq!(features.source_overlap, 1.0);
    }

    #[test]
    fn geometry_only_features_are_finite() {
        let features = extract_pair_features(
            &summary(0.0),
            &summary(10.0),
            &gate(),
            1.0,
            1.0,
            1_000.0,
            100.0,
        );
        assert!(features.position_delta.is_finite());
        assert!(features.velocity_delta.is_finite());
        assert!(features.shape_distance.is_finite());
    }
}
