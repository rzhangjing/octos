//! 训练 / 评估循环、取消与检查点处理。
//!
//! 这里的一切都可以从任意线程调用：输入是纯数据，进度回调运行在调用线程上，
//! 唯一的共享可变状态是调用方传入的 `AtomicBool` 取消令牌。训练循环在每个
//! epoch 之前、以及每个 mini-batch 之前都会检查它，因此被取消的运行会返回
//! [`ModelsError::cancelled`]，而不会写下一个半训练的检查点。
//!
//! # 一次训练的完整流程
//!
//! 1. 检查取消令牌；构建设备并设种子。
//! 2. 生成训练 / 测试划分，并把整份划分一次性转成张量。
//! 3. 打印设备、参数、数据、优化器四组摘要行。
//! 4. 逐 epoch、逐 mini-batch 做前向 / 反向 / Adam 更新，每个 epoch 末评估一次。
//! 5. 写检查点（先建父目录），打印路径、大小与总耗时。
//! 6. 用同一份测试集做最终评估，填充返回的 [`TrainSummary`]。
//!
//! # 为什么错误要转成字符串
//!
//! Burn 的若干错误类型不满足 `Send`，而前端需要在工作线程里训练、在主线程里
//! 展示结果。因此所有错误在产生处就渲染成文本，只保留 [`ModelsError`]
//! 这一个可跨线程的类型。
//!
//! # 取消语义
//!
//! 取消是协作式的，不是抢占式的：
//!
//! * 检查点只有三处——进入 `train` 时、每个 epoch 开始前、每个 mini-batch 前；
//! * 一个 mini-batch 的前向 / 反向 / 优化一旦开始就不会被打断，因此取消的
//!   最坏延迟是一次迭代的时间；
//! * 取消后函数返回 `Err(ModelsError::cancelled())`，不写检查点、不产生
//!   `TrainSummary`，调用方据此区分「用户主动停止」与「真的失败」。
//!
//! # 设备与性能
//!
//! 默认使用 `burn-ndarray` 的 CPU 后端：训练时挂自动微分，推理时不挂。
//! 因此 `test`（[`evaluate`]）不会构建计算图，内存占用与耗时都明显低于训练。

use std::error::Error;
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use burn::optim::AdamConfig;
use burn::prelude::*;
use burn::train::TrainOutput;
use burn::train::TrainStep;

use crate::data::{self, Dataset};
use crate::model::{Batch, CnnTransformer, IMAGE_SIZE, NUM_CLASSES};

/// `train` 写入、`test` 读取的默认检查点路径。
///
/// Burn 0.22 用 burnpack 取代了 MessagePack（`.mpk`）记录器，所以检查点是
/// burnpack 文件（`.bpk`），内部仍是同一份模块记录（参数路径 + `ParamId` +
/// 张量数据）。
///
/// 路径相对于进程的当前工作目录；父目录不存在时由 `train` 负责创建。
/// 它只是一个**约定值**：CLI 与窗口都可以通过参数指定别的路径。
pub const DEFAULT_CHECKPOINT: &str = "artifacts/model.bpk";

// ---------------------------------------------------------------------------
// 参数类型：CLI 与窗口共用的入参
// ---------------------------------------------------------------------------

/// `train` 入口的参数。
///
/// 所有字段都可序列化，便于 CLI 与窗口之间传递；
/// `Default` 实现给出演示用的默认值。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrainArgs {
    /// 训练轮数（epoch 数），必须大于 0 才有意义。
    ///
    /// 每个 epoch 会遍历一次训练集并评估一次测试集。
    pub epochs: usize,
    /// 每个 mini-batch 的样本数；为 0 时等价于 1（见 [`Dataset::batches`]）。
    ///
    /// 批越大梯度越稳、单位样本成本越低，但单步耗时也越高。
    pub batch_size: usize,
    /// 随机种子：同时决定数据划分与参数初始化。
    ///
    /// 同一个种子 + 同一组参数 => 同一份数据、同一套初始权重、可复现的训练轨迹。
    pub seed: u64,
    /// Adam 学习率。
    ///
    /// 演示默认 `3e-3`；过大会发散，过小则几个 epoch 内看不出学习效果。
    pub learning_rate: f64,
    /// 检查点输出路径（父目录会自动创建）。
    ///
    /// 已存在的同名文件会被覆盖；写入发生在训练结束且取消检查通过之后。
    pub checkpoint: PathBuf,
}

