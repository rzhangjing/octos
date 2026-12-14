//! 航迹关联与融合的错误类型。

/// 算法错误。
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TrackError {
    /// 航迹没有有效点。
    #[error("track has no points")]
    EmptyTrack,

    /// 输入没有数据源。
    #[error("no sources supplied")]
    NoSources,

    /// 所有源都没有可用航迹，无法选锚点。
    #[error("no anchor source with usable tracks")]
    NoAnchor,

    /// 协方差矩阵不可逆。
    #[error("covariance matrix is singular")]
    SingularCovariance,

    /// 配置非法。
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    /// 融合航迹不存在。
    #[error("fused track not found")]
    FusedTrackNotFound,

    /// 分配问题规模超出当前实现上限。
    #[error("assignment problem is too large")]
    AssignmentTooLarge,

    /// 内部状态不一致。
    #[error("inconsistent algorithm state: {0}")]
    InconsistentState(String),
}
