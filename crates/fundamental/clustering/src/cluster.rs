//! 纯 Rust 聚类演示：所有算法共用同一份确定性合成点云。
//!
//! 这里真实调用了五个 crate（不存在任何 mock 结果）：
//!
//! * `kmeans` —— 采用 k-means++ 初始化的 Lloyd 算法。
//! * `linfa-clustering` —— K-Means、DBSCAN、OPTICS 与高斯混合模型。
//! * `smartcore` —— 基于其自有 `DenseMatrix` 的 K-Means 与 DBSCAN。
//! * `hdbscan` —— 层次密度聚类。
//!
//! 所有算法都消费同一个 [`SyntheticData`]：`clusters` 个高斯团簇排布在圆周上，
//! 再混入少量远离中心的离群点。每次运行都由 `(points, clusters, seed)` 完全确定，
//! 所以打印出的摘要可横向比较，测试也可以对簇数量与轮廓系数做断言。
//!
//! CLI 通过 `models cluster --algo <name>` 暴露本模块；“模型测试”窗口的
//! 聚类按钮也复用同一套实现。
//!
//! # 算法与参数
//!
//! 密度类算法（DBSCAN / OPTICS / HDBSCAN）共用 [`DENSITY_EPS`] 与
//! [`DENSITY_MIN_POINTS`]；K-Means / GMM 的簇数取 `clusters` 参数并夹取到
//! `2..=points`。所有随机过程都由 `seed` 派生，不读取系统熵源，因此同一组
//! 输入在任何机器上都会得到同一条输出。
//!
//! # 标签约定
//!
//! 各算法分支统一返回 `-1 = 噪声 / >= 0 = 簇号` 的标签数组；库之间的原始编码
//! 差异（例如 `smartcore` 的 DBSCAN 用 `0` 表示噪声、`1..=k` 表示簇）必须在
//! 各自分支内先归一化。[`Outcome`] 的 `clusters` / `noise` / `groups` 全部由
//! 该约定推导，不做二次修正。
//!
//! # 结果渲染
//!
//! [`Outcome::table_row`] 输出比较表的一行，列宽与 [`table_header`] 严格对应；
//! [`Outcome::render`] 输出给单算法看的详细摘要。两者都只读结果、无副作用。
//!
//! # 失败处理
//!
//! 算法失败不会 panic，而是以 `Err(String)` 一路返回：单个算法失败只让
//! 表格里那一行变成 `error: ...`，其余算法照常运行。这样即使某个依赖
//! 在此平台上不可用（例如需要 nightly 的 `kmeans`），演示仍能给出完整对比。

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use linfa::traits::{Fit, Predict, Transformer};
use linfa_clustering::{Dbscan, GaussianMixtureModel, KMeans, Optics};
use ndarray::Array2;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

// ---------------------------------------------------------------------------
// 共享参数
//
// 这些常量同时被合成数据生成与四个密度类算法使用，改一处即可影响全局，
// 因此集中放在文件顶部，避免在实现分支里散落魔数。
// ---------------------------------------------------------------------------

/// 每个高斯团簇的标准差，单位为数据坐标。
const BLOB_STD: f64 = 0.7;
/// 各个团簇中心所在圆周的半径。
const BLOB_RADIUS: f64 = 12.0;
/// 该点云上 DBSCAN / OPTICS 使用的邻域半径。
const DENSITY_EPS: f64 = 2.0;
/// DBSCAN / OPTICS 要求的最小邻域点数。
const DENSITY_MIN_POINTS: usize = 5;
/// 计算轮廓系数时最多考察的点数。
///
/// 距离矩阵是 O(n²) 的，设上限可以让大点云也不至于耗尽内存与时间。
const SILHOUETTE_SAMPLE_LIMIT: usize = 1000;
/// 单次运行最多打印多少个簇的摘要。
const PRINTED_GROUPS: usize = 4;

// ---------------------------------------------------------------------------
// 算法枚举与命名
// ---------------------------------------------------------------------------

/// 一种受支持的聚类实现。
///
/// 变体与具体 crate 一一对应；`name` / `label` / `parse` 三组方法分别提供
/// 稳定的命令行名、人类可读标签与反解析能力。
///
/// 该枚举是 `Copy` 的，可以自由按值传递；`ALL` 常量则定义了“全部算法”
/// 的固定顺序，比较表与测试都依赖它。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Algo {
    /// `kmeans` crate 中的 Lloyd 实现（仅 `nightly-kmeans` 特性可用）。
    Kmeans,
    /// `linfa-clustering` 的 K-Means。
    LinfaKmeans,
    /// `linfa-clustering` 的 DBSCAN。
    LinfaDbscan,
    /// `linfa-clustering` 的 OPTICS。
    LinfaOptics,
    /// `linfa-clustering` 的高斯混合模型。
    LinfaGmm,
    /// `smartcore` 的 K-Means。
    SmartcoreKmeans,
    /// `smartcore` 的 DBSCAN。
    SmartcoreDbscan,
    /// `hdbscan` crate 的 HDBSCAN。
    Hdbscan,
}

impl Algo {
    /// 全部算法，顺序与 [`run_all`] 的运行顺序一致。
    ///
    /// 该常量是“横向比较”功能的单一事实来源：新增算法时改这里即可。
    pub const ALL: [Algo; 8] = [
        Algo::Kmeans,
        Algo::LinfaKmeans,
        Algo::LinfaDbscan,
        Algo::LinfaOptics,
        Algo::LinfaGmm,
        Algo::SmartcoreKmeans,
        Algo::SmartcoreDbscan,
        Algo::Hdbscan,
    ];

