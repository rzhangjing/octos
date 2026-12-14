//! 编队与典型飞行方式场景测试。
//!
//! 场景包含 45 个小编队（4 机）和 20 个大编队（16 机），共 500 个目标。
//! 飞行方式覆盖平飞、加速、减速、爬升、俯冲、转弯、S 形机动和盘旋。

use std::collections::HashMap;
use std::time::Instant;

use track_association::AfLamEngine;
use track_core::{AfLamConfig, FusionState, SourceId, SourceProfile, Track, TrackId, TrackPoint};

const TARGETS: u64 = 500;
const STEPS: usize = 1000;
const RADARS: u32 = 100;
const WINDOW_START: usize = 300;
const WINDOW_END: usize = 700;
const NOISE_SIGMA_M: f64 = 8.0;

/// 典型飞行方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FlightMode {
    Level,
    Accelerate,
    Decelerate,
    Climb,
    Dive,
    Turn,
    STurn,
    Orbit,
    ClimbTurn,
    DescendTurn,
    BreakTurn,
    FormationChange,
}

impl FlightMode {
    const ALL: [Self; 12] = [
        Self::Level,
        Self::Accelerate,
        Self::Decelerate,
        Self::Climb,
        Self::Dive,
        Self::Turn,
        Self::STurn,
        Self::Orbit,
        Self::ClimbTurn,
        Self::DescendTurn,
        Self::BreakTurn,
        Self::FormationChange,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Level => "平飞",
            Self::Accelerate => "加速",
            Self::Decelerate => "减速",
            Self::Climb => "爬升",
            Self::Dive => "俯冲",
            Self::Turn => "转弯",
            Self::STurn => "S形",
            Self::Orbit => "盘旋",
            Self::ClimbTurn => "爬升转弯",
            Self::DescendTurn => "下降转弯",
            Self::BreakTurn => "急转弯",
            Self::FormationChange => "编队收放",
        }
    }
}

/// 编队规模。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FormationSize {
    Small,
    Large,
}

impl FormationSize {
    fn label(self) -> &'static str {
        match self {
            Self::Small => "小编队",
            Self::Large => "大编队",
        }
    }
}

/// 编队队形。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FormationShape {
    Fingertip,
    Echelon,
    Trail,
    LineAbreast,
    Box,
}

impl FormationShape {
    const ALL: [Self; 5] = [
        Self::Fingertip,
        Self::Echelon,
        Self::Trail,
        Self::LineAbreast,
        Self::Box,
    ];
}

/// 确定性随机源。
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

/// 编队成员相对长机的 (前向、侧向、高度) 偏移。
fn formation_offsets(size: FormationSize, shape: FormationShape) -> Vec<(f64, f64, f64)> {
    match size {
        FormationSize::Small => match shape {
            FormationShape::Fingertip => vec![
                (0.0, 0.0, 0.0),
                (-300.0, -300.0, 0.0),
                (-300.0, 300.0, 0.0),
                (-600.0, 0.0, 0.0),
            ],
            FormationShape::Echelon => vec![
                (0.0, 0.0, 0.0),
                (-250.0, -300.0, 0.0),
                (-500.0, -600.0, 0.0),
                (-750.0, -900.0, 0.0),
            ],
            FormationShape::Trail => vec![
                (0.0, 0.0, 0.0),
                (-300.0, 0.0, 0.0),
                (-600.0, 0.0, 0.0),
                (-900.0, 0.0, 0.0),
            ],
            FormationShape::LineAbreast => vec![
                (0.0, -450.0, 0.0),
                (0.0, -150.0, 0.0),
                (0.0, 150.0, 0.0),
                (0.0, 450.0, 0.0),
            ],
            FormationShape::Box => vec![
                (0.0, 0.0, 0.0),
                (-300.0, -300.0, 0.0),
                (-300.0, 300.0, 0.0),
                (-600.0, 0.0, 0.0),
            ],
        },
        FormationSize::Large => match shape {
            FormationShape::Fingertip | FormationShape::Box => {
                let mut offsets = Vec::with_capacity(16);
                for row in 0..4 {
                    for column in 0..4 {
                        offsets.push((
                            -(row as f64) * 1_500.0,
                            (column as f64 - 1.5) * 1_500.0,
                            (row as f64 - 1.5) * 80.0,
                        ));
                    }
                }
                offsets
            }
            FormationShape::Echelon => (0..16)
                .map(|index| {
                    (
                        -(index as f64) * 800.0,
                        -(index as f64) * 400.0,
                        (index as f64 - 7.5) * 20.0,
                    )
                })
                .collect(),
            FormationShape::Trail => (0..16)
                .map(|index| (-(index as f64) * 700.0, 0.0, 0.0))
                .collect(),
            FormationShape::LineAbreast => (0..16)
                .map(|index| (0.0, (index as f64 - 7.5) * 700.0, 0.0))
                .collect(),
        },
    }
}

