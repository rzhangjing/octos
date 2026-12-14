//! 500 条真实航迹 × 1000 点 × 100 部雷达的仿真验收测试。
//!
//! 该测试默认忽略，避免普通开发测试承担 12M 观测点的开销。

use std::collections::HashMap;
use std::time::Instant;

use track_association::AfLamEngine;
use track_core::{AfLamConfig, SourceId, SourceProfile, Track, TrackId, TrackPoint};

const TARGETS: u64 = 500;
const STEPS: usize = 1000;
const RADARS: u32 = 100;
const WINDOW_START: usize = 300;
const WINDOW_END: usize = 700;
const NOISE_SIGMA_M: f64 = 8.0;

/// 简单确定性 RNG，保证测试可复现。
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        let u1 = self.unit().max(1e-12);
        let u2 = self.unit();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

fn true_track(target: u64) -> Track {
    let index = target - 1;
    let column = (index % 25) as f64;
    let row = (index / 25) as f64;
    let angle = index as f64 * 0.37;
    let speed = 140.0 + (index % 17) as f64 * 3.0;
    let start = [
        column * 10_000.0,
        row * 10_000.0,
        1_000.0 + (index % 9) as f64 * 200.0,
    ];
    let velocity = [speed * angle.cos(), speed * angle.sin(), 0.0];
    let points = (0..STEPS)
        .map(|step| {
            let time = step as f64;
            let position = [
                start[0] + velocity[0] * time,
                start[1] + velocity[1] * time,
                start[2],
            ];
            TrackPoint::new(time, position)
        })
        .collect();
    Track::new(TrackId(target), SourceId(0), points)
}

fn radar_track(
    radar: u32,
    target: u64,
    truth: &Track,
    bias: [f64; 3],
    time_offset: f64,
    rng: &mut Rng,
) -> Track {
    let mut points = Vec::with_capacity(WINDOW_END - WINDOW_START);
    for step in WINDOW_START..WINDOW_END {
        // 10% 丢批/丢点，保留时间空洞。
        if rng.unit() < 0.10 {
            continue;
        }
        let source = truth.points[step];
        let next = truth.points[(step + 1).min(STEPS - 1)];
        let dt = (next.time - source.time).max(1e-6);
        let true_velocity = [
            (next.position[0] - source.position[0]) / dt,
            (next.position[1] - source.position[1]) / dt,
            (next.position[2] - source.position[2]) / dt,
        ];
        let position = [
            source.position[0]
                + true_velocity[0] * time_offset
                + bias[0]
                + rng.normal() * NOISE_SIGMA_M,
            source.position[1]
                + true_velocity[1] * time_offset
                + bias[1]
                + rng.normal() * NOISE_SIGMA_M,
            source.position[2]
                + true_velocity[2] * time_offset
                + bias[2]
                + rng.normal() * NOISE_SIGMA_M,
        ];
        points.push(TrackPoint::new(source.time + time_offset, position));
    }
    let id = TrackId(u64::from(radar) * 1_000_000 + target);
    // 雷达探测不直接拿到真值呼号；避免把真值属性泄露给关联算法。
    Track::new(id, SourceId(radar), points)
}

fn false_track(radar: u32, index: u32, time_offset: f64, rng: &mut Rng) -> Track {
    let center = [rng.normal() * 80_000.0, rng.normal() * 80_000.0, 1_000.0];
    let velocity = [rng.normal() * 100.0, rng.normal() * 100.0, 0.0];
    let mut points = Vec::with_capacity(400);
    for step in WINDOW_START..WINDOW_END {
        let time = step as f64 + time_offset;
        points.push(TrackPoint::new(
            time,
            [
                center[0] + velocity[0] * (step - WINDOW_START) as f64 + rng.normal() * 30.0,
                center[1] + velocity[1] * (step - WINDOW_START) as f64 + rng.normal() * 30.0,
                center[2] + rng.normal() * 30.0,
            ],
        ));
    }
    Track::new(
        TrackId(u64::from(radar) * 1_000_000 + 900_000 + u64::from(index)),
        SourceId(radar),
        points,
    )
}