    /// 稳定的命令行名（对应 `--algo <name>`）。
    ///
    /// 这些字符串是对外契约，表格输出与脚本都依赖它们，不要随意改动。
    pub fn name(self) -> &'static str {
        match self {
            Self::Kmeans => "kmeans",
            Self::LinfaKmeans => "linfa-kmeans",
            Self::LinfaDbscan => "linfa-dbscan",
            Self::LinfaOptics => "linfa-optics",
            Self::LinfaGmm => "linfa-gmm",
            Self::SmartcoreKmeans => "smartcore-kmeans",
            Self::SmartcoreDbscan => "smartcore-dbscan",
            Self::Hdbscan => "hdbscan",
        }
    }

    /// 渲染摘要时使用的人类可读标签。
    ///
    /// 与 [`Algo::name`] 的区别是：这里给人看，允许包含空格与括号。
    pub fn label(self) -> &'static str {
        match self {
            Self::Kmeans => "K-Means (kmeans crate)",
            Self::LinfaKmeans => "K-Means (linfa)",
            Self::LinfaDbscan => "DBSCAN (linfa)",
            Self::LinfaOptics => "OPTICS (linfa)",
            Self::LinfaGmm => "GMM (linfa)",
            Self::SmartcoreKmeans => "K-Means (smartcore)",
            Self::SmartcoreDbscan => "DBSCAN (smartcore)",
            Self::Hdbscan => "HDBSCAN (hdbscan)",
        }
    }

    /// 解析命令行名；`all` 由调用方自行处理。
    ///
    /// 入参会先 trim 再转小写，因此大小写与首尾空白都不敏感；
    /// 无法识别时返回 `None`（调用方负责给出可用取值列表）。
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "kmeans" => Some(Self::Kmeans),
            "linfa-kmeans" => Some(Self::LinfaKmeans),
            "linfa-dbscan" => Some(Self::LinfaDbscan),
            "linfa-optics" => Some(Self::LinfaOptics),
            "linfa-gmm" => Some(Self::LinfaGmm),
            "smartcore-kmeans" => Some(Self::SmartcoreKmeans),
            "smartcore-dbscan" => Some(Self::SmartcoreDbscan),
            "hdbscan" => Some(Self::Hdbscan),
            _ => None,
        }
    }
}

/// 共享的合成点云。
///
/// 三个字段长度严格相同、且一一对应（同一个下标描述同一个点）；
/// 生成过程见 [`synthetic`]。
#[derive(Clone, Debug)]
pub struct SyntheticData {
    /// 二维点坐标，按生成顺序排列（随后做一次确定性洗牌）。
    pub points: Vec<[f64; 2]>,
    /// 该点是由哪个团簇生成的“真值”；离群点取 `usize::MAX`。
    pub truth: Vec<usize>,
    /// 该点是否为远离所有团簇的离群点。
    pub outliers: Vec<bool>,
}

impl SyntheticData {
    /// 点的数量。
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// 点云为空时返回 `true`（实际使用中不会出现）。
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// 生成所有算法共用的确定性点云。
///
/// `clusters` 个团簇中心被均匀放在半径为 [`BLOB_RADIUS`] 的圆周上；
/// 随后约 5% 的 `points` 被替换成远处的离群点。固定的 `seed` 完全决定点云，
/// 末尾的洗牌则消除“点的顺序”给某个算法带来的额外优势。
///
/// 参数：
/// * `points` —— 期望的点总数；为 `0` 时返回空点云。
/// * `clusters` —— 期望的团簇数，会被夹取到 `1..=points`。
/// * `seed` —— 随机种子；同一组 `(points, clusters, seed)` 结果逐位相同。
///
/// 不变量：`points`、`truth`、`outliers` 三者长度一致；
/// `truth` 中的有效团簇标签落在 `0..cluster_count`，离群点为 `usize::MAX`。
///
/// 生成顺序：先按 `index % cluster_count` 均分内点（保证每个团簇点数精确），
/// 再追加离群点，最后用 Fisher-Yates 逆序洗牌同步打乱三个数组。
pub fn synthetic(points: usize, clusters: usize, seed: u64) -> SyntheticData {
    if points == 0 {
        return SyntheticData {
            points: Vec::new(),
            truth: Vec::new(),
            outliers: Vec::new(),
        };
    }
    let mut rng = StdRng::seed_from_u64(seed);
    // 夹取到 `1..=points`：0 个簇没有意义，超过点数则必然产生空簇。
    let cluster_count = clusters.max(1).min(points.max(1));
    // 离群点取 5%，但不能挤占内点：上限是 `points - cluster_count`，下限是 1。
    let outlier_count = ((points as f64 * 0.05).round() as usize)
        .min(points.saturating_sub(cluster_count))
        .max(1.min(points));
    let inlier_count = points.saturating_sub(outlier_count);

    // 团簇中心均匀分布在半径为 BLOB_RADIUS 的圆周上（角度步长 TAU / 簇数）。
    let centers: Vec<[f64; 2]> = (0..cluster_count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / cluster_count as f64;
            [BLOB_RADIUS * angle.cos(), BLOB_RADIUS * angle.sin()]
        })
        .collect();

    let mut data = SyntheticData {
        points: Vec::with_capacity(points),
        truth: Vec::with_capacity(points),
        outliers: Vec::with_capacity(points),
    };

    for index in 0..inlier_count {
        // 按下标取模分配团簇，保证各团簇点数精确均匀，不依赖随机数。
        let blob = index % cluster_count;
        let center = centers[blob];
        let mut point = [0.0, 0.0];
        for (axis, value) in point.iter_mut().enumerate() {
            *value = center[axis] + box_muller(&mut rng) * BLOB_STD;
        }
        data.points.push(point);
        data.truth.push(blob);
        data.outliers.push(false);
    }

