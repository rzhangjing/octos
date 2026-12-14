//! 航迹、源和融合航迹的标识类型。

/// 数据源标识。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(pub u32);

/// 局部航迹标识，在源内唯一。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

/// 融合航迹标识，在场景内唯一。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FusedId(pub u64);

/// 融合航迹的发布状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FusedStatus {
    /// 证据不足，等待后续源确认。
    #[default]
    Tentative,
    /// 置信度足够，可自动发布。
    Confirmed,
    /// 有歧义或低置信，需要人工复核。
    Review,
    /// 被拆分或拒绝。
    Rejected,
}

/// 单个成员在融合航迹中的状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MembershipStatus {
    /// 已接受并参与融合。
    Accepted,
    /// 参与融合但置信度偏低。
    Review,
    /// 仅作为候选保留。
    #[default]
    Candidate,
}
