//! 确定性合成数据：4 个类别的 8x8 单通道图像。
//!
//! 不下载数据集、不读取外部文件：每个样本都由带种子的 `rand` RNG 现场生成，
//! 因此 `(seed, split)` 完全决定一个批次的内容。图案经过挑选，小型 CNN 能学会
//! 但并非平凡可分：每个像素都叠加高斯噪声，最后再对整张图做逐样本的
//! 对比度归一化。

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

// ---------------------------------------------------------------------------
// 公开常量：形状与数据集规模
//
// 这些常量既被模型结构（决定卷积与池化后的张量形状）使用，也被测试
// （断言划分大小）使用，因此集中定义在这里。
// ---------------------------------------------------------------------------

/// 图像边长（正方形）。
pub const IMAGE_SIZE: usize = 8;
/// 输入通道数。
pub const CHANNELS: usize = 1;
/// 类别数（横条纹、竖条纹、棋盘、十字）。
pub const NUM_CLASSES: usize = 4;
/// 训练集的样本数。
pub const TRAIN_SAMPLES: usize = 512;
/// 测试集的样本数。
pub const TEST_SAMPLES: usize = 128;

/// 扁平存储的、按行优先排列的一批图像及其整数类别标签。
///
/// 不变量：`images.len() == labels.len() * CHANNELS * IMAGE_SIZE * IMAGE_SIZE`，
/// 且每个像素的取值都被归一化到 `[0, 1]`。
#[derive(Debug, Clone, PartialEq)]
pub struct Dataset {
    /// `len() * CHANNELS * IMAGE_SIZE * IMAGE_SIZE` 个 `[0, 1]` 区间内的浮点数。
    pub images: Vec<f32>,
    /// 每个样本一个类别下标，取值在 `0..NUM_CLASSES`。
    pub labels: Vec<i64>,
}

impl Dataset {
    /// 样本数量。
    pub fn len(&self) -> usize {
        self.labels.len()
    }

    /// 数据集不含任何样本时返回 `true`。
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    /// 每个样本包含多少个标量值（`CHANNELS * IMAGE_SIZE * IMAGE_SIZE`）。
    pub fn samples_per_item() -> usize {
        CHANNELS * IMAGE_SIZE * IMAGE_SIZE
    }

    /// 按顺序返回大小为 `batch_size` 的各个批次的 `(start, end)` 行区间。
    ///
    /// `batch_size` 为 0 时按 1 处理；最后一批可能不足 `batch_size`。
    /// 这些区间首尾相接、互不重叠，并完整覆盖 `0..len()`。
    pub fn batches(&self, batch_size: usize) -> Vec<(usize, usize)> {
        let batch_size = batch_size.max(1);
        let mut ranges = Vec::new();
        let mut start = 0;
        while start < self.len() {
            let end = (start + batch_size).min(self.len());
            ranges.push((start, end));
            start = end;
        }
        ranges
    }

    /// 统计每个类别各有多少样本。
    ///
    /// 返回长度为 [`NUM_CLASSES`] 的数组，下标即类别；
    /// 数据生成保证各类别数量相等（均匀分布）。
    pub fn class_histogram(&self) -> [usize; NUM_CLASSES] {
        let mut counts = [0usize; NUM_CLASSES];
        for &label in &self.labels {
            counts[label as usize] += 1;
        }
        counts
    }
}

/// 为类别 `class` 生成 `[pixel; IMAGE_SIZE * IMAGE_SIZE]` 形状的原型图案。
///
/// * `0` —— 横条纹（行交替）
/// * `1` —— 竖条纹（列交替）
/// * `2` —— 棋盘（行、列同时交替）
/// * `3` —— 十字（中间行与中间列）
///
/// 未知类别统一落到“十字”分支，因此不会 panic；像素值只有 0 和 1。
fn prototype(class: usize) -> [f32; IMAGE_SIZE * IMAGE_SIZE] {
    let mid = IMAGE_SIZE / 2;
    let mut out = [0.0f32; IMAGE_SIZE * IMAGE_SIZE];
    for row in 0..IMAGE_SIZE {
        for col in 0..IMAGE_SIZE {
            out[row * IMAGE_SIZE + col] = match class {
                0 => (row % 2) as f32,
                1 => (col % 2) as f32,
                2 => ((row + col) % 2) as f32,
                _ => {
                    if row == mid || col == mid {
                        1.0
                    } else {
                        0.0
                    }
                }
            };
        }
    }
    out
}

