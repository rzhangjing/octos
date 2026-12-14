//! AF-LAM 全流程功能与性能测试。

use std::sync::Arc;
use std::time::Instant;

use track_association::{
    AfLamEngine, GeometryScorer, SpatialGrid, gate_states, merge_duplicate_fused,
    split_weak_members, summarize_track,
};
use track_core::{
    AfLamConfig, FusedId, FusedTrack, Membership, MembershipStatus, SourceId, SourceProfile, Track,
    TrackId, TrackPoint,
};
use track_fusion::FusionEngine;

fn track(source: u32, id: u64, x: f64, y: f64) -> Track {
    let points = (0..8)
        .map(|index| TrackPoint::new(index as f64, [x + index as f64, y, 0.0]))
        .collect();
    Track::new(TrackId(id), SourceId(source), points)
}

fn profile(source: u32) -> SourceProfile {
    let mut profile = SourceProfile::new(SourceId(source));
    profile.reliability = 0.8;
    profile.quality = 0.9;
    profile
}

#[test]
fn summary_and_gate_have_basic_shape() {
    let track = track(1, 1, 0.0, 0.0);
    let summary = summarize_track(&track, 8).unwrap();
    assert_eq!(summary.point_count, 8);
    assert!(summary.keyframes.len() <= 8);
    let gate = gate_states(&summary.state(), &summary.state(), &AfLamConfig::default());
    assert!(gate.is_some());
}

#[test]
fn grid_limits_candidates_to_neighbors() {
    let mut grid = SpatialGrid::new(100.0, 1.0);
    grid.insert(0, 0.0, [0.0, 0.0, 0.0]);
    grid.insert(1, 0.0, [100_000.0, 0.0, 0.0]);
    let neighbors = grid.neighbors(0.0, [0.0, 0.0, 0.0]);
    assert_eq!(neighbors, vec![0]);
}

#[test]
fn three_sources_form_one_cluster_and_membership() {
    let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
    let tracks = vec![
        track(1, 1, 0.0, 0.0),
        track(2, 2, 2.0, 0.0),
        track(3, 3, 4.0, 0.0),
    ];
    let sources = vec![profile(1), profile(2), profile(3)];
    let output = engine.run(&tracks, &sources).unwrap();
    assert_eq!(output.fused_tracks.len(), 1);
    assert_eq!(output.fused_tracks[0].sources.len(), 3);
    assert_eq!(output.memberships.len(), 3);
    assert!(output.fused_tracks[0].confidence >= 0.9);
}

#[test]
fn two_targets_stay_separate_across_sources() {
    let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
    let tracks = vec![
        track(1, 1, 0.0, 0.0),
        track(1, 2, 10_000.0, 0.0),
        track(2, 3, 2.0, 0.0),
        track(2, 4, 10_002.0, 0.0),
    ];
    let sources = vec![profile(1), profile(2)];
    let output = engine.run(&tracks, &sources).unwrap();
    assert_eq!(output.fused_tracks.len(), 2);
}

#[test]
fn source_uniqueness_is_preserved() {
    let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
    let tracks = vec![
        track(1, 1, 0.0, 0.0),
        track(2, 2, 2.0, 0.0),
        track(3, 3, 4.0, 0.0),
    ];
    let sources = vec![profile(1), profile(2), profile(3)];
    let output = engine.run(&tracks, &sources).unwrap();
    for fused in &output.fused_tracks {
        let unique: std::collections::BTreeSet<_> =
            fused.members.iter().map(|member| member.source).collect();
        assert_eq!(unique.len(), fused.members.len());
    }
}

#[test]
fn anchor_is_the_highest_reliability_source() {
    let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
    let tracks = vec![track(1, 1, 0.0, 0.0), track(2, 2, 1.0, 0.0)];
    let mut low = profile(1);
    low.reliability = 0.5;
    let mut high = profile(2);
    high.reliability = 0.95;
    let output = engine.run(&tracks, &[low, high]).unwrap();
    assert_eq!(output.source_order[0], SourceId(2));
    assert_eq!(output.fused_tracks[0].anchor, SourceId(2));
}

#[test]
fn split_weak_members_keeps_the_strong_ones() {
    let summary = summarize_track(&track(1, 1, 0.0, 0.0), 8).unwrap();
    let mut fused = FusedTrack::from_summary(FusedId(1), &summary, SourceId(1));
    fused.members.push(Membership {
        fused_id: FusedId(1),
        source: SourceId(2),
        track_id: TrackId(2),
        q: 0.4,
        weight: 1.0,
        status: MembershipStatus::Accepted,
        time: 0.0,
    });
    fused.sources.insert(SourceId(2));
    assert_eq!(split_weak_members(&mut fused, 0.7), 1);
    assert_eq!(fused.members.len(), 1);
    assert_eq!(fused.sources.len(), 1);
}