impl TrainArgs {
    /// 用演示默认值构造参数，只覆盖这里列出的五个字段。
    ///
    /// 参数依次为：`epochs`、`batch_size`、`seed`、`learning_rate`、
    /// `checkpoint`。`checkpoint` 接受任何可转成 [`PathBuf`] 的类型。
    pub fn new(
        epochs: usize,
        batch_size: usize,
        seed: u64,
        learning_rate: f64,
        checkpoint: impl Into<PathBuf>,
    ) -> Self {
        Self {
            epochs,
            batch_size,
            seed,
            learning_rate,
            checkpoint: checkpoint.into(),
        }
    }
}

impl Default for TrainArgs {
    /// 演示默认值：3 个 epoch、批大小 32、种子 42、学习率 3e-3，
    /// 检查点写到 [`DEFAULT_CHECKPOINT`]。
    fn default() -> Self {
        Self {
            epochs: 3,
            batch_size: 32,
            seed: 42,
            learning_rate: 3e-3,
            checkpoint: PathBuf::from(DEFAULT_CHECKPOINT),
        }
    }
}

/// `evaluate` 入口的参数（CLI 的 `test` 子命令）。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TestArgs {
    /// 随机种子；决定测试集内容。
    pub seed: u64,
    /// 要加载的检查点路径。
    pub checkpoint: PathBuf,
}

impl TestArgs {
    /// 用给定种子与检查点路径构造参数。
    ///
    /// `checkpoint` 接受任何可转成 [`PathBuf`] 的类型。
    pub fn new(seed: u64, checkpoint: impl Into<PathBuf>) -> Self {
        Self {
            seed,
            checkpoint: checkpoint.into(),
        }
    }
}

impl Default for TestArgs {
    /// 默认：种子 42、检查点为 [`DEFAULT_CHECKPOINT`]。
    fn default() -> Self {
        Self {
            seed: 42,
            checkpoint: PathBuf::from(DEFAULT_CHECKPOINT),
        }
    }
}

// ---------------------------------------------------------------------------
// 结果类型：训练摘要与评估结果
// ---------------------------------------------------------------------------

/// 一次完整训练运行的结果。
///
/// 由 [`train`] 在成功结束时返回；被取消时不会产生该结构。
#[derive(Debug, Clone)]
pub struct TrainSummary {
    /// 实际运行的 epoch 数（等于参数里的 `epochs`）。
    ///
    /// 被取消或失败时不会有该结构，因此这里总是「跑满」的轮数。
    pub epochs: usize,
    /// 最后一个 epoch 之后的测试准确率，取值 `0..=1`。
    pub final_accuracy: f32,
    /// 训练结束后对测试集的完整评估（含混淆矩阵）。
    ///
    /// `final_accuracy` 与 `final_eval.accuracy` 恒等，重复给出是为了调用方便。
    pub final_eval: EvalResult,
    /// 检查点写入的位置。
    pub checkpoint: PathBuf,
    /// 检查点在磁盘上的字节数。
    ///
    /// 在保存成功后用 `fs::metadata` 读取，反映真实落盘大小。
    pub checkpoint_bytes: u64,
    /// 整个运行的墙钟耗时。
    ///
    /// 从 `train` 入口开始计时，含数据准备、训练、评估与写盘。
    pub elapsed: Duration,
}

/// 一次评估的准确率与混淆矩阵。
///
/// `accuracy == correct as f32 / samples as f32`（`samples == 0` 时为 0），
/// 且 `confusion` 所有元素之和等于 `samples`。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EvalResult {
    /// 分类正确的样本占比，取值 `0..=1`。
    ///
    /// 样本数为 0 时定义为 `0.0`（而不是 NaN）。
    pub accuracy: f32,
    /// 分类正确的样本数。
    pub correct: usize,
    /// 混淆矩阵，`confusion[真实类别][预测类别]`。
    ///
    /// 行是真实类别、列是预测类别；所有元素之和等于 `samples`。
    pub confusion: [[usize; NUM_CLASSES]; NUM_CLASSES],
    /// 参与评估的样本数。
    pub samples: usize,
}

