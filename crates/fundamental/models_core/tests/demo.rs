//! Burn 演示库的集成测试。
//!
//! 所有测试都跑在纯 Rust 的 CPU 后端上，crate 编译完成后每个用例远小于 1 秒：
//!
//! 1. `forward_shape` —— 模型把 `[2, 1, 8, 8]` 映射成 `[2, 4]`。
//! 2. `synthetic_data_is_deterministic` —— 同种子同字节；换种子则数据不同。
//! 3. `checkpoint_round_trip_preserves_parameters` —— 保存/加载能逐字节还原参数记录。
//! 4. `single_training_step` —— 一次 `TrainStep` 的前向/反向/优化循环可运行。
//! 5. `cancelled_training_returns_immediately` —— 预置令牌在任何工作开始前就中止。
//!
//! 另外两个用例分别覆盖批次辅助函数与训练中途取消。
//!
//! 测试全部只依赖 `burn-ndarray` 的 CPU 后端：不需要 GPU、网络或外部数据集，
//! 因此可以在任何机器上直接 `cargo test`。模型与数据都很小（8x8 图像、
//! 4 个类别），断言里给的是性质与不变量（形状、范围、可复现、字节一致），
//! 而不是精确的损失数值——后者会随浮点实现和库版本漂移。
//!
//! 需要写盘的用例一律落在 `CARGO_TARGET_TMPDIR`，并用进程号区分文件名，
//! 避免并行执行时互相覆盖。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use burn::optim::AdamConfig;
use burn::prelude::*;
use burn::train::TrainStep;

use models_core::data::{self, Dataset};
use models_core::model::CnnTransformer;
use models_core::train::{
    DEFAULT_CHECKPOINT, TrainArgs, batch, image_tensor, inference_device, label_tensor, train,
    training_device,
};

// ---------------------------------------------------------------------------
// 测试辅助
// ---------------------------------------------------------------------------

/// 返回工作区的 `target/` 临时目录（不存在则创建）。
///
/// 测试产物只写这里，绝不写仓库源码树或系统临时目录。
/// `CARGO_TARGET_TMPDIR` 由 Cargo 在编译测试时注入，因此路径总是位于
/// 当前工作区的构建目录内。
fn tmp_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(&dir).expect("create target tmp dir");
    dir
}

/// 构造一批确定性的假图像：`[2, 1, 8, 8]`，像素取值来自 `i % 17`。
///
/// 不依赖随机源，因此同一个断言在任何环境下都可复现。
/// 取值除以 16 后落在 `[0, 1]`，与真实数据的归一化区间一致，
/// 这样前向数值不会因为量级怪异而出现极端 logits。
fn fixed_images(device: &Device) -> Tensor<4> {
    let pixels: Vec<f32> = (0..2 * data::CHANNELS * data::IMAGE_SIZE * data::IMAGE_SIZE)
        .map(|i| (i % 17) as f32 / 16.0)
        .collect();
    Tensor::<4>::from_data(
        TensorData::new(
            pixels,
            [2, data::CHANNELS, data::IMAGE_SIZE, data::IMAGE_SIZE],
        ),
        device,
    )
}

/// 从数据集中切出 `start..end` 的图像张量（供单步训练用例使用）。
///
/// 等价于先取整份张量再切片，只是把「构造整份」这件事留给调用方一次完成；
/// 这里为了用例简短，每次调用都会重建整份张量（数据很小，代价可忽略）。
fn slice_images(dataset: &Dataset, device: &Device, start: usize, end: usize) -> Tensor<4> {
    image_tensor(dataset, device).slice([
        start..end,
        0..data::CHANNELS,
        0..data::IMAGE_SIZE,
        0..data::IMAGE_SIZE,
    ])
}

// ---------------------------------------------------------------------------
// 用例
// ---------------------------------------------------------------------------

/// 前向输出的形状必须是 `[batch, NUM_CLASSES]`，且模型确实持有可训练参数。
///
/// 形状断言覆盖整条链路：卷积、两次池化、token 重排、注意力、均值池化、
/// 分类头；任何一处维度写错都会在这里体现为形状不符。
#[test]
fn forward_shape() {
    // 推理设备不带自动微分，前向更快，也说明模型在评估模式下同样可用。
    let device = inference_device();
    let model = CnnTransformer::new(&device);

    let logits = model.forward(fixed_images(&device));

    assert_eq!(logits.dims(), [2, data::NUM_CLASSES]);
    assert!(
        model.num_params() > 0,
        "the model must own trainable parameters"
    );
}

