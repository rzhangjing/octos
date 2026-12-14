//! 关联前的源内去重。
//!
//! 同一部雷达可能对同一目标输出多条重复航迹。源唯一约束无法自动合并它们，
//! 会留下多余簇，所以必须在进入 AF-LAM 前处理。

use std::collections::BTreeMap;

use track_core::{AfLamConfig, Track, TrackSummary};

use crate::gate::gate_summaries;
use crate::summary::summarize_track_with_config;

/// 返回保留的航迹下标和摘要，按源分组并在源内去重。
///
/// 保留策略：质量高、点数多、TrackId 小者优先。
pub fn dedup_source_summaries(
    tracks: &[Track],
    config: &AfLamConfig,
) -> Vec<(usize, TrackSummary)> {
    let mut groups: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, track) in tracks.iter().enumerate() {
        groups.entry(track.source.0).or_default().push(index);
    }
    let mut keep: Vec<(usize, TrackSummary)> = Vec::new();
    for indices in groups.values() {
        let mut candidates: Vec<(usize, _)> = Vec::with_capacity(indices.len());
        for index in indices {
            if let Ok(summary) = summarize_track_with_config(&tracks[*index], config) {
                candidates.push((*index, summary));
            }
        }
        candidates.sort_by_key(|(index, summary)| {
            (std::cmp::Reverse(summary.point_count), tracks[*index].id.0)
        });
        let mut accepted: Vec<(usize, _)> = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();
        for (index, summary) in candidates {
            // 先按 TrackId 去重：同一源重复输出同一批号时，不能依赖
            // 空间门限（丢点/时间偏移可能让 gating 失败）。
            if !seen_ids.insert(tracks[index].id) {
                continue;
            }
            let duplicate = accepted.iter().any(|(_, existing)| {
                gate_summaries(&summary, existing, config)
                    .is_some_and(|gate| gate.position_delta <= config.dedup_distance_m)
            });
            if !duplicate {
                accepted.push((index, summary));
            }
        }
        keep.extend(accepted);
    }
    keep.sort_by_key(|(index, _)| *index);
    keep
}

/// 兼容接口：只返回保留航迹的下标。
pub fn dedup_source_indices(tracks: &[Track], config: &AfLamConfig) -> Vec<usize> {
    dedup_source_summaries(tracks, config)
        .into_iter()
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{SourceId, TrackId, TrackPoint};

    fn track(id: u64, x: f64) -> Track {
        let points = (0..5)
            .map(|step| TrackPoint::new(step as f64, [x, 0.0, 0.0]))
            .collect();
        Track::new(TrackId(id), SourceId(1), points)
    }

    #[test]
    fn duplicate_track_is_removed() {
        let tracks = vec![track(1, 0.0), track(2, 1.0), track(3, 10_000.0)];
        let keep = dedup_source_indices(&tracks, &AfLamConfig::default());
        assert_eq!(keep, vec![0, 2]);
    }
}