impl EvalResult {
    /// 把混淆矩阵渲染成纯文本（每个真实类别一行）。
    ///
    /// 列依次为：`pred0..pred3`、该真实类别的样本总数、召回率；
    /// 行首是 `true<类别下标>`。末尾带换行符。
    pub fn confusion_text(&self) -> String {
        let mut out = String::new();
        out.push_str("confusion matrix (rows = true class, columns = predicted class)\n");
        out.push_str("        pred0  pred1  pred2  pred3   total   recall\n");
        for (true_class, row) in self.confusion.iter().enumerate() {
            let total: usize = row.iter().sum();
            let correct = row[true_class];
            // 该类没有样本时召回率无定义，按 0 处理以避免除零。
            let recall = if total == 0 {
                0.0
            } else {
                correct as f32 / total as f32
            };
            out.push_str(&format!(
                "true{true_class}  {:>5}  {:>5}  {:>5}  {:>5}   {:>5}  {:>5.1}%\n",
                row[0],
                row[1],
                row[2],
                row[3],
                total,
                recall * 100.0
            ));
        }
        out
    }

    /// 与 [`Self::confusion_text`] 内容相同，但按行拆成多个 `String`，
    /// 便于日志环形缓冲区一行一条地展示。
    ///
    /// 返回的迭代器按文本原有顺序产出各行（不含行尾换行符）。
    pub fn confusion_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.confusion_text()
            .lines()
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>()
            .into_iter()
    }
}

// ---------------------------------------------------------------------------
// 错误类型
// ---------------------------------------------------------------------------

/// 可以安全跨线程传递的训练 / 评估错误。
///
/// Burn 自身的错误类型并非都实现了 `Send`，因此在此统一渲染成消息字符串；
/// 调用方只需要文本（窗口写日志，CLI 直接打印）。
///
/// 两类错误共用同一个类型，靠 `cancelled` 标志区分：取消是“正常停止”，
/// 调用方通常不应把它当成失败展示给用户。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsError {
    /// 面向用户的错误描述。
    message: String,
    /// 是否为“被取消”而非真正失败。
    cancelled: bool,
}

