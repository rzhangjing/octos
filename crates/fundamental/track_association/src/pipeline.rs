//! AF-LAM 锚点递进融合关联总流程。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use track_core::{
    AfLamConfig, AfLamOutput, Covariance3, FusedId, FusedStatus, FusedTrack, Membership,
    MembershipStatus, PairScorer, PipelineStats, SourceId, SourceProfile, Track, TrackError,
    TrackSummary,
};
use track_fusion::FusionEngine;

use crate::assignment::{AssignmentMatch, assign};
use crate::audit::{LamSAuditor, summary_of};
use crate::features::extract_pair_features;
use crate::gate::gate_summaries;
use crate::grid::SpatialGrid;
use crate::preprocess::dedup_source_summaries;
use crate::scorer::GeometryScorer;

/// AF-LAM 引擎。
pub struct AfLamEngine {
    /// 算法配置。
    config: AfLamConfig,
    /// 融合数学。
    fusion: FusionEngine,
    /// 主打分器。
    scorer: Arc<dyn PairScorer>,
    /// 主打分器拒绝时的几何回退。
    fallback: GeometryScorer,
}

impl AfLamEngine {
    /// 创建引擎；打分器返回 `None` 时使用几何回退。
    pub fn new(config: AfLamConfig, scorer: Arc<dyn PairScorer>) -> Result<Self, TrackError> {
        config.validate()?;
        let fallback = GeometryScorer::from_config(&config);
        let fusion = FusionEngine::with_covariance(
            config.fusion_omega,
            Covariance3::identity(config.position_variance_m2),
        )?;
        Ok(Self {
            config,
            fusion,
            scorer,
            fallback,
        })
    }

    /// 创建只使用几何打分的引擎。
    pub fn geometry(config: AfLamConfig) -> Result<Self, TrackError> {
        let scorer: Arc<dyn PairScorer> = Arc::new(GeometryScorer::from_config(&config));
        Self::new(config, scorer)
    }

    /// 当前配置。
    pub fn config(&self) -> &AfLamConfig {
        &self.config
    }

    /// 运行一个批次。
    pub fn run(
        &self,
        tracks: &[Track],
        sources: &[SourceProfile],
    ) -> Result<AfLamOutput, TrackError> {
        let started = Instant::now();
        self.config.validate()?;
        if tracks.is_empty() && sources.is_empty() {
            return Err(TrackError::NoSources);
        }

        let selected = dedup_source_summaries(tracks, &self.config);
        if selected.is_empty() {
            return Err(TrackError::NoAnchor);
        }
        // 去重阶段已经为保留航迹生成摘要，这里直接复用，避免 1200 万
        // 点被重复摘要一次。
        let summaries: Vec<TrackSummary> =
            selected.into_iter().map(|(_, summary)| summary).collect();
        let mut by_source: BTreeMap<SourceId, Vec<usize>> = BTreeMap::new();
        for (index, summary) in summaries.iter().enumerate() {
            by_source.entry(summary.source).or_default().push(index);
        }
        if by_source.is_empty() {
            return Err(TrackError::NoAnchor);
        }

        let mut profiles: HashMap<SourceId, SourceProfile> = sources
            .iter()
            .cloned()
            .map(|profile| (profile.id, profile))
            .collect();
        for source in by_source.keys() {
            profiles
                .entry(*source)
                .or_insert_with(|| SourceProfile::new(*source));
        }

        let mut source_order: Vec<SourceProfile> = by_source
            .keys()
            .filter_map(|source| profiles.get(source).cloned())
            .collect();
        source_order.sort_by(|left, right| {
            right
                .rank_score()
                .partial_cmp(&left.rank_score())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.id.cmp(&right.id))
        });

        let Some(anchor) = source_order.first().cloned() else {
            return Err(TrackError::NoAnchor);
        };
        if anchor.reliability < self.config.anchor_min_reliability {
            return Err(TrackError::NoAnchor);
        }

        let mut next_fused = 1u64;
        let mut fused = Vec::new();
        let anchor_indices = by_source
            .get(&anchor.id)
            .cloned()
            .ok_or(TrackError::NoAnchor)?;
        for index in anchor_indices {
            let summary = &summaries[index];
            let mut track = FusedTrack::from_summary(FusedId(next_fused), summary, anchor.id);
            track.confidence = track.confidence.min(anchor.quality);
            next_fused += 1;
            fused.push(track);
        }
        let initial_fused = fused.len();

