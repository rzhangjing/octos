//! 纯 Rust 聚类桥接层的集成测试。
//!
//! 每个测试各用一份点云，验证四条性质：
//!
//! 1. 每个可用算法至少能找到三个分离良好团簇中的两个；
//! 2. 两种 K-Means 实现的轮廓系数都高于 0.5；
//! 3. 合成点云本身对 `(points, clusters, seed)` 是确定性的；
//! 4. 同种子的两次运行在簇数与噪声数上一致，且比较表逐行列出全部八个算法。
//!
//! `Algo::Kmeans` 依赖仅支持 nightly 的 `kmeans` crate；未开启 `nightly-kmeans`
//! 特性（根工作区的默认状态）时，它那一行是已文档化的错误，因此除非特性打开，
//! 下面的检查都会跳过它。
//!
//! 这些用例只依赖纯数据与 CPU，不需要网络、GPU 或任何外部文件；
//! 单个用例耗时不到 1 秒，可以放心在 CI 中全量运行。
//!
//! 测试的取向是「性质断言」而非「数值快照」：只要求簇数达到下界、评分落在
//! 合理范围、同种子结果可复现，避免因浮点实现差异或库版本升级而误报。

use std::sync::atomic::AtomicBool;

use models_core::cluster::{self, Algo};

// ---------------------------------------------------------------------------
// 测试数据：固定点数与种子，保证断言可复现
// ---------------------------------------------------------------------------

/// 大多数用例使用的点数（足以形成三个可分辨的团簇）。
///
/// 150 点是「小到跑得快、大到每个簇仍有足够样本」的折中；
/// 少于 `clusters` 的两倍时，簇会被噪声挤掉，断言失去意义。
const TEST_POINTS: usize = 150;
/// 固定随机种子，保证测试可复现。
///
/// 换种子通常也能通过，但固定值让失败可精确重现。
const TEST_SEED: u64 = 7;

/// 当前构建是否可用 `kmeans` crate（即是否开启了 `nightly-kmeans` 特性）。
///
/// 默认根工作区不开启它，因此相关用例会跳过 `Algo::Kmeans`。
/// 用 `cfg!` 而不是 `#[cfg]`，让跳过逻辑保持在一个普通 `if` 里、可读性更好。
fn kmeans_available() -> bool {
    cfg!(feature = "nightly-kmeans")
}

// ---------------------------------------------------------------------------
// 用例
// ---------------------------------------------------------------------------

/// 每个可用算法都应找到至少两个簇、轮廓系数有限、且不含空簇。
///
/// 用 `TEST_POINTS` / `3` / `TEST_SEED` 这一组固定参数，是为了让失败信息
/// 可以直接复现：同样的输入在任何机器上都应给出同样的簇数。
///
/// 断言分三层：点数是输入的回显、簇数体现聚类质量、`groups` 体现统计正确性。
/// 任一层失败都能定位到具体算法（错误消息里带 `algo.name()`）。
#[test]
fn every_available_algorithm_finds_at_least_two_of_three_blobs() {
    for algo in Algo::ALL {
        // 默认构建下 `kmeans` crate 不可用，跳过它而不是期待它失败。
        if algo == Algo::Kmeans && !kmeans_available() {
            continue;
        }
        let outcome = cluster::execute(algo, TEST_POINTS, 3, TEST_SEED)
            .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));

        // 第一层：点云规模必须原样回显。
        assert_eq!(outcome.points, TEST_POINTS, "{}", algo.name());
        // 第二层：三个团簇里至少应识别出两个。
        assert!(
            outcome.clusters >= 2,
            "{} found only {} clusters (noise {})",
            algo.name(),
            outcome.clusters,
            outcome.noise
        );
        // 第三层：评分必须是有限值（NaN/inf 说明距离计算出错）。
        assert!(
            outcome.silhouette.is_finite(),
            "{} produced a non-finite silhouette",
            algo.name()
        );
        // 空簇说明 summarize 的分组逻辑出错（例如标签与点数错位）。
        assert!(
            outcome.groups.iter().all(|group| group.count > 0),
            "{} returned an empty cluster",
            algo.name()
        );
    }
}