impl ModelsError {
    /// 构造一个普通失败，消息面向人类阅读。
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            cancelled: false,
        }
    }

    /// 构造“已被取消”的错误（由取消令牌触发，而非逻辑失败）。
    pub fn cancelled() -> Self {
        Self {
            message: "the run was cancelled".to_owned(),
            cancelled: true,
        }
    }

    /// 该错误是取消造成的，还是真正的失败。
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// 展示给用户的消息。
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ModelsError {
    /// 直接输出消息文本（取消与失败同形，需通过 [`ModelsError::is_cancelled`] 区分）。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for ModelsError {}

impl From<String> for ModelsError {
    /// 把任意字符串转成普通失败错误。
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

impl From<&str> for ModelsError {
    /// 把字符串切片转成普通失败错误。
    fn from(message: &str) -> Self {
        Self::new(message)
    }
}

impl From<std::io::Error> for ModelsError {
    /// 把 IO 错误转成普通失败错误（仅保留 `Display` 文本）。
    fn from(error: std::io::Error) -> Self {
        Self::new(error.to_string())
    }
}

/// 调用方要求停止时返回 `Err(cancelled)`，否则返回 `Ok(())`。
///
/// 使用 `Relaxed` 顺序即可：取消只是一个单标志通知，不需要与其它内存操作
/// 建立 happens-before 关系。
///
/// 该函数是 pub(crate) 的，`train` / `run_cluster` 等入口共用同一套取消语义。
pub(crate) fn check_cancel(cancel: &AtomicBool) -> Result<(), ModelsError> {
    if cancel.load(Ordering::Relaxed) {
        Err(ModelsError::cancelled())
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 设备与张量辅助：把纯数据的 Dataset 变成 (图像, 标签) 张量对
// ---------------------------------------------------------------------------

/// 训练用设备：纯 Rust 的 NdArray CPU 后端，带自动微分。
///
/// Burn 0.22 把 `burn-ndarray` 变成（已弃用但仍可用）的后端，通过 burn 的
/// `ndarray` 特性接入：不编译任何 GPU / wgpu / CubeCL 后端。
///
/// 自动微分装饰器让前向构建计算图，`backward()` 才有梯度可算；
/// 因此**训练必须**用本函数，推理则用 [`inference_device`]。
#[allow(deprecated)]
pub fn training_device() -> Device {
    Device::ndarray().autodiff()
}

/// 推理用设备：同一个 CPU 后端，但不套自动微分装饰器。
///
/// 不建图，所以前向更快、内存更省；适用于 [`evaluate`] 与任何只要输出的场景。
#[allow(deprecated)]
pub fn inference_device() -> Device {
    Device::ndarray()
}

/// 为整个数据划分构建 `[n, 1, 8, 8]` 的图像张量。
///
/// 数据集是扁平的 `Vec<f32>`，这里按 `[样本数, 通道, 高, 宽]` 重新塑形；
/// 张量会被复制到 `device` 上。
///
/// 代价是 O(样本数) 的一次性拷贝，但换来训练循环中每个批次只需切片，
/// 不必反复构造 `TensorData`。
pub fn image_tensor(dataset: &Dataset, device: &Device) -> Tensor<4> {
    let shape = [dataset.len(), data::CHANNELS, IMAGE_SIZE, IMAGE_SIZE];
    Tensor::<4>::from_data(TensorData::new(dataset.images.clone(), shape), device)
}

/// 为整个数据划分构建 `[n]` 的整数标签张量。
///
/// 标签在数据里是 `i64`，这里按 `[样本数]` 塑形；与 [`image_tensor`] 配合，
/// 二者第 0 维始终相等，切片时不会错位。
pub fn label_tensor(dataset: &Dataset, device: &Device) -> Tensor<1, Int> {
    Tensor::<1, Int>::from_data(
        TensorData::new(dataset.labels.clone(), [dataset.len()]),
        device,
    )
}

/// 从预先构建好的整份张量中切出 `start..end` 这一段。
///
/// 返回的 [`Batch`] 形状为 `[end-start, 1, 8, 8]` 与 `[end-start]`；
/// 调用方必须保证 `start < end <= len`，否则张量切片会 panic。
pub fn batch(images: &Tensor<4>, labels: &Tensor<1, Int>, start: usize, end: usize) -> Batch {
    Batch {
        images: images.clone().slice([
            start..end,
            0..data::CHANNELS,
            0..IMAGE_SIZE,
            0..IMAGE_SIZE,
        ]),
        targets: labels.clone().slice(start..end),
    }
}

// ---------------------------------------------------------------------------
// 评估与训练入口
// ---------------------------------------------------------------------------

/// 在整个数据划分上跑 `model`，收集准确率与混淆矩阵。
///
/// 每个批次的预测结果都会被搬到宿主内存，再用纯 Rust 归约：
/// 对 8x8 图像与四个类别来说，这比为 argmax 建图更便宜，也让混淆矩阵
/// 不依赖张量 API。
///
/// 参数：`batch_size` 为 0 时等价于 1；返回值中
/// `samples == dataset.len()`，`confusion` 元素之和也等于该值。
pub fn evaluate_dataset(
    model: &CnnTransformer,
    dataset: &Dataset,
    device: &Device,
    batch_size: usize,
) -> EvalResult {
    let images = image_tensor(dataset, device);
    let mut confusion = [[0usize; NUM_CLASSES]; NUM_CLASSES];
    let mut correct = 0usize;

    for (start, end) in dataset.batches(batch_size) {
        let logits = model.forward(images.clone().slice([
            start..end,
            0..data::CHANNELS,
            0..IMAGE_SIZE,
            0..IMAGE_SIZE,
        ]));
        let values = logits
            .into_data()
            .try_to_vec::<f32>()
            .expect("logits are f32");
        // 逐行在宿主侧做 argmax，避免额外建图。
        for row in 0..(end - start) {
            let scores = &values[row * NUM_CLASSES..(row + 1) * NUM_CLASSES];
            let mut predicted = 0usize;
            for class in 1..NUM_CLASSES {
                if scores[class] > scores[predicted] {
                    predicted = class;
                }
            }
            let actual = dataset.labels[start + row] as usize;
            confusion[actual][predicted] += 1;
            if actual == predicted {
                correct += 1;
            }
        }
    }

    let samples = dataset.len();
    let accuracy = if samples == 0 {
        0.0
    } else {
        correct as f32 / samples as f32
    };
    EvalResult {
        accuracy,
        correct,
        confusion,
        samples,
    }
}

/// 训练模型并写出检查点。
///
/// `progress` 每发生一件事就收到一行文本（设备摘要、每个 epoch 一行、
/// 检查点路径、最终准确率）；`cancel` 在每个 epoch 与每个 mini-batch 之前
/// 都会被检查。被取消的运行返回 [`ModelsError::cancelled`]，且**不会**写检查点。
///
/// 返回的 [`TrainSummary`] 汇总了轮数、最终准确率、检查点大小与总耗时。
///
/// 副作用：创建检查点的父目录；覆盖写检查点文件。
///
/// 进度行的顺序是稳定的：先 5 组配置行（device / parameters / 逐层参数 /
/// data / optimizer），然后每个 epoch 一行，最后 checkpoint / total time /
/// final test accuracy 三行。前端可以依赖这个顺序做展示。
pub fn train(
    args: &TrainArgs,
    progress: &mut dyn FnMut(&str),
    cancel: &AtomicBool,
) -> Result<TrainSummary, ModelsError> {
    check_cancel(cancel)?;
    let started = Instant::now();
    let device = training_device();
    // 给 Burn 的设备 RNG 设种子，使参数初始化也可复现；
    // 合成数据的种子在 `data` 内部单独设置。
    device.seed(args.seed);
    let train_set = data::train_dataset(args.seed);
    let test_set = data::test_dataset(args.seed);

    // 整份划分只建一次张量，之后每个批次都靠切片取出，避免重复拷贝。
    let train_images = image_tensor(&train_set, &device);
    let train_labels = label_tensor(&train_set, &device);

    let mut model = CnnTransformer::new(&device);
    let mut optim = AdamConfig::new().init();

    progress(&format!("device           : {device:?}"));
    progress(&format!("parameters       : {}", model.num_params()));
    for (layer, params) in model.layer_summary() {
        progress(&format!("  {layer:<26} {params:>7}"));
    }
    progress(&format!(
        "data             : train {} / test {} samples, {} classes, seed {}",
        train_set.len(),
        test_set.len(),
        NUM_CLASSES,
        args.seed
    ));
    progress(&format!(
        "optimizer        : Adam(lr={}), batch size {}, {} epoch(s)",
        args.learning_rate, args.batch_size, args.epochs
    ));

    for epoch in 1..=args.epochs {
        // epoch 级别检查取消：让长时间训练能被及时中断。
        check_cancel(cancel)?;
        // 每个 epoch 单独计时，进度行里的秒数只代表该轮，不含历史累计。
        let epoch_started = Instant::now();
        let mut loss_sum = 0.0f64;
        let mut batches = 0usize;

        for (start, end) in train_set.batches(args.batch_size) {
            // batch 级别检查取消：一个 epoch 内也能中断。
            check_cancel(cancel)?;
            let batch = batch(&train_images, &train_labels, start, end);
            // step 只算梯度，不改参数；真正的更新交给下一行的 optimize。
            let TrainOutput { grads, item } = model.step(batch);
            loss_sum += item.loss.clone().into_scalar::<f32>() as f64;
            batches += 1;
            model = model.optimize(&mut optim, args.learning_rate.into(), grads);
        }

        // 每个 epoch 结束都在测试集上评估一次，进度行里就能看到准确率曲线。
        let eval = evaluate_dataset(&model, &test_set, &device, 64);
        progress(&format!(
            "epoch {}/{} | train loss {:.4} | test accuracy {:5.2}% | {:.1}s",
            epoch,
            args.epochs,
            loss_sum / batches.max(1) as f64,
            eval.accuracy * 100.0,
            epoch_started.elapsed().as_secs_f32()
        ));
    }

    // 写盘前再检查一次：被取消的运行不能留下半训练的检查点。
    check_cancel(cancel)?;
    match args.checkpoint.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            fs::create_dir_all(parent)?;
        }
        _ => {}
    }
    model
        .clone()
        .into_record()
        .save(&args.checkpoint)
        .map_err(|error| {
            ModelsError::new(format!(
                "could not save checkpoint {}: {error}",
                args.checkpoint.display()
            ))
        })?;
    let checkpoint_bytes = fs::metadata(&args.checkpoint)?.len();
    progress(&format!(
        "checkpoint       : {} ({:.1} KiB)",
        args.checkpoint.display(),
        checkpoint_bytes as f64 / 1024.0
    ));
    progress(&format!(
        "total time       : {:.1}s",
        started.elapsed().as_secs_f32()
    ));

    // 训练结束把同一份测试集完整评估一次，作为最终指标返回。
    let final_eval = evaluate_dataset(&model, &test_set, &device, 64);
    progress(&format!(
        "final test accuracy: {:.2}%",
        final_eval.accuracy * 100.0
    ));

    Ok(TrainSummary {
        epochs: args.epochs,
        final_accuracy: final_eval.accuracy,
        final_eval,
        checkpoint: args.checkpoint.clone(),
        checkpoint_bytes,
        elapsed: started.elapsed(),
    })
}

/// 加载检查点，报告准确率与混淆矩阵。
///
/// 这是 `test` 子命令的实现，也是“模型测试”窗口的 `Test` 按钮：
/// 它本来要打印的每一行都通过 `progress` 回调送出。
///
/// 错误：检查点不存在时返回一条带操作指引的消息；加载失败时返回含路径的
/// 错误描述。
///
/// 注意本函数不做训练、也不修改检查点；它使用推理设备（无自动微分），
/// 因此比训练路径更省内存。
pub fn evaluate(
    args: &TestArgs,
    progress: &mut dyn FnMut(&str),
) -> Result<EvalResult, ModelsError> {
    if !args.checkpoint.exists() {
        return Err(ModelsError::new(format!(
            "checkpoint {} not found; run `models train` first",
            args.checkpoint.display()
        )));
    }

    let started = Instant::now();
    let device = inference_device();
    let test_set = data::test_dataset(args.seed);
    // 先用新初始化的模型占位，再把检查点里的参数整体加载进来。
    let model = CnnTransformer::new(&device)
        .try_load_file(&args.checkpoint)
        .map_err(|error| {
            ModelsError::new(format!(
                "could not load checkpoint {}: {error}",
                args.checkpoint.display()
            ))
        })?;

    progress(&format!("device           : {device:?}"));
    progress(&format!(
        "checkpoint       : {}",
        args.checkpoint.display()
    ));
    progress(&format!("parameters       : {}", model.num_params()));
    progress(&format!(
        "test set         : {} samples, seed {}",
        test_set.len(),
        args.seed
    ));

    let eval = evaluate_dataset(&model, &test_set, &device, 64);
    // 准确率行同时给出百分比与「正确数 / 总数」，便于核对分母。
    progress(&format!(
        "test accuracy    : {:.2}% ({} / {})",
        eval.accuracy * 100.0,
        eval.correct,
        eval.samples
    ));
    // 混淆矩阵逐行上报，便于日志环形缓冲区一行一条地展示。
    for line in eval.confusion_lines() {
        progress(&line);
    }
    progress(&format!(
        "eval time        : {:.2}s",
        started.elapsed().as_secs_f32()
    ));
    Ok(eval)
}