        let mut stats = PipelineStats {
            input_tracks: tracks.len(),
            initial_fused,
            ..Default::default()
        };
        let mut source_order_ids = Vec::with_capacity(source_order.len());
        source_order_ids.push(anchor.id);

        for profile in source_order.iter().skip(1) {
            source_order_ids.push(profile.id);
            let Some(indices) = by_source.get(&profile.id) else {
                continue;
            };
            let result = self.process_source(
                profile.clone(),
                indices,
                &summaries,
                &mut fused,
                &mut next_fused,
                &mut stats,
            )?;
            stats.accepted_edges += result.accepted;
            stats.review_edges += result.review;
            stats.unmatched_tracks += result.unmatched;
            stats.candidate_edges += result.candidates;
            stats.truncated_edges += result.truncated;
        }

        let audit =
            LamSAuditor::audit(&mut fused, &self.fusion, self.scorer.as_ref(), &self.config);
        stats.split_members += audit.split_members;
        stats.merged_fused = audit.merged_fused;

        let memberships = fused
            .iter()
            .flat_map(|track| track.members.iter().cloned())
            .collect();
        stats.final_fused = fused.len();
        stats.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

        Ok(AfLamOutput {
            fused_tracks: fused,
            memberships,
            stats,
            source_order: source_order_ids,
        })
    }

    fn process_source(
        &self,
        profile: SourceProfile,
        indices: &[usize],
        summaries: &[TrackSummary],
        fused: &mut Vec<FusedTrack>,
        next_fused: &mut u64,
        stats: &mut PipelineStats,
    ) -> Result<SourceResult, TrackError> {
        let mut grid = SpatialGrid::new(self.config.cell_size_m, self.config.time_bucket_s);
        let fused_summaries: Vec<TrackSummary> = fused.iter().map(summary_of).collect();
        for (index, fused_track) in fused.iter().enumerate() {
            grid.insert(index, fused_track.state.time, fused_track.state.position);
        }

        let mut per_row: Vec<Vec<(usize, f64)>> = vec![Vec::new(); indices.len()];
        let mut candidates_total = 0usize;
        for (row, summary_index) in indices.iter().enumerate() {
            let summary = &summaries[*summary_index];
            let neighbors = grid.neighbors(summary.time, summary.position);
            let density = neighbors.len() as f64;
            for fused_index in neighbors {
                let target = &fused[fused_index];
                if target.has_source(profile.id)
                    || target.sources.len() >= self.config.max_cluster_size
                {
                    continue;
                }
                let Some(gate) =
                    gate_summaries(summary, &fused_summaries[fused_index], &self.config)
                else {
                    continue;
                };
                let features = extract_pair_features(
                    summary,
                    &fused_summaries[fused_index],
                    &gate,
                    density,
                    density,
                    self.config.position_scale_m,
                    self.config.velocity_scale_mps,
                );
                let q = self
                    .scorer
                    .score(&features)
                    .or_else(|| self.fallback.score(&features))
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                if q < self.config.review_q {
                    continue;
                }
                per_row[row].push((fused_index, q));
                candidates_total += 1;
            }
            per_row[row].sort_by(|left, right| {
                right
                    .1
                    .partial_cmp(&left.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| left.0.cmp(&right.0))
            });
            let before = per_row[row].len();
            per_row[row].truncate(self.config.top_k);
            stats.truncated_edges += before.saturating_sub(per_row[row].len());
        }
        let mut candidates = Vec::new();
        let mut review = 0usize;
        let mut truncated = 0usize;
        for (row, entries) in per_row.iter().enumerate() {
            if entries.len() >= 2 {
                let margin = entries[0].1 - entries[1].1;
                if margin < self.config.margin {
                    review += 1;
                    continue;
                }
            }
            for &(col, q) in entries {
                if q >= self.config.match_q {
                    candidates.push((row, col, q));
                } else {
                    review += 1;
                }
            }
        }

        if candidates.len() > self.config.max_edges {
            candidates.sort_by(|left, right| {
                right
                    .2
                    .partial_cmp(&left.2)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| (left.0, left.1).cmp(&(right.0, right.1)))
            });
            truncated += candidates.len() - self.config.max_edges;
            candidates.truncate(self.config.max_edges);
        }
        let matched = assign(
            &candidates,
            indices.len(),
            fused.len(),
            self.config.match_q,
            self.config.max_assignment_component,
        );
        let matched_rows: HashSet<usize> = matched.iter().map(|item| item.row).collect();
        let mut accepted = 0usize;
        for AssignmentMatch { row, col, score } in matched {
            let summary = &summaries[indices[row]];
            let old_weight: f64 = fused[col]
                .members
                .iter()
                .map(|member| member.weight)
                .sum::<f64>()
                .max(1e-6);
            let new_weight = profile.fusion_weight().max(1e-6);
            let omega = (old_weight / (old_weight + new_weight)).clamp(0.0, 1.0);
            self.fusion
                .fuse_into(&mut fused[col], &summary.state(), omega)?;
            let membership = Membership {
                fused_id: fused[col].id,
                source: summary.source,
                track_id: summary.id,
                q: score,
                weight: new_weight,
                status: MembershipStatus::Accepted,
                time: summary.time,
            };
            fused[col].push_member(membership);
            accepted += 1;
        }

        let mut unmatched = 0usize;
        for (row, summary_index) in indices.iter().enumerate() {
            if matched_rows.contains(&row) {
                continue;
            }
            let summary = &summaries[*summary_index];
            let mut track = FusedTrack::from_summary(FusedId(*next_fused), summary, summary.source);
            track.confidence = track.confidence.min(profile.quality);
            track.status = FusedStatus::Tentative;
            *next_fused += 1;
            fused.push(track);
            unmatched += 1;
        }

        Ok(SourceResult {
            accepted,
            review,
            unmatched,
            candidates: candidates_total,
            truncated,
        })
    }
}