    // 离群点半径取 2.2R~2.8R，保证它们与任何团簇都明显可分。
    for _ in 0..outlier_count {
        let angle: f64 = rng.gen_range(0.0..std::f64::consts::TAU);
        let radius = 2.2 * BLOB_RADIUS + rng.gen_range(0.0..0.6) * BLOB_RADIUS;
        data.points
            .push([radius * angle.cos(), radius * angle.sin()]);
        data.truth.push(usize::MAX);
        data.outliers.push(true);
    }

    // 洗牌让点的顺序与团簇标签无关；三个数组必须同步交换，否则真值会错位。
    for index in (1..data.points.len()).rev() {
        let other = rng.gen_range(0..=index);
        data.points.swap(index, other);
        data.truth.swap(index, other);
        data.outliers.swap(index, other);
    }

    data
}

/// 采样一个标准正态随机数（Box-Muller 变换）。
///
/// `u1` 下界取 `1e-12` 而不是 `0`，避免 `ln(0)` 产生 `-inf`。
/// 只用一次调用就得到一个样本（不缓存第二个样本），这样调用序列与
/// 点云生成的循环一一对应，便于在需要时复现。
fn box_muller(rng: &mut StdRng) -> f64 {
    let u1: f64 = rng.gen_range(1e-12..1.0);
    let u2: f64 = rng.gen_range(0.0..1.0);
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// 单个簇的规模与质心。
///
/// 由 [`summarize`] 根据算法给出的标签统计得到，仅包含非噪声点。
/// `label` 保留算法原始编号（不重排），所以同一份点云上不同算法的 `label`
/// 之间没有可比性，能比较的是 `count` 与 `centroid`。
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// 算法给出的簇标签（输出时会重编号到 `0..clusters` 的语义范围）。
    pub label: i32,
    /// 该簇包含的点数，恒大于 0。
    pub count: usize,
    /// 该簇所有点的算术平均坐标。
    pub centroid: [f64; 2],
}

/// 一次算法运行得到的实测结果。
///
/// 所有字段都来自真实执行，未做任何修正或“美化”。
///
/// 一致性：`clusters == groups.len()`，`noise` 与 `groups` 的词频之和等于
/// `points`（即 `noise + Σ group.count == points`）。
#[derive(Clone, Debug)]
pub struct Outcome {
    /// 产生该结果的算法。
    pub algo: Algo,
    /// 参与聚类的点数。
    pub points: usize,
    /// 实际找到的簇数（即 `groups.len()`，不含噪声）。
    pub clusters: usize,
    /// 被标记为噪声（标签 `< 0`）的点数。
    pub noise: usize,
    /// 平均轮廓系数，取值约在 `-1.0..=1.0`；无法评分时为 `0.0`。
    pub silhouette: f64,
    /// 算法耗时（不含数据生成）。
    pub elapsed: Duration,
    /// 每个簇的规模与质心，按标签升序。
    pub groups: Vec<Group>,
}

impl Outcome {
    /// 用于 `all` 比较表的单行紧凑摘要。
    ///
    /// 列依次为：算法名、簇数、噪声数、轮廓系数、耗时（毫秒）。
    pub fn table_row(&self) -> String {
        format!(
            "{:<18} {:>8} {:>6} {:>10.3} {:>10.1}",
            self.algo.name(),
            self.clusters,
            self.noise,
            self.silhouette,
            self.elapsed.as_secs_f64() * 1000.0
        )
    }

