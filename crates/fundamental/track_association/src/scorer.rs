//! 可替换的成对打分器。
//!
//! 生产环境可以把 `PairScorer` 换成 LR/GBDT/MLP；这里提供几何基线，
//! 保证没有模型时算法仍可运行。

use track_core::{AfLamConfig, PairFeatures, PairScorer};

/// 几何/属性线性打分器。
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryScorer {
    /// 偏置。
    pub bias: f64,
    /// 与 `PairFeatures::to_vec` 对应的权重。
    pub weights: [f64; PairFeatures::DIMENSIONS],
}

impl Default for GeometryScorer {
    fn default() -> Self {
        Self::from_config(&AfLamConfig::default())
    }
}

impl GeometryScorer {
    /// 从算法配置构造几何打分器。
    pub fn from_config(config: &AfLamConfig) -> Self {
        Self {
            bias: config.geometry_bias,
            weights: config.geometry_weights,
        }
    }

    /// 创建自定义线性打分器。
    pub fn new(bias: f64, weights: [f64; PairFeatures::DIMENSIONS]) -> Self {
        Self { bias, weights }
    }

    /// 原始线性得分。
    pub fn logit(&self, features: &PairFeatures) -> f64 {
        self.weights
            .iter()
            .zip(features.to_vec())
            .map(|(weight, feature)| weight * feature)
            .sum::<f64>()
            + self.bias
    }
}

impl PairScorer for GeometryScorer {
    fn score(&self, features: &PairFeatures) -> Option<f64> {
        Some(sigmoid(self.logit(features)))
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

/// 固定权重的线性模型，便于测试/替换。
#[derive(Clone, Debug, PartialEq)]
pub struct LinearScorer {
    /// 偏置。
    pub bias: f64,
    /// 特征权重。
    pub weights: Vec<f64>,
}

impl LinearScorer {
    /// 创建线性模型；权重长度必须等于特征维数。
    pub fn new(bias: f64, weights: Vec<f64>) -> Option<Self> {
        (weights.len() == PairFeatures::DIMENSIONS).then_some(Self { bias, weights })
    }
}

impl PairScorer for LinearScorer {
    fn score(&self, features: &PairFeatures) -> Option<f64> {
        if self.weights.len() != PairFeatures::DIMENSIONS {
            return None;
        }
        let logit = self
            .weights
            .iter()
            .zip(features.to_vec())
            .map(|(weight, feature)| weight * feature)
            .sum::<f64>()
            + self.bias;
        Some(sigmoid(logit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(d2: f64, gate_ratio: f64) -> PairFeatures {
        PairFeatures {
            d2_ci: d2,
            gate_ratio,
            ..Default::default()
        }
    }

    #[test]
    fn close_features_score_higher() {
        let scorer = GeometryScorer::default();
        let close = scorer.score(&features(0.1, 0.01)).unwrap();
        let far = scorer.score(&features(10.0, 0.9)).unwrap();
        assert!(close > far);
        assert!(close > 0.5);
    }

    #[test]
    fn same_source_is_penalized() {
        let scorer = GeometryScorer::default();
        let mut features = features(0.1, 0.01);
        features.source_overlap = 1.0;
        assert!(scorer.score(&features).unwrap() < 0.5);
    }

    #[test]
    fn geometry_scorer_uses_configuration() {
        let config = AfLamConfig {
            geometry_bias: 10.0,
            geometry_weights: [0.0; PairFeatures::DIMENSIONS],
            ..AfLamConfig::default()
        };
        let scorer = GeometryScorer::from_config(&config);
        assert!(scorer.score(&features(0.1, 0.01)).unwrap() > 0.99);
    }

    #[test]
    fn linear_scorer_rejects_wrong_dimension() {
        assert!(LinearScorer::new(0.0, vec![0.0; 3]).is_none());
    }
}