#[derive(Default)]
struct Metrics {
    predicted_pairs: u64,
    true_pairs: u64,
    true_positive_pairs: u64,
    members: u64,
    pure_members: u64,
    covered_targets: usize,
    fused_count: usize,
}

fn evaluate(output: &track_core::AfLamOutput, truth_by_track: &HashMap<TrackId, u64>) -> Metrics {
    let mut per_target: HashMap<u64, u64> = HashMap::new();
    let mut metrics = Metrics::default();
    let mut truth_counts: HashMap<u64, u64> = HashMap::new();
    for target in truth_by_track.values() {
        *truth_counts.entry(*target).or_default() += 1;
    }
    for count in truth_counts.values() {
        metrics.true_pairs += count * count.saturating_sub(1) / 2;
    }

    for fused in &output.fused_tracks {
        let mut members_by_target: HashMap<u64, u64> = HashMap::new();
        for member in &fused.members {
            metrics.members += 1;
            if let Some(target) = truth_by_track.get(&member.track_id) {
                *members_by_target.entry(*target).or_default() += 1;
            }
        }
        metrics.fused_count += 1;
        let count = fused.members.len() as u64;
        metrics.predicted_pairs += count * count.saturating_sub(1) / 2;
        if let Some((_, best)) = members_by_target.iter().max_by_key(|(_, count)| **count) {
            metrics.true_positive_pairs += best * best.saturating_sub(1) / 2;
            metrics.pure_members += *best;
            for (target, target_count) in &members_by_target {
                *per_target.entry(*target).or_default() += target_count;
            }
        }
    }
    metrics.covered_targets = per_target.len();
    metrics
}