/// 编队收放模式的队形缩放系数。
fn formation_scale(mode: FlightMode, time: f64) -> f64 {
    if mode == FlightMode::FormationChange {
        1.0 + 0.6 * (std::f64::consts::TAU * time / 500.0).sin()
    } else {
        1.0
    }
}

/// 生成一条长机轨迹。
fn leader_states(center: [f64; 3], heading: f64, speed: f64, mode: FlightMode) -> Vec<FusionState> {
    let mut states = Vec::with_capacity(STEPS);
    let mut position = center;
    let mut heading = heading;
    let mut speed = speed;
    let mut vertical_rate = 0.0;
    for step in 0..STEPS {
        let velocity = [speed * heading.cos(), speed * heading.sin(), vertical_rate];
        states.push(FusionState::new(step as f64, position, velocity));
        match mode {
            FlightMode::Level => {}
            FlightMode::Accelerate => speed += 0.04,
            FlightMode::Decelerate => speed -= 0.04,
            FlightMode::Climb => vertical_rate = 4.0,
            FlightMode::Dive => vertical_rate = -4.0,
            FlightMode::Turn => heading += 0.012,
            FlightMode::STurn => {
                heading += 0.018 * (std::f64::consts::TAU * step as f64 / 240.0).sin()
            }
            FlightMode::Orbit => heading += 0.020,
            FlightMode::ClimbTurn => {
                vertical_rate = 3.0;
                heading += 0.010;
            }
            FlightMode::DescendTurn => {
                vertical_rate = -3.0;
                heading += 0.010;
            }
            FlightMode::BreakTurn => heading += 0.032,
            FlightMode::FormationChange => {}
        }
        speed = speed.clamp(80.0, 350.0);
        position[0] += speed * heading.cos();
        position[1] += speed * heading.sin();
        position[2] = (position[2] + vertical_rate).clamp(200.0, 12_000.0);
    }
    states
}

/// 生成编队真值航迹。返回真值、目标属性和编队数量。
fn generate_truth(seed: u64) -> (Vec<Track>, HashMap<u64, (FlightMode, FormationSize)>, usize) {
    let small_groups = 45usize;
    let large_groups = 20usize;
    let mut tracks = Vec::with_capacity(TARGETS as usize);
    let mut metadata = HashMap::new();
    let mut target_id = 1u64;
    for group in 0..(small_groups + large_groups) {
        let size = if group < small_groups {
            FormationSize::Small
        } else {
            FormationSize::Large
        };
        let mode = FlightMode::ALL[group % FlightMode::ALL.len()];
        let shape = FormationShape::ALL[group % FormationShape::ALL.len()];
        let column = (group % 10) as f64;
        let row = (group / 10) as f64;
        let seed_shift = (seed % 7) as f64;
        let center = [
            column * 30_000.0 + (seed_shift - 3.0) * 500.0,
            row * 30_000.0 + ((seed % 5) as f64 - 2.0) * 500.0,
            2_000.0 + (group % 5) as f64 * 800.0,
        ];
        let heading = group as f64 * 0.71 + (seed % 11) as f64 * 0.07;
        let speed = 180.0 + (group % 7) as f64 * 15.0 + (seed % 5) as f64 * 3.0;
        let leader = leader_states(center, heading, speed, mode);
        for (forward, side, height) in formation_offsets(size, shape) {
            let points = leader
                .iter()
                .map(|state| {
                    let scale = formation_scale(mode, state.time);
                    let heading = state.velocity[1].atan2(state.velocity[0]);
                    let position = [
                        state.position[0] + forward * scale * heading.cos()
                            - side * scale * heading.sin(),
                        state.position[1]
                            + forward * scale * heading.sin()
                            + side * scale * heading.cos(),
                        state.position[2] + height,
                    ];
                    TrackPoint::new(state.time, position)
                })
                .collect();
            let track = Track::new(TrackId(target_id), SourceId(0), points);
            metadata.insert(target_id, (mode, size));
            tracks.push(track);
            target_id += 1;
        }
    }
    (tracks, metadata, small_groups + large_groups)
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
    Track::new(
        TrackId(u64::from(radar) * 1_000_000 + target),
        SourceId(radar),
        points,
    )
}

