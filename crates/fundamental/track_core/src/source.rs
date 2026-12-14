//! 源画像与源集合。

use std::collections::BTreeSet;

use crate::SourceId;

/// 一个数据源的静态/在线可信度画像。
#[derive(Clone, Debug, PartialEq)]
pub struct SourceProfile {
    /// 源标识。
    pub id: SourceId,
    /// 历史准确率或人工配置可信度，范围 `[0, 1]`。
    pub reliability: f64,
    /// 航迹质量均值，范围 `[0, 1]`。
    pub quality: f64,
    /// 时间/空间覆盖率，范围 `[0, 1]`。
    pub coverage: f64,
    /// 数据新鲜度，范围 `[0, 1]`。
    pub freshness: f64,
    /// 偏差风险，范围 `[0, 1]`，越大越不可信。
    pub bias_risk: f64,
    /// 源类型标签，例如 radar/ADS-B/AIS。
    pub kind: Option<String>,
}

impl SourceProfile {
    /// 创建源画像。
    pub fn new(id: SourceId) -> Self {
        Self {
            id,
            reliability: 0.8,
            quality: 0.8,
            coverage: 1.0,
            freshness: 1.0,
            bias_risk: 0.0,
            kind: None,
        }
    }

    /// 排序得分；分数越高越适合作为锚点源。
    pub fn rank_score(&self) -> f64 {
        self.reliability * 0.40 + self.quality * 0.25 + self.coverage * 0.15 + self.freshness * 0.10
            - self.bias_risk * 0.10
    }

    /// 成员融合权重。
    pub fn fusion_weight(&self) -> f64 {
        (self.reliability * self.quality * (1.0 - self.bias_risk)).clamp(1e-3, 1.0)
    }
}

/// 一个融合航迹当前覆盖的源集合。
pub type SourceSet = BTreeSet<SourceId>;