#[test]
#[ignore = "500 x 1000 x 100 radar simulation; run explicitly"]
fn simulate_500_tracks_1000_points_100_radars() {
    let generation_started = Instant::now();
    let truth: Vec<Track> = (1..=TARGETS).map(true_track).collect();
    let mut truth_by_track = HashMap::new();
    let mut rng = Rng::new(0xA5A5_1234_9E37_79B9);
    let mut radar_tracks = Vec::with_capacity(RADARS as usize * 300);
    for radar in 1..=RADARS {
        let bias = [rng.normal() * 20.0, rng.normal() * 20.0, rng.normal() * 5.0];
        let time_offset = rng.normal() * 0.5;
        for target in 1..=TARGETS {
            // 每部雷达独立选择约 60% 目标；所有雷达有相同的 40% 时间窗口。
            if rng.unit() >= 0.60 {
                continue;
            }
            let track = radar_track(
                radar,
                target,
                &truth[(target - 1) as usize],
                bias,
                time_offset,
                &mut rng,
            );
            truth_by_track.insert(track.id, target);
            // 5% 源内重复：同源同 ID 的第二次探测，交给前置去重处理。
            if rng.unit() < 0.05 {
                radar_tracks.push(radar_track(
                    radar,
                    target,
                    &truth[(target - 1) as usize],
                    bias,
                    time_offset,
                    &mut rng,
                ));
            }
            radar_tracks.push(track);
        }
        // 每部雷达 3 条虚假航迹。
        for index in 0..3 {
            radar_tracks.push(false_track(radar, index, time_offset, &mut rng));
        }
    }
    let generation_elapsed = generation_started.elapsed();

    let config = AfLamConfig {
        max_cluster_size: 100,
        top_k: 64,
        max_edges: 2_000_000,
        // 真实数据有丢点/时间偏移，严格 0.90 会制造大量碎片；
        // 在保持几何门限的前提下适当放宽接受阈值。
        match_q: 0.85,
        review_q: 0.75,
        margin: 0.02,
        ..AfLamConfig::default()
    };
    let engine = AfLamEngine::geometry(config).unwrap();
    let profiles: Vec<_> = (1..=RADARS)
        .map(|radar| {
            let mut profile = SourceProfile::new(SourceId(radar));
            profile.reliability = 0.92;
            profile.quality = 0.92;
            profile.coverage = 1.0;
            profile
        })
        .collect();

    let algorithm_started = Instant::now();
    let output = engine.run(&radar_tracks, &profiles).unwrap();
    let algorithm_elapsed = algorithm_started.elapsed();

    let evaluation_started = Instant::now();
    let metrics = evaluate(&output, &truth_by_track);
    let evaluation_elapsed = evaluation_started.elapsed();

    let precision = if metrics.predicted_pairs == 0 {
        0.0
    } else {
        metrics.true_positive_pairs as f64 / metrics.predicted_pairs as f64
    };
    let recall = if metrics.true_pairs == 0 {
        0.0
    } else {
        metrics.true_positive_pairs as f64 / metrics.true_pairs as f64
    };
    let purity = if metrics.members == 0 {
        0.0
    } else {
        metrics.pure_members as f64 / metrics.members as f64
    };
    let error_merge = 1.0 - precision;

    println!("generation: {generation_elapsed:?}");
    println!("algorithm:  {algorithm_elapsed:?}");
    println!("evaluation: {evaluation_elapsed:?}");
    let radar_points: usize = radar_tracks.iter().map(|track| track.points.len()).sum();
    println!(
        "truth={} radar_tracks={} radar_points={} fused={}",
        truth.len(),
        radar_tracks.len(),
        radar_points,
        output.fused_tracks.len()
    );
    println!("pairs: precision={precision:.4} recall={recall:.4} error_merge={error_merge:.4}");
    println!(
        "purity={purity:.4} coverage={}/{} members={}",
        metrics.covered_targets, TARGETS, metrics.members
    );
    println!("stats: {:?}", output.stats);

    let mut target_clusters: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut false_clusters = 0usize;
    for (index, fused) in output.fused_tracks.iter().enumerate() {
        let mut counts: HashMap<u64, usize> = HashMap::new();
        for member in &fused.members {
            if let Some(target) = truth_by_track.get(&member.track_id) {
                *counts.entry(*target).or_default() += 1;
            }
        }
        if let Some((target, _)) = counts.iter().max_by_key(|(_, count)| **count) {
            target_clusters.entry(*target).or_default().push(index);
        } else {
            false_clusters += 1;
        }
    }
    let split_targets = target_clusters
        .values()
        .filter(|clusters| clusters.len() > 1)
        .count();
    let mut overlapping_pairs = 0usize;
    let mut disjoint_pairs = 0usize;
    for clusters in target_clusters.values() {
        for left in 0..clusters.len() {
            for right in left + 1..clusters.len() {
                let a = &output.fused_tracks[clusters[left]];
                let b = &output.fused_tracks[clusters[right]];
                if a.sources.is_disjoint(&b.sources) {
                    disjoint_pairs += 1;
                } else {
                    overlapping_pairs += 1;
                }
            }
        }
    }
    println!(
        "diagnostics: false_clusters={false_clusters} split_targets={split_targets} disjoint_split_pairs={disjoint_pairs} overlapping_split_pairs={overlapping_pairs}"
    );
    assert_eq!(truth.len(), 500);
    assert!(radar_tracks.len() >= 29_000);
    assert!(radar_points >= 9_000_000);
    assert!(output.fused_tracks.len() >= 450);
    assert!(precision >= 0.80, "precision too low: {precision}");
    assert!(recall >= 0.80, "recall too low: {recall}");
    assert!(purity >= 0.90, "purity too low: {purity}");
    assert!(metrics.covered_targets >= 450);
    assert!(algorithm_elapsed.as_secs_f64() < 120.0);
}
