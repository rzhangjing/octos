//! 关联算法使用的可替换打分器。

use crate::PairFeatures;

/// 候选边打分器。
///
/// 返回 `[0,1]` 的同目标概率；返回 `None` 表示模型拒绝评分，
/// 调用方应回退几何打分。
pub trait PairScorer: Send + Sync {
    /// 打分。
    fn score(&self, features: &PairFeatures) -> Option<f64>;
}