#[derive(Default)]
struct SourceResult {
    /// 接受融合数量。
    accepted: usize,
    /// 复核数量。
    review: usize,
    /// 未匹配数量。
    unmatched: usize,
    /// 候选数量。
    candidates: usize,
    /// 截断数量。
    truncated: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{TrackId, TrackPoint};

    fn track(source: u32, id: u64, x: f64) -> Track {
        let points = (0..5)
            .map(|index| TrackPoint::new(index as f64, [x + index as f64, 0.0, 0.0]))
            .collect();
        Track::new(TrackId(id), SourceId(source), points)
    }

    #[test]
    fn three_sources_of_same_target_make_one_fused_track() {
        let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
        let tracks = vec![track(1, 1, 0.0), track(2, 2, 2.0), track(3, 3, 4.0)];
        let sources = vec![
            SourceProfile::new(SourceId(1)),
            SourceProfile::new(SourceId(2)),
            SourceProfile::new(SourceId(3)),
        ];
        let output = engine.run(&tracks, &sources).unwrap();
        assert_eq!(output.fused_tracks.len(), 1);
        assert_eq!(output.fused_tracks[0].members.len(), 3);
        assert_eq!(output.fused_tracks[0].sources.len(), 3);
    }

    #[test]
    fn distant_targets_stay_separate() {
        let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
        let tracks = vec![track(1, 1, 0.0), track(2, 2, 100_000.0)];
        let sources = vec![
            SourceProfile::new(SourceId(1)),
            SourceProfile::new(SourceId(2)),
        ];
        let output = engine.run(&tracks, &sources).unwrap();
        assert_eq!(output.fused_tracks.len(), 2);
    }

    #[test]
    fn empty_input_is_rejected() {
        let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
        assert!(engine.run(&[], &[]).is_err());
    }

    #[test]
    fn output_is_deterministic() {
        let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
        let tracks = vec![track(1, 1, 0.0), track(2, 2, 1.0), track(3, 3, 2.0)];
        let sources = vec![
            SourceProfile::new(SourceId(1)),
            SourceProfile::new(SourceId(2)),
            SourceProfile::new(SourceId(3)),
        ];
        let first = engine.run(&tracks, &sources).unwrap();
        let second = engine.run(&tracks, &sources).unwrap();
        assert_eq!(first.memberships, second.memberships);
    }
}
