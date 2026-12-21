//! 把 Burn 演示封装为库：一个小型 CNN + Transformer 混合模型，在确定性的
//! 合成 8x8 图像上训练，另附纯 Rust 的聚类演示。
//!
//! 本 crate 是两个前端背后的唯一实现：
//!
//! * `crates/models` —— 独立 CLI（`models train|test|cluster`），刻意保持为薄封装，
//!   使其自身的工作区与 Burn 依赖树继续可用；
//! * `crates/zed/src/zed/model_test.rs` —— “模型测试”窗口，现已改为在后台执行器上
//!   **进程内**调用 [`train`]、[`evaluate`] 与 [`run_cluster`]，不再拉起 `models.exe`。
//!
//! API 的线程安全性与 Rust 的通常约定一致：本 crate 不持有全局状态，输入都是
//! 纯数据，唯一的跨线程对象是 `Arc<AtomicBool>` 取消令牌。进度通过回调上报，
//! 回调运行在调用线程上——具体是哪个线程由调用方决定。
//!
//! ```no_run
//! use std::sync::atomic::AtomicBool;
//! use std::sync::Arc;
//! use models_core::{TrainArgs, train};
//!
//! let cancel = Arc::new(AtomicBool::new(false));
//! let mut progress = |line: &str| println!("{line}");
//! let summary = train(
//!     &TrainArgs::new(2, 32, 42, 3e-3, "artifacts/model.bpk"),
//!     &mut progress,
//!     &cancel,
//! )?;
//! println!("final accuracy: {:.2}%", summary.final_accuracy * 100.0);
//! # Ok::<(), models_core::ModelsError>(())
//! ```
//!
//! 模块布局：
//!
//! - [`data`]：带种子的合成数据（不下载、不读文件）。
//! - [`model`]：`CnnTransformer` 模块及其 `TrainStep` 实现。
//! - [`train`]：训练 / 评估循环、取消与检查点。
//! - [`cluster`]：同一份点云上的 K-Means / DBSCAN / OPTICS / GMM / HDBSCAN 演示。
//! - [`cubecl_example`]：CubeCL 官方 GELU 示例，可直接选择 CUDA 或 ROCm/HIP 设备。
//!
//! # 前端约定
//!
//! 两个前端（CLI 与窗口）都只调用本 crate 的公开入口，不直接构建张量：
//! 进度一律通过 `&mut dyn FnMut(&str)` 回调逐行上报，取消一律通过
//! `&AtomicBool` 轮询。这样前端无需了解 Burn，也无需持有模型对象。
//!
//! # 可复现性
//!
//! 同一 `seed` 下，数据划分、参数初始化与训练轨迹都相同；检查点文件名由调用方
//! 决定，本 crate 只负责写盘。

// ---------------------------------------------------------------------------
// 模块声明
// ---------------------------------------------------------------------------

/// 聚类演示：算法枚举、点云生成、结果渲染，以及可取消的进程内入口。
///
/// 具体算法实现位于根工作区的 `clustering` crate，本模块只做桥接。
pub mod cluster;

/// CubeCL 官方 GELU 示例及其设备选择辅助函数。
pub mod cubecl_example;

/// 确定性合成数据：4 个类别的 8x8 单通道图像，全部由种子生成。
pub mod data;

/// 模型结构：CNN 前端 + 单层 Transformer 编码器的分类器。
pub mod model;

/// 训练 / 评估循环、取消令牌与检查点读写。
pub mod train;

// ---------------------------------------------------------------------------
// 公开重导出：调用方只需 `use models_core::{...}`
// ---------------------------------------------------------------------------

/// 常用的聚类类型与入口（算法枚举、摘要、结果与运行函数）。
pub use cluster::{Algo, ClusterSummary, Outcome, run_cluster};

/// CubeCL 官方 GELU 示例的入口与参考结果。
pub use cubecl_example::{
    GELU_EXPECTED, GELU_INPUT, GELU_VECTOR_SIZE, run_gelu_example, run_official_gelu_example,
    select_gpu_device,
};

/// 数据相关常量与数据集类型。
pub use data::{Dataset, IMAGE_SIZE, NUM_CLASSES};

/// 模型相关类型：单批数据与网络本体。
pub use model::{Batch, CnnTransformer};

/// 训练与评估相关类型及入口函数。
///
/// `DEFAULT_CHECKPOINT` 是默认检查点路径，`ModelsError` 是统一错误类型。
pub use train::{
    DEFAULT_CHECKPOINT, EvalResult, ModelsError, TestArgs, TrainArgs, TrainSummary, evaluate,
    train,
};