#[test]
fn merge_duplicate_fused_combines_disjoint_sources() {
    let summary = summarize_track(&track(1, 1, 0.0, 0.0), 8).unwrap();
    let left = FusedTrack::from_summary(FusedId(1), &summary, SourceId(1));
    let summary_two = summarize_track(&track(2, 2, 1.0, 0.0), 8).unwrap();
    let mut right = FusedTrack::from_summary(FusedId(2), &summary_two, SourceId(2));
    right.confidence = 0.95;
    let scorer: Arc<dyn track_core::PairScorer> = Arc::new(GeometryScorer::default());
    let mut fused = vec![left, right];
    let merged = merge_duplicate_fused(
        &mut fused,
        &FusionEngine::default(),
        scorer.as_ref(),
        &AfLamConfig::default(),
    );
    assert_eq!(merged, 1);
    assert_eq!(fused.len(), 1);
    assert_eq!(fused[0].sources.len(), 2);
}

#[test]
fn full_pipeline_is_deterministic() {
    let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
    let tracks = vec![
        track(1, 1, 0.0, 0.0),
        track(1, 2, 10_000.0, 0.0),
        track(2, 3, 1.0, 0.0),
        track(2, 4, 10_001.0, 0.0),
        track(3, 5, 2.0, 0.0),
        track(3, 6, 10_002.0, 0.0),
    ];
    let profiles = vec![profile(1), profile(2), profile(3)];
    let first = engine.run(&tracks, &profiles).unwrap();
    let second = engine.run(&tracks, &profiles).unwrap();
    assert_eq!(first.memberships, second.memberships);
    assert_eq!(first.source_order, second.source_order);
}

#[test]
fn normal_performance_20_sources_100_tracks() {
    let sources = 20u32;
    let targets = 100u64;
    let mut tracks = Vec::with_capacity((sources as usize) * (targets as usize));
    for source in 1..=sources {
        for target in 0..targets {
            tracks.push(track(
                source,
                u64::from(source) * 10_000 + target + 1,
                target as f64 * 10_000.0,
                0.0,
            ));
        }
    }
    let profiles: Vec<_> = (1..=sources).map(profile).collect();
    let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
    let started = Instant::now();
    let output = engine.run(&tracks, &profiles).unwrap();
    let elapsed = started.elapsed();
    assert_eq!(output.fused_tracks.len(), targets as usize);
    println!(
        "normal performance: {:?}, fused={}",
        elapsed,
        output.fused_tracks.len()
    );
    assert!(elapsed.as_secs_f64() < 5.0, "pipeline took {elapsed:?}");
}

#[test]
#[ignore = "heavy 100 x 1000 performance probe; run explicitly"]
fn heavy_performance_100_sources_1000_tracks() {
    let sources = 100u32;
    let tracks_per_source = 1000u64;
    let mut tracks = Vec::with_capacity(sources as usize * tracks_per_source as usize);
    for source in 1..=sources {
        for target in 0..tracks_per_source {
            tracks.push(track(
                source,
                u64::from(source) * 1_000_000 + target + 1,
                target as f64 * 10_000.0,
                0.0,
            ));
        }
    }
    let profiles: Vec<_> = (1..=sources).map(profile).collect();
    // 100 个源可能覆盖同一目标，重载测试必须允许簇到 100。
    let config = AfLamConfig {
        max_cluster_size: 100,
        ..AfLamConfig::default()
    };
    let engine = AfLamEngine::geometry(config).unwrap();
    let started = Instant::now();
    let output = engine.run(&tracks, &profiles).unwrap();
    let elapsed = started.elapsed();
    assert_eq!(output.fused_tracks.len(), tracks_per_source as usize);
    println!(
        "heavy performance: {:?}, fused={}",
        elapsed,
        output.fused_tracks.len()
    );
    assert!(
        elapsed.as_secs_f64() < 60.0,
        "heavy pipeline took {elapsed:?}"
    );
}

#[test]
fn max_cluster_size_splits_dense_overlap() {
    let config = AfLamConfig {
        top_k: 64,
        max_cluster_size: 32,
        ..AfLamConfig::default()
    };
    let engine = AfLamEngine::geometry(config).unwrap();
    let tracks: Vec<_> = (1..=40)
        .map(|source| track(source, u64::from(source), 0.0, 0.0))
        .collect();
    let profiles: Vec<_> = (1..=40).map(profile).collect();
    let output = engine.run(&tracks, &profiles).unwrap();
    assert!(output.fused_tracks.len() >= 2);
    assert!(
        output
            .fused_tracks
            .iter()
            .all(|fused| fused.sources.len() <= 32)
    );
}

#[test]
fn pipeline_accepts_a_gbdt_scorer() {
    use track_association::{GbdtModel, GbdtScorer, GbdtTree, TreeNode};
    let scorer = GbdtScorer {
        model: GbdtModel {
            trees: vec![GbdtTree {
                nodes: vec![TreeNode::Leaf(4.0)],
            }],
            bias: 0.0,
            learning_rate: 1.0,
        },
        calibrator: track_association::Calibrator::Identity,
    };
    let engine = AfLamEngine::new(AfLamConfig::default(), Arc::new(scorer)).unwrap();
    let tracks = vec![track(1, 1, 0.0, 0.0), track(2, 2, 2.0, 0.0)];
    let profiles = vec![profile(1), profile(2)];
    let output = engine.run(&tracks, &profiles).unwrap();
    assert_eq!(output.fused_tracks.len(), 1);
    assert_eq!(output.fused_tracks[0].sources.len(), 2);
}
