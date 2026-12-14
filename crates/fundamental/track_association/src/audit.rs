//! 融合后审计：拆分弱成员、合并重复融合航迹。

use track_core::{
    AfLamConfig, FusedStatus, FusedTrack, PairScorer, SourceId, TrackId, TrackSummary,
};
use track_fusion::{FusionEngine, refresh_confidence};

use crate::features::extract_pair_features;
use crate::gate::{aligned_kinematics, gate_states};

/// 拆分低于阈值的成员；至少保留一个成员。
pub fn split_weak_members(fused: &mut FusedTrack, split_q: f64) -> usize {
    if fused.members.len() <= 1 {
        return 0;
    }
    let original = fused.members.len();
    fused.members.retain(|member| member.q >= split_q);
    let removed = original - fused.members.len();
    if removed > 0 {
        fused.sources.clear();
        fused
            .sources
            .extend(fused.members.iter().map(|member| member.source));
        refresh_confidence(fused);
        fused.version = fused.version.wrapping_add(1);
    }
    removed
}

/// 合并来源不冲突且强关联的重复融合航迹。
pub fn merge_duplicate_fused(
    fused: &mut Vec<FusedTrack>,
    fusion: &FusionEngine,
    scorer: &dyn PairScorer,
    config: &AfLamConfig,
) -> usize {
    let mut merged = 0;
    let mut left = 0;
    while left < fused.len() {
        let mut right = left + 1;
        while right < fused.len() {
            if fused[left].sources.is_disjoint(&fused[right].sources)
                && fused[left].sources.len() + fused[right].sources.len() <= config.max_cluster_size
            {
                let left_summary = summary_of(&fused[left]);
                let right_summary = summary_of(&fused[right]);
                let scored_merge = gate_states(&fused[left].state, &fused[right].state, config)
                    .and_then(|gate| {
                        let features = extract_pair_features(
                            &left_summary,
                            &right_summary,
                            &gate,
                            0.0,
                            0.0,
                            config.position_scale_m,
                            config.velocity_scale_mps,
                        );
                        scorer.score(&features)
                    })
                    .is_some_and(|score| score >= config.match_q);
                // 两个片段的几何和运动一致，但系统偏差把马氏距离推高时，
                // 允许高置信度簇在位置容差内完成审计合并。
                let (position_delta, velocity_delta, time_gap) =
                    aligned_kinematics(&fused[left].state, &fused[right].state);
                let position_tolerance = config.audit_position_tolerance_m;
                let velocity_tolerance = config.audit_velocity_tolerance_mps;
                let bias_tolerant = position_delta <= position_tolerance
                    && velocity_delta <= velocity_tolerance
                    && time_gap <= config.max_time_gap_s
                    && fused[left].confidence.min(fused[right].confidence)
                        >= config.audit_min_confidence;
                if scored_merge || bias_tolerant {
                    merge_one(fused, fusion, left, right, config);
                    merged += 1;
                    continue;
                }
            }
            right += 1;
        }
        left += 1;
    }
    merged
}

fn merge_one(
    fused: &mut Vec<FusedTrack>,
    fusion: &FusionEngine,
    left: usize,
    right: usize,
    config: &AfLamConfig,
) {
    let right_track = fused[right].clone();
    let left_track = &mut fused[left];
    let state = fusion
        .fuse_weighted(
            &left_track.state,
            &right_track.state,
            config.audit_fusion_omega,
        )
        .unwrap_or(left_track.state);
    for mut member in right_track.members {
        member.fused_id = left_track.id;
        left_track.members.push(member);
    }
    left_track.sources.extend(right_track.sources);
    left_track.history.extend(right_track.history);
    left_track.history.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    left_track.state = state;
    refresh_confidence(left_track);
    left_track.version = left_track.version.wrapping_add(1);
    fused.remove(right);
}

/// 审计结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuditReport {
    /// 被拆分的弱成员数量。
    pub split_members: usize,
    /// 被合并的融合航迹数量。
    pub merged_fused: usize,
}

/// LAM-S 风格的融合后审计器。
///
/// 当前实现做两件事：
/// 1. 拆分低于阈值的弱成员；
/// 2. 反复合并源集合不相交、且融合状态强关联的重复簇。
///
/// 合并顺序是确定性的，结果可复现。
pub struct LamSAuditor;

impl LamSAuditor {
    /// 执行审计。
    pub fn audit(
        fused: &mut Vec<FusedTrack>,
        fusion: &FusionEngine,
        scorer: &dyn PairScorer,
        config: &AfLamConfig,
    ) -> AuditReport {
        let mut report = AuditReport::default();
        for track in fused.iter_mut() {
            report.split_members += split_weak_members(track, config.split_q);
        }
        loop {
            let merged = merge_duplicate_fused(fused, fusion, scorer, config);
            if merged == 0 {
                break;
            }
            report.merged_fused += merged;
        }
        refresh_statuses(fused, config);
        report
    }
}

/// 刷新所有融合航迹的发布状态。
pub fn refresh_statuses(fused: &mut [FusedTrack], config: &AfLamConfig) {
    for track in fused {
        track.refresh_status(config.auto_confidence, config.review_q);
        if track.sources.len() <= 1 {
            track.status = FusedStatus::Tentative;
        }
    }
}

/// 从融合航迹生成用于门限/特征的摘要视图。
pub fn summary_of(fused: &FusedTrack) -> TrackSummary {
    TrackSummary {
        id: TrackId(fused.id.0),
        source: fused.anchor,
        time: fused.state.time,
        position: fused.state.position,
        velocity: fused.state.velocity,
        keyframes: vec![fused.state],
        point_count: fused.members.len(),
    }
}

/// 统计成员源数量。
pub fn source_count(fused: &FusedTrack) -> usize {
    fused.sources.len()
}

/// 便捷：把成员源集合转成排序后的 ID 列表。
pub fn member_sources(fused: &FusedTrack) -> Vec<SourceId> {
    fused.sources.iter().copied().collect()
}
