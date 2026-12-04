//! 纯 Rust 聚类演示：所有算法共用同一份确定性合成点云。
//!
//! 本 crate 是仓库工作区的普通成员；同时它也是独立演示程序
//! `crates/models`（`models cluster ...`）背后的实现，并通过该程序为
//! “模型测试”窗口提供聚类按钮的能力。
//!
//! 这里的算法都是**真实执行**的（不是伪造结果）：
//!
//! * `linfa-clustering` —— K-Means、DBSCAN、OPTICS 与高斯混合模型（GMM）。
//! * `smartcore` —— 基于其自有 `DenseMatrix` 的 K-Means 与 DBSCAN。
//! * `hdbscan` —— 层次密度聚类。
//! * `kmeans` —— 采用 k-means++ 初始化的 Lloyd 算法。该 crate 上游仅支持
//!   nightly（2.0.2 内含 `#![feature(portable_simd)]`），因此其算法被放在
//!   `nightly-kmeans` 特性之后，在默认的根工作区构建中处于关闭状态。
//!
//! 所有算法都消费同一个 [`SyntheticData`]：`clusters` 个高斯团簇排布在圆周上，
//! 再混入少量远离中心的离群点。每次运行都由 `(points, clusters, seed)` 完全确定，
//! 所以打印出的摘要可横向比较，测试也可以对簇数量与轮廓系数做断言。

/// 聚类算法实现与共享合成数据生成逻辑。
///
/// 算法枚举、点云、轮廓系数、结果渲染以及全部单测都在这个模块里；
/// 外部只需从 crate 根部使用下行的重导出项。
pub mod cluster;

/// 对外重导出：算法枚举、结果类型、运行入口与合成数据工具。
///
/// 这样调用方（CLI 与模型测试窗口）只需 `use clustering::...`，
/// 不必关心实现位于 [`cluster`] 子模块。
pub use cluster::{
    Algo, Group, Outcome, SyntheticData, execute, run, run_all, silhouette, synthetic,
    table_header,
};