/// 两种 K-Means 在 600 点 / 3 簇上都应超过 0.5 的轮廓系数。
///
/// 这里换用更大的点云（600 点、种子 42），让轮廓系数更稳定；
/// 少于 0.5 通常意味着 k-means++ 初始化或质心更新写错了。
///
/// 只断言两种 K-Means，不给密度类算法设下界：DBSCAN/OPTICS/HDBSCAN 的
/// 评分随 `eps` 与最小点数变化，用固定下界会绑定当前参数取值。
#[test]
fn both_kmeans_implementations_score_above_half_silhouette() {
    let mut algorithms = vec![Algo::LinfaKmeans];
    if kmeans_available() {
        algorithms.push(Algo::Kmeans);
    }
    for algo in algorithms {
        let outcome = cluster::execute(algo, 600, 3, 42)
            .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
        assert!(
            outcome.silhouette > 0.5,
            "{} silhouette {:.3} should beat 0.5",
            algo.name(),
            outcome.silhouette
        );
    }
}

/// 同一 `(algo, points, clusters, seed)` 的两次运行必须给出相同的簇数与噪声数。
///
/// 只比较这两个整数指标，不比较质心：浮点求和顺序可能变化，
/// 而簇数量对同一种子应当是稳定不变的。
///
/// 这条断言是「可复现」承诺的守门人：任何在算法里引入未播种随机源、
/// 或依赖哈希遍历顺序的改动，都会在这里暴露。
#[test]
fn same_seed_produces_the_same_cluster_counts() {
    for algo in Algo::ALL {
        if algo == Algo::Kmeans && !kmeans_available() {
            continue;
        }
        let first = cluster::execute(algo, TEST_POINTS, 3, TEST_SEED)
            .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
        let second = cluster::execute(algo, TEST_POINTS, 3, TEST_SEED)
            .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
        assert_eq!(
            first.clusters,
            second.clusters,
            "{} cluster count changed between identical runs",
            algo.name()
        );
        assert_eq!(
            first.noise,
            second.noise,
            "{} noise count changed between identical runs",
            algo.name()
        );
    }
}

/// 点云确定性 + 进程内入口的进度/渲染约定。
///
/// 具体验证：同种子点云逐位相同、换种子不同；`run_cluster` 为每个算法恰好
/// 上报一行进度，比较表与最终报告都包含每个算法的名字。
///
/// 最后一条断言给出“失败算法数”的预期：默认构建下只有 `Algo::Kmeans`
/// 因缺少 nightly 特性而失败，开启该特性后应为 0。
#[test]
fn the_cloud_is_deterministic_and_comparable() {
    let first = cluster::synthetic(TEST_POINTS, 3, TEST_SEED);
    let second = cluster::synthetic(TEST_POINTS, 3, TEST_SEED);
    assert_eq!(first.points, second.points);
    assert_eq!(first.truth, second.truth);
    assert_eq!(first.outliers, second.outliers);
    assert_eq!(first.len(), TEST_POINTS);

    let other = cluster::synthetic(TEST_POINTS, 3, TEST_SEED + 1);
    assert_ne!(first.points, other.points);

    // 进程内入口为每个算法上报恰好一行进度，渲染结果里也包含每个算法的名字。
    let cancel = AtomicBool::new(false);
    let mut lines = Vec::new();
    let summary = cluster::run_cluster(
        Some("all"),
        TEST_POINTS,
        3,
        TEST_SEED,
        &mut |line| lines.push(line.to_owned()),
        &cancel,
    )
    .expect("all algorithms report a table");
    for algo in Algo::ALL {
        assert!(
            summary.rendered.contains(algo.name()),
            "missing {}",
            algo.name()
        );
        assert!(
            lines.iter().any(|line| line.starts_with(algo.name())),
            "missing progress line for {}",
            algo.name()
        );
        assert!(
            summary.table.contains(algo.name()),
            "missing table row for {}",
            algo.name()
        );
    }
    // 未开特性时只有 `Algo::Kmeans` 会失败，其余算法必须全部成功。
    assert_eq!(
        summary.failures.len(),
        if kmeans_available() { 0 } else { 1 }
    );
}

/// 预先置位的取消令牌必须在生成表格之前就中止整个调用。
///
/// `run_cluster` 在进入算法循环之前就检查令牌，因此这里一个算法都不会跑，
/// 返回的必须是「已取消」而不是「全部成功」或「参数错误」。
#[test]
fn a_cancelled_cluster_run_stops_before_the_table() {
    // 直接把令牌置为 true，模拟用户在开始前按下了停止。
    let cancel = AtomicBool::new(true);
    // 空回调：取消路径不应产生任何进度行。
    let error = cluster::run_cluster(Some("all"), TEST_POINTS, 3, TEST_SEED, &mut |_| {}, &cancel)
        .expect_err("a pre-set token must cancel the table");
    assert!(error.is_cancelled());
}