/// 合成数据必须对种子完全确定，且训练/测试划分互不重叠。
///
/// 覆盖四个点：可复现、类别均衡、换种子有变化、两条划分是独立的随机流。
///
/// 类别均衡是训练能收敛的前提：`class_histogram()` 的每一项都必须等于
/// `TRAIN_SAMPLES / NUM_CLASSES`，否则说明 `index % NUM_CLASSES` 的轮转写错了。
#[test]
fn synthetic_data_is_deterministic() {
    let first = data::train_dataset(7);
    let second = data::train_dataset(7);
    assert_eq!(first, second, "same seed must produce the same split");

    // 划分是均衡的，且样本数与文档一致。
    // 512 / 4 = 128：每个类别恰好 128 个样本。
    assert_eq!(first.len(), data::TRAIN_SAMPLES);
    assert_eq!(
        first.class_histogram(),
        [data::TRAIN_SAMPLES / data::NUM_CLASSES; data::NUM_CLASSES]
    );

    // 不同种子必须产生不同的像素。
    // 顺便确认标签不是「全 0」这种退化分布（否则类别轮转逻辑已损坏）。
    let other = data::train_dataset(8);
    assert_ne!(first.labels, vec![0i64; first.len()]);
    assert_ne!(first.images, other.images, "different seeds must differ");

    // 训练集与测试集是同一颗种子的两条独立随机流：
    // 首样本的前若干像素必须不同，否则说明两条流退化成同一条。
    let test = data::test_dataset(7);
    assert_eq!(test.len(), data::TEST_SAMPLES);
    let pixels = data::CHANNELS * data::IMAGE_SIZE * data::IMAGE_SIZE;
    assert_ne!(first.images[..pixels], test.images[..pixels]);
    assert_eq!(test, data::test_dataset(7));
}

/// 检查点往返：保存 -> 加载 -> 再保存，两个文件必须逐字节相同，
/// 且加载后的前向输出与原始模型一致。
///
/// 逐字节比较比逐个参数比较更严格：它同时覆盖参数值、参数顺序与记录格式。
/// 只要 `ParamId` 的分配顺序在两次构建间保持一致，该断言就成立。
///
/// 实现上走 `into_record()`（把模型转成参数记录）与 `try_load_file()`
/// （从 burnpack 文件加载），因此同时验证了保存与加载两个方向。
#[test]
fn checkpoint_round_trip_preserves_parameters() {
    let device = inference_device();
    let model = CnnTransformer::new(&device);
    // 使用工作区自己的 `target/` 临时目录，绝不写仓库源码树或系统临时目录。
    let dir = tmp_dir();
    // 文件名带进程号，避免并行测试互相覆盖；
    // 保存与再保存用两个不同文件名，才能比较「加载前后」的记录字节。
    let original = dir.join(format!(
        "models-core-roundtrip-original-{}.bpk",
        std::process::id()
    ));
    let reloaded = dir.join(format!(
        "models-core-roundtrip-reloaded-{}.bpk",
        std::process::id()
    ));

    model.clone().into_record().save(&original).expect("save");
    let loaded = CnnTransformer::new(&device)
        .try_load_file(&original)
        .expect("load");
    loaded
        .clone()
        .into_record()
        .save(&reloaded)
        .expect("re-save");

    // 新模型的参数与已训练模型不同，因此两个记录逐字节相同就说明
    // 检查点确实带上了每一个参数。
    // 先确认文件非空，避免「两边都写失败、比较两个空文件」这种假通过。
    let before = std::fs::read(&original).expect("read original");
    let after = std::fs::read(&reloaded).expect("read reloaded");
    assert!(!before.is_empty());
    assert_eq!(before, after, "record bytes must survive save -> load");

    // ……并且前向输出也一致。
    let input = fixed_images(&device);
    let a = model
        .forward(input.clone())
        .into_data()
        .try_to_vec::<f32>()
        .expect("logits");
    let b = loaded
        .forward(input)
        .into_data()
        .try_to_vec::<f32>()
        .expect("logits");
    assert_eq!(a.len(), b.len());
    // 逐元素比较并给出容差：logits 经过 f32 运算，允许 1e-6 的浮点误差。
    for (x, y) in a.iter().zip(b.iter()) {
        assert!((x - y).abs() < 1e-6, "logits differ: {x} vs {y}");
    }

    // 清理临时文件；删除失败不影响断言结果。
    let _ = std::fs::remove_file(&original);
    let _ = std::fs::remove_file(&reloaded);
}