/// 逐样本的高斯噪声标准差。
///
/// 取值经过调参：既要让四个类别可学，又不能让一个 epoch 就学完。
/// 当它为 `0.45` 时，2 个 epoch 就能到 100% 测试准确率，演示看起来像“假通过”；
/// 当它为 `0.8` 时，3 个 epoch 大致爬升 `~70% -> ~80% -> ~86%`，10 个 epoch
/// 约到 `~93%`，打印出来的数字才体现真实学习过程与合理的错误率。
///
/// 该常量只影响训练集与测试集的像素强度，不改变标签；
/// 因此调大它会让任务变难，但不会让任务变得不可分（原型图案仍然可辨）。
const NOISE_STD: f32 = 0.8;

/// 生成 `count` 个标签均衡、且对 `seed` 完全确定的样本。
///
/// 流程：按 `index % NUM_CLASSES` 轮转类别取原型 -> 逐像素叠加
/// `NOISE_STD` 的高斯噪声 -> 整图零均值单位方差归一化并压到 `[0, 1]`。
///
/// 不变量：返回的 `images.len() == count * Dataset::samples_per_item()`，
/// `labels.len() == count`，且所有像素都落在 `[0, 1]` 内。
///
/// `count` 为 0 时返回空数据集（两个 `Vec` 都为空），不会 panic。
fn generate(count: usize, seed: u64) -> Dataset {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut images = Vec::with_capacity(count * Dataset::samples_per_item());
    let mut labels = Vec::with_capacity(count);

    for index in 0..count {
        // 类别均衡：先按顺序轮转，剩下的差异交给噪声。
        let class = index % NUM_CLASSES;
        let base = prototype(class);

        // 由两个均匀分布得到独立高斯噪声（Box-Muller），标准差为 NOISE_STD。
        let mut sum = 0.0f32;
        let mut pixels = [0.0f32; IMAGE_SIZE * IMAGE_SIZE];
        for (pixel, &value) in pixels.iter_mut().zip(base.iter()) {
            let u1: f32 = rng.random_range(1e-7f32..1.0f32);
            let u2: f32 = rng.random_range(0.0f32..1.0f32);
            let normal = (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
            *pixel = value + normal * NOISE_STD;
            sum += *pixel;
        }

        // 逐样本对比度归一化：让各样本的噪声尺度可比，并避免网络只依赖绝对亮度。
        let mean = sum / pixels.len() as f32;
        let variance = pixels
            .iter()
            .map(|p| {
                let d = p - mean;
                d * d
            })
            .sum::<f32>()
            / pixels.len() as f32;
        // 下界 1e-4：常数图像方差为 0，直接除会得到 NaN。
        let std = variance.sqrt().max(1e-4);

        for pixel in pixels.iter_mut() {
            *pixel = ((*pixel - mean) / std).clamp(-1.0, 1.0) * 0.5 + 0.5;
            images.push(*pixel);
        }
        labels.push(class as i64);
    }

    Dataset { images, labels }
}

/// 训练集（内容由 `seed` 决定）。
///
/// 固定生成 [`TRAIN_SAMPLES`] 个样本，类别均衡。
pub fn train_dataset(seed: u64) -> Dataset {
    generate(TRAIN_SAMPLES, seed)
}

/// 测试集，由 `seed` 派生出的另一条独立随机流生成。
///
/// 对种子做异或常量再生成，确保测试样本与训练样本不重合，
/// 即使两者使用同一个 `seed`。
pub fn test_dataset(seed: u64) -> Dataset {
    generate(TEST_SAMPLES, seed ^ 0x5EED_5EED_5EED_5EED)
}

/// 单元测试：原型图案互异与种子划分可复现。
#[cfg(test)]
mod tests {
    use super::*;

    /// 四个类别的原型图案必须两两不同，否则分类任务本身无解。
    ///
    /// 用双重循环只比较“类 a 与类 b”（`b > a`）的组合，避免重复比较。
    #[test]
    fn prototypes_are_distinct() {
        for class in 0..NUM_CLASSES {
            for other in (class + 1)..NUM_CLASSES {
                assert_ne!(
                    prototype(class),
                    prototype(other),
                    "classes {class} and {other} share a prototype"
                );
            }
        }
    }

    /// 同一 `seed` 的同一划分必须逐位相同；换 `seed` 必须改变像素。
    ///
    /// 同时校验两个划分的样本数与文档一致。
    #[test]
    fn the_seeded_split_is_reproducible() {
        let first = train_dataset(7);
        let second = train_dataset(7);
        assert_eq!(first, second);
        assert_eq!(first.len(), TRAIN_SAMPLES);
        assert_ne!(first.images, train_dataset(8).images);
        assert_eq!(test_dataset(7), test_dataset(7));
        assert_eq!(test_dataset(7).len(), TEST_SAMPLES);
    }
}
