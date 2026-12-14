//! AF-LAM 输出与统计。

use crate::{FusedTrack, Membership, SourceId};

/// 一次批处理的输出。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AfLamOutput {
    /// 融合航迹。
    pub fused_tracks: Vec<FusedTrack>,
    /// 扁平成员记录，便于写关联表。
    pub memberships: Vec<Membership>,
    /// 统计信息。
    pub stats: PipelineStats,
    /// 实际使用的源顺序。
    pub source_order: Vec<SourceId>,
}

/// 批处理统计。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PipelineStats {
    /// 输入航迹数。
    pub input_tracks: usize,
    /// 候选边数。
    pub candidate_edges: usize,
    /// 接受融合的边数。
    pub accepted_edges: usize,
    /// 复核边数。
    pub review_edges: usize,
    /// 未匹配源航迹数。
    pub unmatched_tracks: usize,
    /// 初始融合航迹数。
    pub initial_fused: usize,
    /// 最终融合航迹数。
    pub final_fused: usize,
    /// 被拆分成员数。
    pub split_members: usize,
    /// 被合并融合航迹数。
    pub merged_fused: usize,
    /// 候选截断数。
    pub truncated_edges: usize,
    /// 处理耗时，毫秒。
    pub elapsed_ms: f64,
}
