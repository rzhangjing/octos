//! 指向根工作区 [`clustering`] crate 的薄桥接层。
//!
//! 算法、合成点云、轮廓系数实现与渲染都位于 `crates/fundamental/clustering`
//! （仓库工作区成员）。本模块只重导出那套接口，并额外提供“模型测试”窗口与
//! `models cluster` CLI 共用的、可在进程内取消的入口。
//!
//! `nightly-kmeans` 默认关闭，除非本 crate 的同名特性被打开：`kmeans` 2.0.2
//! 需要 nightly 特性，只有独立的 `crates/models` 工作区（它设置了
//! `RUSTC_BOOTSTRAP=1`）会开启它。未开启时 [`clustering::execute`] 对
//! `Algo::Kmeans` 返回一个已文档化的错误，比较表把该行打印成 error，
//! 而不会中断其余算法。
//!
//! # 与 CLI 的关系
//!
//! `models cluster` 子命令与本模块的 [`run_cluster`] 共享同一套参数与输出，
//! 差异只在出口：CLI 把它打印到标准输出，窗口把它追加到日志面板。
//! 因此修改输出格式时两处会同时生效，不需要分别维护。

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::train::ModelsError;

/// 从 `clustering` crate 重导出的公开接口。
///
/// 调用方（CLI、窗口）只需依赖 `models_core`，无需直接引用 `clustering`。
pub use clustering::{
    Algo, Group, Outcome, SyntheticData, execute, run, run_all, silhouette, synthetic,
    table_header,
};

/// 一次 [`run_cluster`] 调用的结果。
///
/// 同时保留结构化结果（`outcomes` / `failures`）与渲染后的文本，
/// 让调用方既能做程序化判断，也能直接展示。
///
/// 不变量：`outcomes.len() + failures.len()` 等于本次实际尝试的算法数；
/// `table` 与逐行回调的内容逐行一致；`rendered` 以 `table` 开头。
#[derive(Debug, Clone)]
pub struct ClusterSummary {
    /// 成功完成的算法及其结果，顺序与运行顺序一致。
    ///
    /// 只包含 `Ok` 的结果；失败信息在 `failures` 里，二者互斥。
    pub outcomes: Vec<Outcome>,
    /// 失败的算法及其错误信息（来自 `clustering` 的字符串）。
    ///
    /// 典型场景是缺少 `nightly-kmeans` 特性时的 `Algo::Kmeans`。
    pub failures: Vec<(Algo, String)>,
    /// 表头加上每个算法一行（与发送给进度回调的内容完全一致）。
    pub table: String,
    /// 完整可打印报告：比较表 + 每个成功算法的多行摘要
    /// （即 `models cluster` 的最终输出）。
    pub rendered: String,
    /// 整个调用的墙钟耗时。
    ///
    /// 从进入函数开始，含解析算法名、逐个执行与渲染，不含调用方的打印。
    pub elapsed: Duration,
}

/// 运行一个聚类算法或全部八个，并为每个算法上报一行进度。
///
/// `algo` 为 `None` 或 `Some("all")` 时运行比较表；其他取值按 [`Algo::parse`]
/// 的名字解析。回调在运行全部时先收到表头（可能多行），然后每个算法收到一行；
/// 取消检查发生在算法之间，因此一次 `Stop` 最多等待一个算法，而不会等完整张表。
///
/// 参数：
/// * `algo` —— 算法名或 `all`；`None` 等价于 `all`。
/// * `points` / `clusters` / `seed` —— 透传给 `clustering::execute` 的点云参数。
/// * `progress` —— 逐行进度回调，运行在调用线程上。
/// * `cancel` —— 取消令牌；运行前与每个算法开始前后都会被检查。
///
/// 错误：
/// * 算法名无法识别时返回 [`ModelsError`]，消息中列出全部合法取值；
/// * `cancel` 已置位（或运行途中置位）时返回 [`ModelsError::cancelled`]。
///
/// 注意：单个算法自身失败不算本函数的错误，会被记入 `failures` 并继续执行；
/// 只有“名字非法”与“被取消”才让本函数返回 `Err`。
pub fn run_cluster(
    algo: Option<&str>,
    points: usize,
    clusters: usize,
    seed: u64,
    progress: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<ClusterSummary, ModelsError> {
    let started = Instant::now();
    // `None` 与 `all`（大小写不敏感）都表示跑全表。
    let run_all = algo.is_none_or(|value| value.eq_ignore_ascii_case("all"));
    let selected: Vec<Algo> = if run_all {
        Algo::ALL.to_vec()
    } else {
        let value = algo.expect("only `None` means all");
        match Algo::parse(value) {
            Some(algo) => vec![algo],
            None => {
                return Err(ModelsError::new(format!(
                    "unknown clustering algorithm `{value}`; expected one of \
                     kmeans, linfa-kmeans, linfa-dbscan, linfa-optics, linfa-gmm, \
                     smartcore-kmeans, smartcore-dbscan, hdbscan, all"
                )));
            }
        }
    };

    // 只有跑全表时才打印数据说明与表头：单算法模式直接显示详细摘要。
    let mut table = String::new();
    if run_all {
        let header = format!(
            "synthetic data: {points} points, {clusters} requested clusters, seed {seed}\n\n{}",
            table_header()
        );
        for line in header.lines() {
            progress(line);
        }
        table.push_str(&header);
        table.push('\n');
    }

    let mut outcomes = Vec::new();
    let mut failures = Vec::new();
    for algo in selected {
        // 算法之间检查取消：一次 Stop 最多多等一个算法，而不是整张表。
        if cancel.load(Ordering::Relaxed) {
            return Err(ModelsError::cancelled());
        }
        match clustering::execute(algo, points, clusters, seed) {
            Ok(outcome) => {
                let row = outcome.table_row();
                progress(&row);
                table.push_str(&row);
                table.push('\n');
                outcomes.push(outcome);
            }
            Err(reason) => {
                // 单个算法失败只降级为表格中的一行，不中断其余算法。
                let row = format!("{:<18} error: {reason}", algo.name());
                progress(&row);
                table.push_str(&row);
                table.push('\n');
                failures.push((algo, reason));
            }
        }
    }

    // 全表模式：表格 + 每个成功算法的分块摘要；单算法模式：直接给该算法的摘要。
    let mut rendered = table.trim_end().to_owned();
    if run_all {
        rendered.push_str("\n\n");
        for outcome in &outcomes {
            rendered.push_str(&outcome.render());
            rendered.push_str("\n\n");
        }
        rendered = rendered.trim_end().to_owned();
    } else if let Some(outcome) = outcomes.first() {
        rendered = outcome.render();
    }

    Ok(ClusterSummary {
        outcomes,
        failures,
        table,
        rendered,
        elapsed: started.elapsed(),
    })
}
