//! `CnnTransformer`：小型 CNN 前端 + 一层 Transformer 编码器。
//!
//! Burn 0.22 改用 [`Device`] 选择执行后端，而不再用 `B: Backend` 类型参数，
//! 因此模型是一个派生 [`Module`] 的普通结构体，每层都是具体模块类型。

use burn::nn::attention::{MhaInput, MultiHeadAttention, MultiHeadAttentionConfig};
use burn::nn::conv::{Conv2d, Conv2dConfig};
use burn::nn::loss::CrossEntropyLossConfig;
use burn::nn::pool::{MaxPool2d, MaxPool2dConfig};
use burn::nn::{
    Dropout, DropoutConfig, LayerNorm, LayerNormConfig, Linear, LinearConfig, PaddingConfig2d, Relu,
};
use burn::prelude::*;
use burn::train::{ClassificationOutput, TrainOutput, TrainStep};

use crate::data;

// ---------------------------------------------------------------------------
// 结构常量：形状在编译期确定，前向路径上的每个维度都能由这些常量推出
// ---------------------------------------------------------------------------

/// 输入图像的边长（正方形）。
pub const IMAGE_SIZE: usize = data::IMAGE_SIZE;
/// 输入通道数。
pub const IN_CHANNELS: usize = data::CHANNELS;
/// 输出类别数。
pub const NUM_CLASSES: usize = data::NUM_CLASSES;
/// 第一层卷积输出的通道数。
pub const CONV1_CHANNELS: usize = 8;
/// 第二层卷积输出的通道数。
pub const CONV2_CHANNELS: usize = 16;
/// Transformer 的宽度（`d_model`），同时也是喂给它的通道数。
pub const D_MODEL: usize = CONV2_CHANNELS;
/// 注意力头数（每个头看到 `D_MODEL / N_HEADS = 4` 个特征）。
pub const N_HEADS: usize = 4;
/// 编码器层内前馈网络的隐藏层宽度。
pub const D_FF: usize = 32;
/// 经过两次 2x2 池化后的空间位置数：`(8/2/2)^2`，即 token 个数。
pub const TOKENS: usize = 4;
/// Dropout 概率。取零可让训练与评估完全一致、演示可复现；
/// 需要正则化时再调高。
pub const DROPOUT: f64 = 0.0;

// ---------------------------------------------------------------------------
// 批次类型
// ---------------------------------------------------------------------------

/// 一批图像及其类别下标，位于训练所用设备上。
///
/// 形状约定：`images` 为 `[batch, 1, 8, 8]`，`targets` 为 `[batch]`，
/// 两者第 0 维必须相等（由 [`crate::train::batch`] 保证）。
#[derive(Clone, Debug)]
pub struct Batch {
    /// 图像张量，形状 `[batch, 1, 8, 8]`。
    pub images: Tensor<4>,
    /// 类别下标，形状 `[batch]`，取值 `0..NUM_CLASSES`。
    pub targets: Tensor<1, Int>,
}

// ---------------------------------------------------------------------------
// 网络本体
// ---------------------------------------------------------------------------

/// CNN 前端 + 单层 Transformer 编码器的分类器。
///
/// 数据形状流转：
/// `[batch, 1, 8, 8]` -> conv1 `[batch, 8, 8, 8]` -> pool `[batch, 8, 4, 4]`
/// -> conv2 `[batch, 16, 4, 4]` -> pool `[batch, 16, 2, 2]`
/// -> tokens `[batch, 4, 16]` -> encoder `[batch, 4, 16]`
/// -> mean-pool `[batch, 16]` -> logits `[batch, 4]`。
///
/// 字段按前向顺序排列，便于对照 [`CnnTransformer::layer_summary`] 的输出。
#[derive(Module, Debug)]
pub struct CnnTransformer {
    /// 第一层卷积：1 通道 -> 8 通道，3x3，Same 填充。
    conv1: Conv2d,
    /// conv1 之后的 ReLU。
    relu1: Relu,
    /// 第二层卷积：8 通道 -> 16 通道，3x3，Same 填充。
    conv2: Conv2d,
    /// conv2 之后的 ReLU。
    relu2: Relu,
    /// 两个卷积块共用的 2x2 最大池化。
    pool: MaxPool2d,
    /// 单头或多头自注意力（此处为 4 头）。
    attn: MultiHeadAttention,
    /// 注意力残差之后的第一层 LayerNorm。
    norm1: LayerNorm,
    /// 前馈网络第一层：`d_model -> d_ff`。
    ffn1: Linear,
    /// 前馈网络第二层：`d_ff -> d_model`。
    ffn2: Linear,
    /// 前馈网络内部的 ReLU。
    relu3: Relu,
    /// 前馈残差之前的 Dropout（默认概率为 0，即恒等映射）。
    dropout: Dropout,
    /// 前馈残差之后的第二层 LayerNorm。
    norm2: LayerNorm,
    /// 最终分类头：`d_model -> NUM_CLASSES`。
    classifier: Linear,
}