/// 单步训练：损失有限且为正，优化一步后评估仍覆盖整个划分。
///
/// 只取 8 个样本、1 个 step，目的是验证“前向 -> 反向 -> 优化”这条链路
/// 能跑通，而不是验证收敛（收敛由 `train` 的完整流程负责）。
///
/// 评估部分额外确认混淆矩阵的元素之和等于样本数：这能发现批次切片
/// 丢样本或重复计数的问题。
#[test]
fn single_training_step() {
    // 训练设备必须带自动微分，否则 `step` 无法反传。
    let device = training_device();
    let mut model = CnnTransformer::new(&device);
    let dataset = data::train_dataset(3);

    let images = slice_images(&dataset, &device, 0, 8);
    let labels = label_tensor(&dataset, &device).slice(0..8);

    let output = model.step(models_core::Batch {
        images,
        targets: labels,
    });
    // 交叉熵在随机初始化时应为正且有限（全对时才会趋近 0）。
    let loss = output.item.loss.clone().into_scalar::<f32>();
    assert!(loss.is_finite(), "loss must be finite, got {loss}");
    assert!(loss > 0.0, "cross entropy starts above zero");

    let mut optim = AdamConfig::new().init();
    model = model.optimize(&mut optim, 3e-3.into(), output.grads);

    let eval = models_core::train::evaluate_dataset(&model, &dataset, &device, 64);
    assert_eq!(eval.samples, dataset.len());
    assert!((0.0..=1.0).contains(&eval.accuracy));
    let total: usize = eval.confusion.iter().flatten().sum();
    assert_eq!(
        total,
        dataset.len(),
        "confusion matrix must cover the split"
    );
}

/// `Dataset::batches` 必须不重不漏地覆盖全部样本，且切片形状正确。
///
/// 同时验证 `crate::train::batch` 切出的张量形状为
/// `[batch, 1, 8, 8]` 与 `[batch]`，这是训练循环的隐含前提。
///
/// 「不重不漏」的判据是把每个区间的长度求和，与数据集样本数比较；
/// 若有重叠或空洞，总和就会偏离。
#[test]
fn batch_helper_covers_every_sample_once() {
    let dataset = data::train_dataset(11);
    let ranges = dataset.batches(32);
    // 512 个样本、批大小 32：应有 16 个区间，每个长度 32。
    let covered: usize = ranges.iter().map(|(start, end)| end - start).sum();
    assert_eq!(covered, dataset.len());
    assert!(ranges.iter().all(|(start, end)| start < end));

    let device = inference_device();
    let images = image_tensor(&dataset, &device);
    let labels = label_tensor(&dataset, &device);
    let first = batch(&images, &labels, ranges[0].0, ranges[0].1);
    assert_eq!(first.images.dims(), [32, 1, 8, 8]);
    assert_eq!(first.targets.dims(), [32]);
}

/// 预置取消令牌时，训练必须在产生第一行进度之前就返回取消错误。
///
/// 断言“没有任何进度行”是关键：它证明取消检查发生在构建设备、加载数据之前，
/// 而不是训练完再丢弃结果。
///
/// 检查点用 [`DEFAULT_CHECKPOINT`]，但因为提前取消，不会真的写盘。
#[test]
fn cancelled_training_returns_immediately() {
    let cancel = AtomicBool::new(true);
    let mut lines = Vec::new();
    let args = TrainArgs::new(2, 32, 42, 3e-3, DEFAULT_CHECKPOINT);
    let error = train(&args, &mut |line| lines.push(line.to_owned()), &cancel)
        .expect_err("a pre-set token must cancel before training starts");
    assert!(error.is_cancelled());
    assert!(lines.is_empty(), "cancelled before the first progress line");
}

/// 训练途中取消：必须返回取消错误、不写检查点，但已经产生过进度。
///
/// 用 100 个 epoch 保证工作线程不会很快跑完，再睡 150ms 后从主线程翻转令牌，
/// 从而稳定命中“训练已经开始但尚未结束”的窗口。
///
/// 三条断言缺一不可：
/// 1. 返回的是取消错误（而不是别的失败）；
/// 2. 检查点文件不存在（取消不能留下半成品）；
/// 3. 进度行里已出现 `parameters`（证明确实开始过训练，而不是提前取消）。
#[test]
fn cancelling_mid_training_stops_before_the_checkpoint() {
    let dir = tmp_dir();
    // 文件名带进程号，避免并行测试互相覆盖；开头先删一次确保断言从干净状态出发。
    let checkpoint = dir.join(format!("models-core-cancel-{}.bpk", std::process::id()));
    let _ = std::fs::remove_file(&checkpoint);

    // 取消令牌由主线程与工作线程共享。
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = cancel.clone();
    let worker_checkpoint = checkpoint.clone();
    let worker = std::thread::spawn(move || {
        let args = TrainArgs::new(100, 32, 42, 3e-3, worker_checkpoint);
        let mut lines = Vec::new();
        let result = train(
            &args,
            &mut |line| lines.push(line.to_owned()),
            &worker_cancel,
        );
        (result, lines)
    });

    // 先让工作线程真正进入训练，再从本线程翻转令牌。
    std::thread::sleep(Duration::from_millis(150));
    cancel.store(true, Ordering::SeqCst);

    let (result, lines) = worker.join().expect("training thread panicked");
    let error = result.expect_err("a cancelled run must return Err");
    assert!(error.is_cancelled(), "{error}");
    assert!(
        !checkpoint.exists(),
        "a cancelled run must not write a checkpoint"
    );
    assert!(
        lines.iter().any(|line| line.contains("parameters")),
        "the run must have started before it was cancelled"
    );
}
