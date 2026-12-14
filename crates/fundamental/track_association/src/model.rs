//! 轻量模型推理：LR/GBDT/MLP 与概率校准。
//!
//! 这里只做推理，不包含训练。模型结构可以从训练侧导出后用构造器装入；
//! 线上热路径不解析 JSON，直接使用数组化节点。

use track_core::{PairFeatures, PairScorer};

/// 概率校准器。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Calibrator {
    /// 不校准。
    #[default]
    Identity,
    /// 温度缩放。
    Temperature(f64),
    /// Platt scaling，对 logit 做仿射变换。
    Platt { a: f64, b: f64 },
}

impl Calibrator {
    /// 对原始概率做校准。
    pub fn apply(self, probability: f64) -> f64 {
        let probability = probability.clamp(1e-6, 1.0 - 1e-6);
        match self {
            Self::Identity => probability,
            Self::Temperature(temperature) => {
                let temperature = temperature.max(1e-6);
                sigmoid(logit(probability) / temperature)
            }
            Self::Platt { a, b } => sigmoid(a * logit(probability) + b),
        }
    }
}

/// GBDT 的一个节点。
#[derive(Clone, Debug, PartialEq)]
pub enum TreeNode {
    /// 按特征阈值分裂。
    Split {
        feature: usize,
        threshold: f64,
        left: usize,
        right: usize,
    },
    /// 叶节点输出。
    Leaf(f64),
}

/// 一棵回归树。
#[derive(Clone, Debug, PartialEq)]
pub struct GbdtTree {
    pub nodes: Vec<TreeNode>,
}

impl GbdtTree {
    /// 对特征向量求值。
    pub fn evaluate(&self, features: &[f64]) -> f64 {
        let mut index = 0usize;
        for _ in 0..=self.nodes.len() {
            let Some(node) = self.nodes.get(index) else {
                return 0.0;
            };
            match node {
                TreeNode::Leaf(value) => return *value,
                TreeNode::Split {
                    feature,
                    threshold,
                    left,
                    right,
                } => {
                    let value = features.get(*feature).copied().unwrap_or(0.0);
                    index = if value <= *threshold { *left } else { *right };
                }
            }
        }
        0.0
    }
}

/// GBDT 模型。
#[derive(Clone, Debug, PartialEq)]
pub struct GbdtModel {
    pub trees: Vec<GbdtTree>,
    pub bias: f64,
    pub learning_rate: f64,
}

impl GbdtModel {
    /// 原始 margin。
    pub fn logit(&self, features: &[f64]) -> f64 {
        self.bias
            + self
                .trees
                .iter()
                .map(|tree| tree.evaluate(features))
                .sum::<f64>()
                * self.learning_rate
    }
}

/// GBDT 打分配置。
#[derive(Clone, Debug, PartialEq)]
pub struct GbdtScorer {
    pub model: GbdtModel,
    pub calibrator: Calibrator,
}

impl PairScorer for GbdtScorer {
    fn score(&self, features: &PairFeatures) -> Option<f64> {
        Some(
            self.calibrator
                .apply(sigmoid(self.model.logit(&features.to_vec()))),
        )
    }
}

/// MLP 激活函数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Relu,
    Tanh,
}

/// 全连接层。
#[derive(Clone, Debug, PartialEq)]
pub struct DenseLayer {
    /// `weights[out][in]`。
    pub weights: Vec<Vec<f64>>,
    pub biases: Vec<f64>,
}

/// MLP 模型；最后一层输出 logit。
#[derive(Clone, Debug, PartialEq)]
pub struct MlpModel {
    pub layers: Vec<DenseLayer>,
    pub activation: Activation,
}

impl MlpModel {
    /// 前向推理。
    pub fn logit(&self, features: &[f64]) -> f64 {
        let mut current = features.to_vec();
        for (index, layer) in self.layers.iter().enumerate() {
            let mut next = Vec::with_capacity(layer.biases.len());
            for (row, bias) in layer.weights.iter().zip(&layer.biases) {
                let value = row
                    .iter()
                    .zip(&current)
                    .map(|(weight, input)| weight * input)
                    .sum::<f64>()
                    + bias;
                next.push(value);
            }
            if index + 1 < self.layers.len() {
                for value in &mut next {
                    *value = match self.activation {
                        Activation::Relu => value.max(0.0),
                        Activation::Tanh => value.tanh(),
                    };
                }
            }
            current = next;
        }
        current.first().copied().unwrap_or(0.0)
    }
}

/// MLP 打分配置。
#[derive(Clone, Debug, PartialEq)]
pub struct MlpScorer {
    pub model: MlpModel,
    pub calibrator: Calibrator,
}

impl PairScorer for MlpScorer {
    fn score(&self, features: &PairFeatures) -> Option<f64> {
        Some(
            self.calibrator
                .apply(sigmoid(self.model.logit(&features.to_vec()))),
        )
    }
}

/// 稳定 sigmoid。
pub fn sigmoid(value: f64) -> f64 {
    if value >= 0.0 {
        1.0 / (1.0 + (-value).exp())
    } else {
        let exp = value.exp();
        exp / (1.0 + exp)
    }
}

/// logit。
pub fn logit(probability: f64) -> f64 {
    let probability = probability.clamp(1e-6, 1.0 - 1e-6);
    (probability / (1.0 - probability)).ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features() -> PairFeatures {
        PairFeatures {
            d2_ci: 0.1,
            ..Default::default()
        }
    }

    #[test]
    fn gbdt_leaf_tree_outputs_calibrated_probability() {
        let scorer = GbdtScorer {
            model: GbdtModel {
                trees: vec![GbdtTree {
                    nodes: vec![TreeNode::Leaf(3.0)],
                }],
                bias: 0.0,
                learning_rate: 1.0,
            },
            calibrator: Calibrator::Identity,
        };
        assert!(scorer.score(&features()).unwrap() > 0.9);
    }

    #[test]
    fn gbdt_split_uses_feature_threshold() {
        let tree = GbdtTree {
            nodes: vec![
                TreeNode::Split {
                    feature: 0,
                    threshold: 1.0,
                    left: 1,
                    right: 2,
                },
                TreeNode::Leaf(-2.0),
                TreeNode::Leaf(2.0),
            ],
        };
        assert_eq!(tree.evaluate(&[0.5]), -2.0);
        assert_eq!(tree.evaluate(&[2.0]), 2.0);
    }

    #[test]
    fn mlp_forward_and_calibration_run() {
        let scorer = MlpScorer {
            model: MlpModel {
                layers: vec![DenseLayer {
                    weights: vec![vec![1.0; PairFeatures::DIMENSIONS]],
                    biases: vec![0.0],
                }],
                activation: Activation::Relu,
            },
            calibrator: Calibrator::Temperature(1.5),
        };
        assert!(scorer.score(&features()).unwrap().is_finite());
    }

    #[test]
    fn temperature_calibration_is_monotonic() {
        let calibrator = Calibrator::Temperature(2.0);
        assert!(calibrator.apply(0.7) > calibrator.apply(0.3));
    }
}