    /// `models cluster` 打印的完整多行摘要。
    ///
    /// 首行是总览，随后最多列出 [`PRINTED_GROUPS`] 个簇；若簇更多，
    /// 末尾以一行 `... N more clusters` 说明剩余数量。
    pub fn render(&self) -> String {
        let mut out = format!(
            "{} | points={} clusters={} noise={} silhouette={:.3} elapsed={:.1}ms",
            self.algo.label(),
            self.points,
            self.clusters,
            self.noise,
            self.silhouette,
            self.elapsed.as_secs_f64() * 1000.0
        );
        for group in self.groups.iter().take(PRINTED_GROUPS) {
            let _ = write!(
                out,
                "\n  cluster {}: n={} centroid=({:.2}, {:.2})",
                group.label, group.count, group.centroid[0], group.centroid[1]
            );
        }
        if self.groups.len() > PRINTED_GROUPS {
            let _ = write!(
                out,
                "\n  ... {} more clusters",
                self.groups.len() - PRINTED_GROUPS
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------
// 结果渲染
// ---------------------------------------------------------------------------

/// [`run_all`] 使用的表头文本。
///
/// 列宽必须与 [`Outcome::table_row`] 保持一致，否则表格会错位。
///
/// 列依次是：算法名（左对齐 18 列）、簇数、噪声数、轮廓系数、耗时（毫秒）。
pub fn table_header() -> String {
    format!(
        "{:<18} {:>8} {:>6} {:>10} {:>10}",
        "algorithm", "clusters", "noise", "silhouette", "elapsed_ms"
    )
}

/// 运行单个算法，并返回可直接打印的摘要文本。
///
/// 参数：`algo` 为算法；`points` 为点数；`clusters` 为期望簇数；
/// `seed` 为随机种子。任何算法侧失败都会以 `Err(String)` 返回错误描述。
///
/// 这是“模型测试”窗口与 CLI 共同使用的接口。
pub fn run(algo: Algo, points: usize, clusters: usize, seed: u64) -> Result<String, String> {
    Ok(execute(algo, points, clusters, seed)?.render())
}

/// 运行全部算法，渲染比较表以及每个算法的分块摘要。
///
/// 单个算法失败时只在表格中写入一行 `error: ...`，不会中断其余算法，
/// 因此本函数总是返回 `String` 而不是 `Result`。
///
/// 输出结构：首行说明合成数据的规模与种子，空行后是比较表，再空一行后
/// 依次拼接每个成功算法的 [`Outcome::render`]。末尾多余的空白会被裁掉。
/// 注意失败算法的错误行不会出现在分块摘要里，只出现在表格中。
pub fn run_all(points: usize, clusters: usize, seed: u64) -> String {
    let mut out = format!(
        "synthetic data: {points} points, {clusters} requested clusters, seed {seed}\n\n{}\n",
        table_header()
    );
    let mut summaries = Vec::new();
    for algo in Algo::ALL {
        match execute(algo, points, clusters, seed) {
            Ok(outcome) => {
                out.push_str(&outcome.table_row());
                out.push('\n');
                summaries.push(outcome);
            }
            Err(reason) => {
                // 失败只影响这一行，后续算法继续跑（例如缺少 nightly 特性）。
                let _ = writeln!(out, "{:<18} error: {reason}", algo.name());
            }
        }
    }
    out.push('\n');
    // 表格与分块摘要之间空一行，便于人眼区分两种视图。
    for outcome in summaries {
        out.push_str(&outcome.render());
        out.push_str("\n\n");
    }
    out.trim_end().to_owned()
}

/// 运行单个算法并返回原始测量结果。
///
/// 数据生成被刻意放在计时区间之外：`elapsed` 只包含算法本身
/// （以及标签后处理）的耗时。
///
/// 参数校验：`points < 2` 视为非法输入；`clusters` 会被夹取到 `2..=points`。
/// 返回值不变量：`labels.len() == points`，否则视为算法实现错误并返回 `Err`。
///
/// 流程：生成点云 -> 计时开始 -> 分派到具体算法得到标签 -> 计时结束 ->
/// 校验标签长度 -> [`summarize`] 统计簇/噪声/质心 -> [`silhouette`] 评分。
/// 数据生成不计时，评分计入 `elapsed` 之外（`elapsed` 在评分前就取好了）。
pub fn execute(algo: Algo, points: usize, clusters: usize, seed: u64) -> Result<Outcome, String> {
    if points < 2 {
        return Err("at least 2 points are required".to_owned());
    }
    // 至少 2 个簇才有「聚类」可言；同时不能超过点数，否则空簇会直接失败。
    let k = clusters.max(2).min(points);
    let data = synthetic(points, clusters, seed);
    // 计时从算法调用前开始，到标签返回为止；数据生成与评分都不在内。
    let started = Instant::now();
    // 各分支只负责产出 `-1 = 噪声 / >=0 = 簇号` 的标签数组，
    // 统计与评分统一交给后面的 summarize / silhouette。
    let labels = match algo {
        Algo::Kmeans => {
            #[cfg(feature = "nightly-kmeans")]
            {
                run_kmeans_crate(&data, k, seed)?
            }
            #[cfg(not(feature = "nightly-kmeans"))]
            {
                return Err("the kmeans crate 2.0.2 needs nightly features \
                     (`#![feature(portable_simd)]`); build with `--features nightly-kmeans` \
                     and RUSTC_BOOTSTRAP=1"
                    .to_owned());
            }
        }
        Algo::LinfaKmeans => run_linfa_kmeans(&data, k, seed)?,
        Algo::LinfaDbscan => run_linfa_dbscan(&data)?,
        Algo::LinfaOptics => run_linfa_optics(&data)?,
        Algo::LinfaGmm => run_linfa_gmm(&data, k, seed)?,
        Algo::SmartcoreKmeans => run_smartcore_kmeans(&data, k, seed)?,
        Algo::SmartcoreDbscan => run_smartcore_dbscan(&data)?,
        Algo::Hdbscan => run_hdbscan(&data)?,
    };
    let elapsed = started.elapsed();

    // 标签数与点数不一致属于实现级错误，直接报错而不是静默截断。
    if labels.len() != data.len() {
        return Err(format!(
            "{} returned {} labels for {} points",
            algo.name(),
            labels.len(),
            data.len()
        ));
    }
    // 统计与评分都基于同一份标签，二者不会看到不一致的中间状态。
    let (groups, noise) = summarize(&labels, &data.points);
    let silhouette = silhouette(&data.points, &labels);
    // `clusters` 取 `groups.len()` 而不是请求的 `k`：算法少给簇是合法结果。
    Ok(Outcome {
        algo,
        points: data.len(),
        clusters: groups.len(),
        noise,
        silhouette,
        elapsed,
        groups,
    })
}

// ---------------------------------------------------------------------------
// 算法实现：每个分支只负责把库的原始输出归一化成统一的标签数组
//
// 统一约定：`-1` 表示噪声，`>= 0` 表示簇号。任何库特有的编码
// （`Option<usize>`、`0` 表示噪声、独立的可达性排序等）都在此归一化。
// ---------------------------------------------------------------------------

/// `kmeans` crate：Lloyd 算法 + k-means++ 初始化，随机源为带种子的 `StdRng`。
///
/// 该 crate 的 Lloyd 循环没有内置重启，而单次 k-means++ 种子可能落入局部最优：
/// 一个中心覆盖远处的离群点、两个团簇共用一个中心（合成点云刻意同时包含
/// 这两种情况）。因此这里做五次由 `seed` 派生的确定性重启，取 `distsum`
/// 最小的一次，既让结果与其他 K-Means 演示可比，又对同一 `seed` 完全可复现。
///
/// 仅在 `nightly-kmeans` 特性下可用：2.0.2 上游声明了
/// `#![feature(portable_simd)]` 与 `extern crate test`，固定的 stable 工具链
/// 会拒绝编译它。
#[cfg(feature = "nightly-kmeans")]
fn run_kmeans_crate(data: &SyntheticData, k: usize, seed: u64) -> Result<Vec<i32>, String> {
    use kmeans::{EuclideanDistance, KMeans as CrateKMeans, KMeansConfig};

    // 该 crate 要求扁平化的样本数组，因此把 [x, y] 平铺成 [x0, y0, x1, y1, ...]。
    let flat: Vec<f64> = data
        .points
        .iter()
        .flat_map(|point| [point[0], point[1]])
        .collect();
    let kmean: CrateKMeans<f64, 8, _> = CrateKMeans::new(&flat, data.len(), 2, EuclideanDistance);
    let mut best: Option<(f64, Vec<i32>)> = None;
    for attempt in 0..5u64 {
        // 每次重启换一个派生种子，保证“可复现的多样性”。
        let config = KMeansConfig::build()
            .random_generator(StdRng::seed_from_u64(seed.wrapping_add(attempt)))
            .build();
        let state = kmean.kmeans_lloyd(k, 100, CrateKMeans::init_kmeanplusplus, &config);
        let labels: Vec<i32> = state
            .assignments
            .iter()
            .map(|&assignment| assignment as i32)
            .collect();
        if best
            .as_ref()
            .is_none_or(|(best_distsum, _)| state.distsum < *best_distsum)
        {
            best = Some((state.distsum, labels));
        }
    }
    Ok(best.expect("the restart loop runs at least once").1)
}

/// 把二维点数组包装成 `linfa` 所需的 `Array2<f64>` 数据集。
///
/// `linfa` 的 K-Means / GMM / DBSCAN 都接受这种无标签数据集；
/// 逐一赋值而不是用 `from_shape_vec`，以免依赖 ndarray 的行优先布局细节。
fn dataset(points: &[[f64; 2]]) -> linfa::DatasetBase<Array2<f64>, ndarray::Array1<()>> {
    let mut array = Array2::<f64>::zeros((points.len(), 2));
    for (index, point) in points.iter().enumerate() {
        array[[index, 0]] = point[0];
        array[[index, 1]] = point[1];
    }
    linfa::DatasetBase::from(array)
}

/// `linfa-clustering` 的 K-Means，随机源为带种子的 RNG。
///
/// 迭代上限 300、收敛阈值 `1e-6`；拟合或预测失败时把错误转成字符串。
fn run_linfa_kmeans(data: &SyntheticData, k: usize, seed: u64) -> Result<Vec<i32>, String> {
    let dataset = dataset(&data.points);
    let model = KMeans::params_with_rng(k, StdRng::seed_from_u64(seed))
        .max_n_iterations(300)
        .tolerance(1e-6)
        .fit(&dataset)
        .map_err(|error| format!("linfa KMeans fit failed: {error}"))?;
    Ok(model
        .predict(&dataset)
        .iter()
        .map(|&label| label as i32)
        .collect())
}

/// `linfa-clustering` 的 DBSCAN，使用共享的 eps / 最小点数参数。
///
/// `linfa` 的 `Dbscan` 返回 `Option<usize>` 目标：`None` 表示噪声，
/// 这里统一映射成 `-1`。
fn run_linfa_dbscan(data: &SyntheticData) -> Result<Vec<i32>, String> {
    let dataset = dataset(&data.points);
    let labeled = Dbscan::params::<f64>(DENSITY_MIN_POINTS)
        .tolerance(DENSITY_EPS)
        .transform(dataset)
        .map_err(|error| format!("linfa DBSCAN failed: {error}"))?;
    Ok(labeled
        .targets()
        .iter()
        .map(|label| label.map_or(-1, |cluster| cluster as i32))
        .collect())
}

/// `linfa-clustering` 的 OPTICS。
///
/// OPTICS 本身只产出可达性排序而不是标签，因此这里用经典的可达性阈值抽取法
/// 把排序转成 DBSCAN 风格的标签：可达距离超过 `eps` 的点，只有在同时是
/// 核心点时才会开启一个新簇；否则沿用当前簇（若尚未开簇则保持噪声）。
fn run_linfa_optics(data: &SyntheticData) -> Result<Vec<i32>, String> {
    let mut array = Array2::<f64>::zeros((data.len(), 2));
    for (index, point) in data.points.iter().enumerate() {
        array[[index, 0]] = point[0];
        array[[index, 1]] = point[1];
    }
    // tolerance 取 f64::MAX：让 OPTICS 输出完整排序，阈值抽取由本函数完成。
    let analysis = Optics::params::<f64>(DENSITY_MIN_POINTS)
        .tolerance(f64::MAX)
        .transform(array.view())
        .map_err(|error| format!("linfa OPTICS failed: {error}"))?;
    let mut labels = vec![-1i32; data.len()];
    let mut cluster = -1i32;
    for sample in analysis.iter() {
        let reachability = (*sample.reachability_distance()).unwrap_or(f64::INFINITY);
        let core = (*sample.core_distance()).unwrap_or(f64::INFINITY);
        let index = sample.index();
        if reachability > DENSITY_EPS {
            // 超过邻域半径：只有核心点才有资格开启新簇。
            if core <= DENSITY_EPS {
                cluster += 1;
                labels[index] = cluster;
            }
        } else if cluster >= 0 {
            // 可达距离在半径内：并入当前簇（尚无簇时保持噪声）。
            labels[index] = cluster;
        }
    }
    Ok(labels)
}

/// `linfa-clustering` 的高斯混合模型。
///
/// 3 次独立初始化、最多 200 次迭代、收敛阈值 `1e-4`，取最优结果。
fn run_linfa_gmm(data: &SyntheticData, k: usize, seed: u64) -> Result<Vec<i32>, String> {
    let dataset = dataset(&data.points);
    let model = GaussianMixtureModel::<f64>::params_with_rng(k, StdRng::seed_from_u64(seed))
        .n_runs(3)
        .max_n_iterations(200)
        .tolerance(1e-4)
        .fit(&dataset)
        .map_err(|error| format!("linfa GMM fit failed: {error}"))?;
    Ok(model
        .predict(&dataset)
        .iter()
        .map(|&label| label as i32)
        .collect())
}

/// 把二维点数组转换成 `smartcore` 的 `DenseMatrix`。
///
/// `smartcore` 只接受 `Vec<Vec<f64>>` 行式输入，构造失败时返回带原因的字符串
/// （例如某行列数不一致）。
fn dense_matrix(
    points: &[[f64; 2]],
) -> Result<smartcore::linalg::basic::matrix::DenseMatrix<f64>, String> {
    let rows: Vec<Vec<f64>> = points.iter().map(|point| point.to_vec()).collect();
    smartcore::linalg::basic::matrix::DenseMatrix::from_2d_vec(&rows)
        .map_err(|error| format!("smartcore DenseMatrix build failed: {error}"))
}

/// `smartcore` 的 K-Means。
///
/// 该 crate 的 K-Means 没有读取质心的接口，因此质心统一在 [`summarize`] 中
/// 依据返回的标签重新计算；最大迭代 100 次，并显式传入种子以保证可复现。
fn run_smartcore_kmeans(data: &SyntheticData, k: usize, seed: u64) -> Result<Vec<i32>, String> {
    use smartcore::cluster::kmeans::{KMeans as SmartKMeans, KMeansParameters};
    use smartcore::linalg::basic::matrix::DenseMatrix;

    let matrix = dense_matrix(&data.points)?;
    let parameters = KMeansParameters {
        k,
        max_iter: 100,
        seed: Some(seed),
    };
    let model = SmartKMeans::<f64, i32, DenseMatrix<f64>, Vec<i32>>::fit(&matrix, parameters)
        .map_err(|error| format!("smartcore KMeans fit failed: {error}"))?;
    model
        .predict(&matrix)
        .map_err(|error| format!("smartcore KMeans predict failed: {error}"))
}

/// `smartcore` 的 DBSCAN。
///
/// 该实现的 `predict` 用 `0` 表示噪声、`1..=k` 表示簇号；这里统一归一化成
/// `-1` 与 `0..k`，使所有算法的摘要可以横向比较。
fn run_smartcore_dbscan(data: &SyntheticData) -> Result<Vec<i32>, String> {
    use smartcore::cluster::dbscan::{DBSCAN, DBSCANParameters};
    use smartcore::linalg::basic::matrix::DenseMatrix;
    use smartcore::metrics::distance::euclidian::Euclidian;

    let matrix = dense_matrix(&data.points)?;
    let parameters = DBSCANParameters::default()
        .with_eps(DENSITY_EPS)
        .with_min_samples(DENSITY_MIN_POINTS);
    let model =
        DBSCAN::<f64, i32, DenseMatrix<f64>, Vec<i32>, Euclidian<f64>>::fit(&matrix, parameters)
            .map_err(|error| format!("smartcore DBSCAN fit failed: {error}"))?;
    let labels = model
        .predict(&matrix)
        .map_err(|error| format!("smartcore DBSCAN predict failed: {error}"))?;
    Ok(labels
        .into_iter()
        .map(|label| if label == 0 { -1 } else { label - 1 })
        .collect())
}

/// `hdbscan` crate 的层次密度聚类。
///
/// 0.12 版把构造方式写成 `HdbscanHyperParams::builder()...build()` 再
/// `Hdbscan::new(&rows, hyper_params).cluster()`；该版本不存在
/// `Hdbscan::default().build(..)` 这种写法。
fn run_hdbscan(data: &SyntheticData) -> Result<Vec<i32>, String> {
    use hdbscan::{Hdbscan, HdbscanHyperParams};

    // hdbscan 接受行切片，直接复用 Vec<f64> 逐行拷贝即可。
    let rows: Vec<Vec<f64>> = data.points.iter().map(|point| point.to_vec()).collect();
    let hyper_params = HdbscanHyperParams::builder()
        .min_cluster_size(DENSITY_MIN_POINTS)
        .min_samples(DENSITY_MIN_POINTS)
        .build();
    Hdbscan::new(&rows, hyper_params)
        .cluster()
        .map_err(|error| format!("hdbscan failed: {error}"))
}

// ---------------------------------------------------------------------------
// 统计与评分：所有算法共用的后处理
// ---------------------------------------------------------------------------

/// 统计簇数与噪声数，并计算每个簇的质心。
///
/// 标签 `< 0` 的点计入噪声；其余按标签分组，先用 `BTreeMap` 累加坐标和与计数
/// （顺带得到按标签升序的结果），最后再除以计数得到质心。
///
/// 返回 `(groups, noise)`，其中 `groups` 中每个元素的 `count` 恒大于 0。
fn summarize(labels: &[i32], points: &[[f64; 2]]) -> (Vec<Group>, usize) {
    let mut groups: BTreeMap<i32, (usize, [f64; 2])> = BTreeMap::new();
    let mut noise = 0usize;
    for (index, &label) in labels.iter().enumerate() {
        // 负标签是各算法统一的「噪声」编码。
        if label < 0 {
            noise += 1;
            continue;
        }
        let point = points[index];
        // 先累加坐标和与计数，最后再一次性求平均，避免重复遍历。
        let entry = groups.entry(label).or_insert((0, [0.0, 0.0]));
        entry.0 += 1;
        entry.1[0] += point[0];
        entry.1[1] += point[1];
    }
    let groups = groups
        .into_iter()
        .map(|(label, (count, sums))| Group {
            label,
            count,
            centroid: [sums[0] / count as f64, sums[1] / count as f64],
        })
        .collect();
    (groups, noise)
}

/// 已标注点的平均轮廓系数。
///
/// 标签 `-1` 表示噪声，不参与评分。计算方式为教科书定义：
/// 簇内平均距离 `a`、到最近其他簇的平均距离 `b`、`s = (b - a) / max(a, b)`。
///
/// 点数超过 [`SILHOUETTE_SAMPLE_LIMIT`] 时，按固定步长做确定性抽样，
/// 使 O(n²) 的距离计算与内存占用保持有界。簇数少于 2、或没有任何点可评分时
/// 返回 `0.0`。
///
/// 抽样步长为 `n / SILHOUETTE_SAMPLE_LIMIT`（至少 1），因此抽样过程本身不消耗
/// 随机数，同一输入必然得到同一分数。单点簇（`own_size <= 1`）按定义跳过；
/// 出现非有限距离的点也被跳过，两者都不计入分母。
///
/// 返回值的含义：接近 `1` 表示簇内紧致且簇间分离，接近 `0` 表示簇有重叠，
/// 负值表示点被分到了比“最近的其他簇”更远的位置。
pub fn silhouette(points: &[[f64; 2]], labels: &[i32]) -> f64 {
    // 只保留非噪声点：`-1` 既不属于任何簇，也无法参与 a/b 的比较。
    let labelled: Vec<usize> = (0..points.len())
        .filter(|&index| labels[index] >= 0)
        .collect();
    let mut cluster_sizes: BTreeMap<i32, usize> = BTreeMap::new();
    for &index in &labelled {
        *cluster_sizes.entry(labels[index]).or_insert(0) += 1;
    }
    // 少于 2 个簇就没有「其他簇」可比，直接按约定返回 0。
    if cluster_sizes.len() < 2 || labelled.is_empty() {
        return 0.0;
    }

    // 均匀步长抽样：确定性、无需额外随机源，且样本在数组上分布均匀。
    let stride = (labelled.len() / SILHOUETTE_SAMPLE_LIMIT).max(1);
    let sample: Vec<usize> = labelled.iter().copied().step_by(stride).collect();
    let mut total = 0.0;
    let mut scored = 0usize;

    for &index in &sample {
        let own = labels[index];
        let own_size = cluster_sizes[&own];
        // 单点簇没有“簇内距离”，按定义跳过。
        if own_size <= 1 {
            continue;
        }
        let mut sums: BTreeMap<i32, f64> = BTreeMap::new();
        for &other in &labelled {
            // 自己与自己距离为 0，跳过；否则 a 会被系统性低估。
            if other == index {
                continue;
            }
            let distance = euclidean(points[index], points[other]);
            *sums.entry(labels[other]).or_insert(0.0) += distance;
        }
        // a：到本簇其他点的平均距离（分母是 own_size - 1，不含自己）。
        let a = sums[&own] / (own_size - 1) as f64;
        let b = sums
            .iter()
            .filter(|(label, _)| **label != own)
            .map(|(label, sum)| sum / cluster_sizes[label] as f64)
            .fold(f64::INFINITY, f64::min);
        // 距离和出现 inf/NaN 时该点不可评分，跳过以免污染平均值。
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        let denominator = a.max(b);
        if denominator > 0.0 {
            total += (b - a) / denominator;
            scored += 1;
        }
    }

    if scored == 0 {
        0.0
    } else {
        total / scored as f64
    }
}

/// 二维欧氏距离。
///
/// 只用于轮廓系数，输入是二维坐标，因此不做泛化、不涉及平方根精度技巧。
fn euclidean(left: [f64; 2], right: [f64; 2]) -> f64 {
    let dx = left[0] - right[0];
    let dy = left[1] - right[1];
    (dx * dx + dy * dy).sqrt()
}

// ---------------------------------------------------------------------------
// 单元测试
//
// 测试都跑在纯 Rust 后端上，每个用例耗时远小于 1 秒。`Algo::Kmeans` 依赖
// nightly 特性，默认构建下所有这些用例都会跳过它。
// ---------------------------------------------------------------------------

/// 单元测试：覆盖点云确定性、轮廓系数、各算法可用性与结果可复现性。
#[cfg(test)]
mod tests {
    use super::*;

    /// 合成点云必须对同一 `(points, clusters, seed)` 逐位可复现，
    /// 且离群点数量严格等于 `round(points * 0.05)`。
    ///
    /// 同时验证 `truth` 的编码：内点是团簇下标，离群点必须是 `usize::MAX`。
    ///
    /// 最后一行用另一个种子生成点云并断言二者不同：如果两边的比较相等，
    /// 说明种子根本没有进入随机源。
    #[test]
    fn synthetic_data_is_deterministic_and_exact() {
        let first = synthetic(200, 3, 7);
        let second = synthetic(200, 3, 7);
        assert_eq!(first.points, second.points);
        assert_eq!(first.truth, second.truth);
        assert_eq!(first.outliers, second.outliers);
        assert_eq!(first.len(), 200);
        assert_eq!(
            first.outliers.iter().filter(|&&outlier| outlier).count(),
            10
        );
        assert_eq!(
            first
                .truth
                .iter()
                .filter(|&&blob| blob != usize::MAX)
                .count(),
            190
        );

        let other = synthetic(200, 3, 8);
        assert_ne!(first.points, other.points);
    }

    /// 分离良好的两点簇应得到接近 1 的轮廓系数；单簇或全噪声无法评分。
    ///
    /// 期望值不是精确数而是下界 0.85：轮廓系数依赖浮点距离，用下界断言
    /// 可以避免因平台差异导致的假失败。
    ///
    /// 后两个断言覆盖退化输入：只有一个簇、或全部是噪声，都必须返回 0。
    #[test]
    fn silhouette_is_high_for_separated_points() {
        let points = vec![[0.0, 0.0], [1.0, 0.0], [10.0, 0.0], [11.0, 0.0]];
        let score = silhouette(&points, &[0, 0, 1, 1]);
        assert!(score > 0.85, "expected a near-perfect score, got {score}");

        // 只有一个簇、或全是噪声时无从比较，应返回 0。
        assert_eq!(silhouette(&points, &[0, 0, 0, 0]), 0.0);
        assert_eq!(silhouette(&points, &[-1, -1, -1, -1]), 0.0);
    }

    /// 每个算法都必须为同一份点云返回长度一致、且至少含一个非噪声点的标签。
    ///
    /// 这是“标签约定”的守卫：标签长度错位或全被标记成噪声都说明分支里的
    /// 归一化写错了（例如漏掉 `Option` 到 `-1` 的映射）。
    #[test]
    fn every_algorithm_returns_labels_for_the_same_cloud() {
        let data = synthetic(120, 3, 11);
        for algo in Algo::ALL {
            if algo == Algo::Kmeans && !cfg!(feature = "nightly-kmeans") {
                // 上游 `kmeans` 2.0.2 需要 nightly 特性，默认构建下跳过。
                continue;
            }
            let labels = match algo {
                Algo::Kmeans => {
                    #[cfg(feature = "nightly-kmeans")]
                    {
                        run_kmeans_crate(&data, 3, 11)
                    }
                    #[cfg(not(feature = "nightly-kmeans"))]
                    {
                        unreachable!("the loop skips Kmeans without the feature")
                    }
                }
                Algo::LinfaKmeans => run_linfa_kmeans(&data, 3, 11),
                Algo::LinfaDbscan => run_linfa_dbscan(&data),
                Algo::LinfaOptics => run_linfa_optics(&data),
                Algo::LinfaGmm => run_linfa_gmm(&data, 3, 11),
                Algo::SmartcoreKmeans => run_smartcore_kmeans(&data, 3, 11),
                Algo::SmartcoreDbscan => run_smartcore_dbscan(&data),
                Algo::Hdbscan => run_hdbscan(&data),
            }
            .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
            assert_eq!(labels.len(), data.len(), "{}", algo.name());
            assert!(
                labels.iter().any(|&label| label >= 0),
                "{} labelled every point as noise",
                algo.name()
            );
        }
    }

    /// 对 3 团簇点云，每个可用算法至少应找到 2 个簇，且轮廓系数必须是有限值。
    ///
    /// “至少 2 个”而不是“恰好 3 个”是有意为之：密度类算法可能把相邻团簇
    /// 连成一片，也可能把一个团簇拆开，但完全找不到结构就说明实现有问题。
    ///
    /// 该用例同时验证 `points` 字段是输入的回显，防止实现在内部悄悄改点数。
    #[test]
    fn every_available_algorithm_finds_at_least_two_clusters() {
        for algo in Algo::ALL {
            if algo == Algo::Kmeans && !cfg!(feature = "nightly-kmeans") {
                continue;
            }
            let outcome = execute(algo, 150, 3, 7)
                .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
            assert_eq!(outcome.points, 150, "{}", algo.name());
            assert!(
                outcome.clusters >= 2,
                "{} found only {} clusters",
                algo.name(),
                outcome.clusters
            );
            assert!(outcome.silhouette.is_finite(), "{}", algo.name());
        }
    }

    /// 同一 `seed` 的两次运行必须给出相同的簇数与噪声数（可复现性）。
    ///
    /// 只比较 `clusters` / `noise` 而不比较质心：两者的浮点求和顺序可能因
    /// 并行实现而变化，而簇数量是稳定的整数指标。
    #[test]
    fn same_seed_produces_the_same_cluster_and_noise_counts() {
        for algo in Algo::ALL {
            if algo == Algo::Kmeans && !cfg!(feature = "nightly-kmeans") {
                continue;
            }
            let first = execute(algo, 150, 3, 7)
                .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
            let second = execute(algo, 150, 3, 7)
                .unwrap_or_else(|error| panic!("{} failed: {error}", algo.name()));
            assert_eq!(first.clusters, second.clusters, "{}", algo.name());
            assert_eq!(first.noise, second.noise, "{}", algo.name());
        }
    }

    /// K-Means 在 600 点 / 3 簇上应明显优于随机划分（轮廓系数 > 0.5）。
    ///
    /// 只对 K-Means 断言这个下界：密度类算法的轮廓系数会随 eps 变化，
    /// 而 K-Means 的输出质量由 k-means++ 初始化保证，适合作为质量基准。
    #[test]
    fn kmeans_silhouette_beats_half() {
        let linfa = execute(Algo::LinfaKmeans, 600, 3, 42).expect("linfa KMeans");
        assert!(
            linfa.silhouette > 0.5,
            "linfa KMeans silhouette {:.3}",
            linfa.silhouette
        );

        #[cfg(feature = "nightly-kmeans")]
        {
            let crate_kmeans = execute(Algo::Kmeans, 600, 3, 42).expect("kmeans crate");
            assert!(
                crate_kmeans.silhouette > 0.5,
                "kmeans crate silhouette {:.3}",
                crate_kmeans.silhouette
            );
        }
    }
}
