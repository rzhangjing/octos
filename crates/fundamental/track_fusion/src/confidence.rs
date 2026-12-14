//! 融合置信度。

use track_core::{FusedTrack, Membership};

/// 成员最小 q，作为融合航迹置信度。
pub fn cluster_confidence(members: &[Membership]) -> f64 {
    members
        .iter()
        .map(|member| member.q)
        .fold(f64::INFINITY, f64::min)
}

/// 更新融合航迹的置信度。
pub fn refresh_confidence(fused: &mut FusedTrack) {
    fused.confidence = cluster_confidence(&fused.members);
}

/// 成员 q 的几何平均，供诊断使用。
pub fn geometric_mean_q(members: &[Membership]) -> f64 {
    if members.is_empty() {
        return 0.0;
    }
    let log_sum: f64 = members
        .iter()
        .map(|member| member.q.clamp(1e-9, 1.0).ln())
        .sum();
    (log_sum / members.len() as f64).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{FusedId, MembershipStatus, SourceId, TrackId};

    fn member(q: f64) -> Membership {
        Membership {
            fused_id: FusedId(1),
            source: SourceId(1),
            track_id: TrackId(1),
            q,
            weight: 1.0,
            status: MembershipStatus::Accepted,
            time: 0.0,
        }
    }

    #[test]
    fn confidence_uses_minimum_q() {
        assert_eq!(cluster_confidence(&[member(0.9), member(0.8)]), 0.8);
    }

    #[test]
    fn geometric_mean_is_between_inputs() {
        let mean = geometric_mean_q(&[member(0.9), member(0.4)]);
        assert!(mean > 0.4 && mean < 0.9);
    }
}
