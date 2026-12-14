//! AF-LAM 配置。

use crate::TrackError;

/// 锚点递进融合关联算法配置。
#[derive(Clone, Debug, PartialEq)]
pub struct AfLamConfig {
    /// 空间网格边长，米。
    pub cell_size_m: f64,
    /// 时间分桶，秒。
    pub time_bucket_s: f64,
    /// 每轨关键帧数量。
    pub keyframes: usize,
    /// 每轨候选 Top-K。
    pub top_k: usize,
    /// 候选边安全上限。
    pub max_edges: usize,
    /// 卡方门限，默认 3 自由度 0.999。
    pub chi2_gate: f64,
    /// 门限缩放。
    pub gate_scale: f64,
    /// 物理最大速度，米/秒。
    pub max_speed_mps: f64,
    /// 最大速度差，米/秒。
    pub max_speed_diff_mps: f64,
    /// 最大时间差，秒。
    pub max_time_gap_s: f64,
    /// 接受融合的最小 q。
    pub match_q: f64,
    /// 进入复核的最小 q。
    pub review_q: f64,
    /// 接受所需的 top-1/top-2 分数差。
    pub margin: f64,
    /// 拆分阈值。
    pub split_q: f64,
    /// 簇覆盖阈值。
    pub coverage: f64,
    /// 簇大小上限。
    /// 审计阶段允许的位置容差，用于补偿系统偏差。
    pub audit_position_tolerance_m: f64,
    /// 审计阶段允许的速度容差。
    pub audit_velocity_tolerance_mps: f64,
    /// 审计阶段置信度下限。
    pub audit_min_confidence: f64,
    pub max_cluster_size: usize,
    /// 自动确认置信度。
    pub auto_confidence: f64,
    /// 锚点源最低可信度。
    pub anchor_min_reliability: f64,
    /// 顺序 CI 融合权重。
    /// 输入不提供协方差时使用的固定位置方差（m²）。
    pub position_variance_m2: f64,
    pub fusion_omega: f64,
    /// 单个分配连通分量的最大规模；超过后退化为贪心。
    pub max_assignment_component: usize,
}

impl Default for AfLamConfig {
    fn default() -> Self {
        Self {
            cell_size_m: 5_000.0,
            time_bucket_s: 5.0,
            keyframes: 12,
            top_k: 8,
            max_edges: 800_000,
            chi2_gate: 16.266,
            gate_scale: 1.0,
            max_speed_mps: 1_000.0,
            max_speed_diff_mps: 100.0,
            max_time_gap_s: 30.0,
            match_q: 0.90,
            review_q: 0.80,
            margin: 0.05,
            split_q: 0.70,
            coverage: 0.50,
            audit_position_tolerance_m: 500.0,
            audit_velocity_tolerance_mps: 10.0,
            audit_min_confidence: 0.80,
            max_cluster_size: 32,
            auto_confidence: 0.90,
            anchor_min_reliability: 0.60,
            position_variance_m2: 400.0,
            fusion_omega: 0.5,
            max_assignment_component: 128,
        }
    }
}

impl AfLamConfig {
    /// 面向“只含时间/位置”的基本信息场景的优化配置。
    ///
    /// 该配置在多次不同种子的编队+典型飞行方式仿真上取得最佳平均 F1，
    /// 不使用协方差、质量、分类和呼号输入。
    pub fn basic_tuned() -> Self {
        Self {
            max_cluster_size: 100,
            top_k: 64,
            max_edges: 2_000_000,
            match_q: 0.80,
            review_q: 0.70,
            margin: 0.005,
            position_variance_m2: 1_600.0,
            audit_position_tolerance_m: 1.0,
            audit_velocity_tolerance_mps: 10.0,
            audit_min_confidence: 0.80,
            ..Self::default()
        }
    }

    /// 校验配置。
    pub fn validate(&self) -> Result<(), TrackError> {
        if self.cell_size_m <= 0.0
            || self.time_bucket_s <= 0.0
            || self.keyframes == 0
            || self.top_k == 0
            || self.max_edges == 0
            || self.max_cluster_size == 0
        {
            return Err(TrackError::InvalidConfig(
                "sizes, keyframes, top_k, max_edges and max_cluster_size must be positive".into(),
            ));
        }
        for (name, value) in [
            ("chi2_gate", self.chi2_gate),
            ("gate_scale", self.gate_scale),
            ("max_speed_mps", self.max_speed_mps),
            ("max_speed_diff_mps", self.max_speed_diff_mps),
            ("max_time_gap_s", self.max_time_gap_s),
            ("position_variance_m2", self.position_variance_m2),
            (
                "audit_position_tolerance_m",
                self.audit_position_tolerance_m,
            ),
            (
                "audit_velocity_tolerance_mps",
                self.audit_velocity_tolerance_mps,
            ),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(TrackError::InvalidConfig(format!(
                    "{name} must be positive"
                )));
            }
        }
        for (name, value) in [
            ("match_q", self.match_q),
            ("review_q", self.review_q),
            ("margin", self.margin),
            ("split_q", self.split_q),
            ("audit_min_confidence", self.audit_min_confidence),
            ("coverage", self.coverage),
            ("auto_confidence", self.auto_confidence),
            ("anchor_min_reliability", self.anchor_min_reliability),
            ("fusion_omega", self.fusion_omega),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(TrackError::InvalidConfig(format!(
                    "{name} must be in [0,1]"
                )));
            }
        }
        if self.max_assignment_component == 0 {
            return Err(TrackError::InvalidConfig(
                "max_assignment_component must be positive".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::AfLamConfig;

    #[test]
    fn default_config_is_valid() {
        assert!(AfLamConfig::default().validate().is_ok());
    }

    #[test]
    fn invalid_threshold_is_rejected() {
        let config = AfLamConfig {
            match_q: 1.5,
            ..AfLamConfig::default()
        };
        assert!(config.validate().is_err());
    }
}
