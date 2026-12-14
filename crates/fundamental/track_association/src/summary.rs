//! 500 点航迹到固定摘要/关键帧的转换。

use track_core::math::{heading_difference, norm, sub};
use track_core::{AfLamConfig, FusionState, Track, TrackError, TrackPoint, TrackSummary, Vector3};

/// 对一条航迹生成摘要，使用配置中的摘要参数。
pub fn summarize_track_with_config(
    track: &Track,
    config: &AfLamConfig,
) -> Result<TrackSummary, TrackError> {
    track.validate()?;
    let mut ordered: Vec<TrackPoint> = track.points.clone();
    ordered.sort_by(|left, right| {
        left.time
            .partial_cmp(&right.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let indices: Vec<usize> = (0..ordered.len()).collect();
    let selected = select_keyframes(
        &ordered,
        &indices,
        config.keyframes,
        config.keyframe_heading_threshold,
        config.max_keyframes,
        config.velocity_window,
    );
    let states: Vec<FusionState> = selected
        .iter()
        .map(|index| {
            let point = ordered[*index];
            FusionState::new(
                point.time,
                point.position,
                velocity_at(&ordered, *index, config.velocity_window),
            )
        })
        .collect();
    let latest = *indices.last().expect("non-empty track");
    let latest_point = ordered[latest];
    Ok(TrackSummary {
        id: track.id,
        source: track.source,
        time: latest_point.time,
        position: latest_point.position,
        velocity: velocity_at(&ordered, latest, config.velocity_window),
        keyframes: states,
        point_count: track.points.len(),
    })
}

/// 兼容接口：只指定关键帧数量，其余摘要参数使用默认配置。
pub fn summarize_track(track: &Track, keyframes: usize) -> Result<TrackSummary, TrackError> {
    let config = AfLamConfig {
        keyframes,
        ..AfLamConfig::default()
    };
    summarize_track_with_config(track, &config)
}

/// 从位置序列估计速度；对局部窗口做最小二乘线性拟合。
fn velocity_at(points: &[TrackPoint], index: usize, window: usize) -> Vector3 {
    let half = (window / 2).max(1);
    let start = index.saturating_sub(half);
    let end = (index + half + 1).min(points.len());
    let count = end.saturating_sub(start);
    if count < 2 {
        return [0.0; 3];
    }
    let mut mean_time = 0.0;
    let mut mean_position = [0.0; 3];
    for point in &points[start..end] {
        mean_time += point.time;
        for (mean, value) in mean_position.iter_mut().zip(point.position) {
            *mean += value;
        }
    }
    let count_f = count as f64;
    mean_time /= count_f;
    for value in &mut mean_position {
        *value /= count_f;
    }
    let mut denominator = 0.0;
    let mut numerator = [0.0; 3];
    for point in &points[start..end] {
        let dt = point.time - mean_time;
        denominator += dt * dt;
        for (axis, (numerator, position)) in numerator.iter_mut().zip(point.position).enumerate() {
            *numerator += dt * (position - mean_position[axis]);
        }
    }
    if denominator <= 1e-12 {
        return [0.0; 3];
    }
    [
        numerator[0] / denominator,
        numerator[1] / denominator,
        numerator[2] / denominator,
    ]
}

/// 批量摘要。
pub fn summarize_tracks(
    tracks: &[Track],
    keyframes: usize,
) -> Result<Vec<TrackSummary>, TrackError> {
    tracks
        .iter()
        .map(|track| summarize_track(track, keyframes))
        .collect()
}

fn select_keyframes(
    points: &[TrackPoint],
    indices: &[usize],
    limit: usize,
    heading_threshold: f64,
    max_keyframes: usize,
    velocity_window: usize,
) -> Vec<usize> {
    let limit = limit.clamp(2, max_keyframes).min(indices.len());
    let mut selected = Vec::with_capacity(limit);
    push_unique(&mut selected, indices[0]);
    push_unique(&mut selected, *indices.last().expect("non-empty track"));

    for window in indices.windows(2) {
        let left = velocity_at(points, window[0], velocity_window);
        let right = velocity_at(points, window[1], velocity_window);
        if norm(left) > 1e-6
            && norm(right) > 1e-6
            && heading_difference(left, right) > heading_threshold
        {
            push_unique(&mut selected, window[1]);
        }
    }

    if selected.len() < limit {
        let step = (indices.len() as f64 / limit as f64).max(1.0);
        for slot in 0..limit {
            let index = indices[(slot as f64 * step) as usize % indices.len()];
            push_unique(&mut selected, index);
        }
    }
    selected.sort_unstable();
    selected.dedup();
    if selected.len() > limit {
        // 保留首尾关键帧，再按均匀间隔补足，避免截断丢掉终点。
        let first = selected[0];
        let last = *selected.last().expect("non-empty keyframes");
        let mut trimmed = vec![first];
        while trimmed.len() < limit.saturating_sub(1) {
            let next = selected[trimmed.len().min(selected.len() - 1)];
            if next != first && next != last && !trimmed.contains(&next) {
                trimmed.push(next);
            } else {
                break;
            }
        }
        trimmed.push(last);
        trimmed.sort_unstable();
        trimmed.dedup();
        return trimmed;
    }
    selected
}

fn push_unique(values: &mut Vec<usize>, value: usize) {
    if !values.contains(&value) {
        values.push(value);
    }
}

/// 两组关键帧的对称 Hausdorff 距离。
pub fn keyframe_hausdorff(left: &[FusionState], right: &[FusionState]) -> f64 {
    if left.len() < 2 || right.len() < 2 {
        // 融合摘要可能只有一个当前状态；此时形状没有可比性，不要用
        // 单点对完整轨迹的 Hausdorff 距离制造巨大的负特征。
        return 0.0;
    }
    let forward = directed_hausdorff(left, right);
    let backward = directed_hausdorff(right, left);
    forward.max(backward)
}

fn directed_hausdorff(from: &[FusionState], to: &[FusionState]) -> f64 {
    from.iter()
        .map(|source| {
            to.iter()
                .map(|target| norm(sub(source.position, target.position)))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

/// 关键帧相对质心的形状向量，测试/特征扩展使用。
pub fn centered_shape(states: &[FusionState]) -> Vec<Vector3> {
    if states.is_empty() {
        return Vec::new();
    }
    let mut center = [0.0; 3];
    for state in states {
        center[0] += state.position[0];
        center[1] += state.position[1];
        center[2] += state.position[2];
    }
    let divisor = states.len() as f64;
    center[0] /= divisor;
    center[1] /= divisor;
    center[2] /= divisor;
    states
        .iter()
        .map(|state| sub(state.position, center))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{SourceId, TrackId, TrackPoint};

    fn track() -> Track {
        let points = (0..20)
            .map(|index| TrackPoint::new(index as f64, [index as f64 * 10.0, 0.0, 0.0]))
            .collect();
        Track::new(TrackId(1), SourceId(1), points)
    }

    #[test]
    fn summary_keeps_start_end_and_limit() {
        let summary = summarize_track(&track(), 8).unwrap();
        assert_eq!(summary.keyframes.len(), 8);
        assert_eq!(summary.keyframes.first().unwrap().time, 0.0);
        assert_eq!(summary.keyframes.last().unwrap().time, 19.0);
        assert_eq!(summary.point_count, 20);
    }

    #[test]
    fn hausdorff_is_zero_for_identical_shapes() {
        let summary = summarize_track(&track(), 8).unwrap();
        assert_eq!(
            keyframe_hausdorff(&summary.keyframes, &summary.keyframes),
            0.0
        );
    }

    #[test]
    fn empty_track_is_rejected() {
        let empty = Track::new(TrackId(2), SourceId(1), Vec::new());
        assert!(summarize_track(&empty, 8).is_err());
    }
}