fn false_track(radar: u32, index: u32, time_offset: f64, rng: &mut Rng) -> Track {
    let center = [rng.normal() * 80_000.0, rng.normal() * 80_000.0, 1_000.0];
    let velocity = [rng.normal() * 100.0, rng.normal() * 100.0, 0.0];
    let mut points = Vec::with_capacity(400);
    for step in WINDOW_START..WINDOW_END {
        points.push(TrackPoint::new(
            step as f64 + time_offset,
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
    true_by_mode: HashMap<FlightMode, u64>,
    tp_by_mode: HashMap<FlightMode, u64>,
    true_by_size: HashMap<FormationSize, u64>,
    tp_by_size: HashMap<FormationSize, u64>,
}

fn evaluate(
    output: &track_core::AfLamOutput,
    truth_by_track: &HashMap<TrackId, u64>,
    metadata: &HashMap<u64, (FlightMode, FormationSize)>,
) -> Metrics {
    let mut metrics = Metrics::default();
    let mut truth_counts: HashMap<u64, u64> = HashMap::new();
    for target in truth_by_track.values() {
        *truth_counts.entry(*target).or_default() += 1;
    }
    for (target, count) in &truth_counts {
        let pairs = count * count.saturating_sub(1) / 2;
        metrics.true_pairs += pairs;
        if let Some((mode, size)) = metadata.get(target) {
            *metrics.true_by_mode.entry(*mode).or_default() += pairs;
            *metrics.true_by_size.entry(*size).or_default() += pairs;
        }
    }

    let mut covered: HashMap<u64, usize> = HashMap::new();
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
        }
        for (target, target_count) in &members_by_target {
            *covered.entry(*target).or_default() += 1;
            let pairs = target_count * target_count.saturating_sub(1) / 2;
            if let Some((mode, size)) = metadata.get(target) {
                *metrics.tp_by_mode.entry(*mode).or_default() += pairs;
                *metrics.tp_by_size.entry(*size).or_default() += pairs;
            }
        }
    }
    metrics.covered_targets = covered.len();
    metrics
}

fn env_f64(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "500-target formation and maneuver scenario; run explicitly"]
fn simulate_formations_and_typical_flight_modes() {
    let seed = std::env::var("FORMATION_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0x5F0F_2026_1000_0001);
    let generation_started = Instant::now();
    let (truth, metadata, formations) = generate_truth(seed);
    let mut truth_by_track = HashMap::new();
    let mut rng = Rng::new(seed);
    let mut radar_tracks = Vec::with_capacity(RADARS as usize * 300);
    for radar in 1..=RADARS {
        let bias = [rng.normal() * 20.0, rng.normal() * 20.0, rng.normal() * 5.0];
        let time_offset = rng.normal() * 0.5;
        for target in 1..=TARGETS {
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
        for index in 0..3 {
            radar_tracks.push(false_track(radar, index, time_offset, &mut rng));
        }
    }
    let generation_elapsed = generation_started.elapsed();

    let config = AfLamConfig {
        max_cluster_size: env_usize("FORMATION_MAX_CLUSTER", 100),
        top_k: env_usize("FORMATION_TOP_K", 64),
        max_edges: env_usize("FORMATION_MAX_EDGES", 2_000_000),
        match_q: env_f64("FORMATION_MATCH_Q", 0.80),
        review_q: env_f64("FORMATION_REVIEW_Q", 0.70),
        margin: env_f64("FORMATION_MARGIN", 0.005),
        gate_scale: env_f64("FORMATION_GATE_SCALE", 1.0),
        position_variance_m2: env_f64("FORMATION_POSITION_VARIANCE", 1600.0),
        audit_position_tolerance_m: env_f64("FORMATION_AUDIT_POSITION", 1.0),
        audit_velocity_tolerance_mps: env_f64("FORMATION_AUDIT_VELOCITY", 10.0),
        audit_min_confidence: env_f64("FORMATION_AUDIT_CONFIDENCE", 0.80),
        ..AfLamConfig::basic_tuned()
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
    let metrics = evaluate(&output, &truth_by_track, &metadata);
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
    let radar_points: usize = radar_tracks.iter().map(|track| track.points.len()).sum();
    println!("generation: {generation_elapsed:?}");
    println!("algorithm:  {algorithm_elapsed:?}");
    println!("evaluation: {evaluation_elapsed:?}");
    println!(
        "formations={formations} truth={} radar_tracks={} radar_points={} fused={}",
        truth.len(),
        radar_tracks.len(),
        radar_points,
        output.fused_tracks.len()
    );
    println!(
        "pairs: precision={precision:.4} recall={recall:.4} error_merge={:.4}",
        1.0 - precision
    );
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
    let split_targets: Vec<u64> = target_clusters
        .iter()
        .filter(|(_, clusters)| clusters.len() > 1)
        .map(|(target, _)| *target)
        .collect();
    let mut overlapping_pairs = 0usize;
    let mut disjoint_pairs = 0usize;
    for clusters in target_clusters
        .values()
        .filter(|clusters| clusters.len() > 1)
    {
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
        "diagnostics: false_clusters={false_clusters} split_targets={} disjoint_split_pairs={disjoint_pairs} overlapping_split_pairs={overlapping_pairs}",
        split_targets.len()
    );
    for mode in FlightMode::ALL {
        let count = split_targets
            .iter()
            .filter(|target| metadata.get(target).is_some_and(|(m, _)| *m == mode))
            .count();
        if count > 0 {
            println!("split mode {:?}: {count}", mode);
        }
    }
    for size in [FormationSize::Small, FormationSize::Large] {
        let count = split_targets
            .iter()
            .filter(|target| metadata.get(target).is_some_and(|(_, s)| *s == size))
            .count();
        if count > 0 {
            println!("split formation {:?}: {count}", size);
        }
    }
    for mode in FlightMode::ALL {
        let true_pairs = metrics.true_by_mode.get(&mode).copied().unwrap_or_default();
        let tp = metrics.tp_by_mode.get(&mode).copied().unwrap_or_default();
        let recall = if true_pairs == 0 {
            0.0
        } else {
            tp as f64 / true_pairs as f64
        };
        println!(
            "mode {:?}({}): true_pairs={true_pairs} recall={recall:.4}",
            mode,
            mode.label()
        );
    }
    for size in [FormationSize::Small, FormationSize::Large] {
        let true_pairs = metrics.true_by_size.get(&size).copied().unwrap_or_default();
        let tp = metrics.tp_by_size.get(&size).copied().unwrap_or_default();
        let recall = if true_pairs == 0 {
            0.0
        } else {
            tp as f64 / true_pairs as f64
        };
        println!(
            "formation {:?}({}): true_pairs={true_pairs} recall={recall:.4}",
            size,
            size.label()
        );
    }

    if std::env::var("FORMATION_ASSERT").unwrap_or_else(|_| "1".into()) == "1" {
        assert_eq!(truth.len(), 500);
        assert_eq!(formations, 65);
        assert!(precision >= 0.70, "precision too low: {precision}");
        assert!(recall >= 0.70, "recall too low: {recall}");
        assert!(purity >= 0.75, "purity too low: {purity}");
        assert_eq!(metrics.covered_targets, 500);
    }
}