impl CnnTransformer {
    /// 在 `device` 上构建模型，参数随机初始化。
    ///
    /// 若设备 RNG 已用 `device.seed(..)` 设过种子，则初始化完全可复现
    /// （见 [`crate::train::train`]）。返回的模型尚未训练。
    pub fn new(device: &Device) -> Self {
        // `Same` 填充让 8x8 网格保持到池化后的 2x2 token 网格。
        let conv1 = Conv2dConfig::new([IN_CHANNELS, CONV1_CHANNELS], [3, 3])
            .with_padding(PaddingConfig2d::Same)
            .init(device);
        let conv2 = Conv2dConfig::new([CONV1_CHANNELS, CONV2_CHANNELS], [3, 3])
            .with_padding(PaddingConfig2d::Same)
            .init(device);

        Self {
            conv1,
            relu1: Relu::new(),
            conv2,
            relu2: Relu::new(),
            pool: MaxPool2dConfig::new([2, 2]).init(),
            attn: MultiHeadAttentionConfig::new(D_MODEL, N_HEADS)
                .with_dropout(DROPOUT)
                .init(device),
            norm1: LayerNormConfig::new(D_MODEL).init(device),
            ffn1: LinearConfig::new(D_MODEL, D_FF).init(device),
            ffn2: LinearConfig::new(D_FF, D_MODEL).init(device),
            relu3: Relu::new(),
            dropout: DropoutConfig::new(DROPOUT).init(),
            norm2: LayerNormConfig::new(D_MODEL).init(device),
            classifier: LinearConfig::new(D_MODEL, NUM_CLASSES).init(device),
        }
    }

    /// CNN 前端：两个“卷积 + 池化”块，输出 `[batch, 16, 2, 2]`。
    ///
    /// 两次池化把 8x8 降到 2x2，也就是 4 个空间位置（token）。
    fn features(&self, input: Tensor<4>) -> Tensor<4> {
        let x = self.conv1.forward(input);
        let x = self.relu1.forward(x);
        let x = self.pool.forward(x);
        let x = self.conv2.forward(x);
        let x = self.relu2.forward(x);
        self.pool.forward(x)
    }

    /// 一层 Transformer 编码器（post-norm）：先做自注意力残差，再做逐位置前馈残差。
    ///
    /// 输入输出都是 `[batch, TOKENS, D_MODEL]`，形状不变，因此可以直接串联。
    /// post-norm 的写法是 `norm(x + sublayer(x))`，与 pre-norm 相反。
    fn encode(&self, tokens: Tensor<3>) -> Tensor<3> {
        let attn = self
            .attn
            .forward(MhaInput::self_attn(tokens.clone()))
            .context;
        let x = self.norm1.forward(tokens + attn);

        let ff = self.ffn1.forward(x.clone());
        let ff = self.relu3.forward(ff);
        let ff = self.ffn2.forward(ff);
        let ff = self.dropout.forward(ff);
        self.norm2.forward(x + ff)
    }

    /// 完整前向：`[batch, 1, 8, 8]` -> logits `[batch, 4]`。
    ///
    /// 池化后的特征图被视为 4 个 token，每个 token 的 16 维通道向量即其嵌入；
    /// 编码后对所有 token 做均值池化，再经分类头输出每类得分。
    pub fn forward(&self, input: Tensor<4>) -> Tensor<2> {
        let [batch, _, _, _] = input.dims();

        // [batch, 16, 2, 2] -> [batch, 16, 4] -> [batch, 4, 16]：
        // 每个空间位置一个 token，其通道向量即嵌入。
        let x = self.features(input);
        let x = x.reshape([batch, CONV2_CHANNELS, TOKENS]);
        let tokens = x.permute([0, 2, 1]);

        let encoded = self.encode(tokens);
        let pooled = encoded.mean_dim(1).reshape([batch, D_MODEL]);
        self.classifier.forward(pooled)
    }

    /// 一个批次的前向 + 交叉熵损失。
    ///
    /// 返回的 `ClassificationOutput` 同时携带损失、logits 与目标，
    /// 可直接交给 [`TrainOutput`] 或评估代码使用。
    pub fn forward_classification(&self, batch: Batch) -> ClassificationOutput {
        let logits = self.forward(batch.images);
        let device = logits.device();
        let loss = CrossEntropyLossConfig::new()
            .init(&device)
            .forward(logits.clone(), batch.targets.clone());
        ClassificationOutput::new(loss, logits, batch.targets)
    }

    /// 按前向顺序列出每层的参数数量（用于训练摘要打印）。
    ///
    /// 返回 `(层名, 参数数)` 列表；两个前馈层合并为一行，
    /// 两个池化层都不含参数（因此数值为 0）。
    ///
    /// 该列表只用于展示，不参与计算；新增层时应同步补充，否则训练日志会
    /// 少一行，但模型行为不受影响。
    pub fn layer_summary(&self) -> Vec<(&'static str, usize)> {
        vec![
            ("conv1 (1->8, 3x3)", self.conv1.num_params()),
            ("pool1 (2x2)", self.pool.num_params()),
            ("conv2 (8->16, 3x3)", self.conv2.num_params()),
            ("pool2 (2x2)", self.pool.num_params()),
            ("mha (d_model=16, heads=4)", self.attn.num_params()),
            ("norm1", self.norm1.num_params()),
            (
                "ffn (16->32->16)",
                self.ffn1.num_params() + self.ffn2.num_params(),
            ),
            ("norm2", self.norm2.num_params()),
            ("classifier (16->4)", self.classifier.num_params()),
        ]
    }
}

impl TrainStep for CnnTransformer {
    /// 训练步的输入：一个 [`Batch`]。
    type Input = Batch;
    /// 训练步的输出：分类输出（损失 + logits + 目标）。
    type Output = ClassificationOutput;

    /// 一次前向 + 反向，返回梯度与中间结果供优化器使用。
    ///
    /// 不更新参数本身；参数更新由调用方的 `optimize` 完成。
    fn step(&self, batch: Batch) -> TrainOutput<Self::Output> {
        let output = self.forward_classification(batch);
        let grads = output.loss.backward();
        TrainOutput::new(self, grads, output)
    }
}
