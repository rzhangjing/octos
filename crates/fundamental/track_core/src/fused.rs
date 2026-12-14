//! 融合航迹、成员和关联证据。

use crate::{
    FusedId, FusedStatus, FusionState, MembershipStatus, SourceId, SourceSet, TrackId, TrackSummary,
};

/// 一个源航迹加入融合航迹后的成员记录。
#[derive(Clone, Debug, PartialEq)]
pub struct Membership {
    /// 融合航迹 ID。
    pub fused_id: FusedId,
    /// 来源源。
    pub source: SourceId,
    /// 源内航迹 ID。
    pub track_id: TrackId,
    /// 加入时的同目标概率。
    pub q: f64,
    /// 融合权重。
    pub weight: f64,
    /// 成员状态。
    pub status: MembershipStatus,
    /// 该成员对应的时间。
    pub time: f64,
}

/// 一条融合航迹。
#[derive(Clone, Debug, PartialEq)]
pub struct FusedTrack {
    /// 全局融合 ID。
    pub id: FusedId,
    /// 当前融合状态。
    pub state: FusionState,
    /// 状态历史，按时间递增。
    pub history: Vec<FusionState>,
    /// 成员航迹。
    pub members: Vec<Membership>,
    /// 覆盖的源。
    pub sources: SourceSet,
    /// 锚点源。
    pub anchor: SourceId,
    /// 置信度，取成员最小 q。
    pub confidence: f64,
    /// 发布状态。
    pub status: FusedStatus,
    /// 版本，每次融合/拆分递增。
    pub version: u64,
}

impl FusedTrack {
    /// 用锚点摘要初始化融合航迹。
    pub fn from_summary(id: FusedId, summary: &TrackSummary, anchor: SourceId) -> Self {
        let member = Membership {
            fused_id: id,
            source: summary.source,
            track_id: summary.id,
            q: 1.0,
            weight: 1.0,
            status: MembershipStatus::Accepted,
            time: summary.time,
        };
        let mut sources = SourceSet::new();
        sources.insert(summary.source);
        Self {
            id,
            state: summary.state(),
            history: vec![summary.state()],
            members: vec![member],
            sources,
            anchor,
            confidence: 1.0,
            status: FusedStatus::Tentative,
            version: 1,
        }
    }

    /// 是否已经包含某个源。
    pub fn has_source(&self, source: SourceId) -> bool {
        self.sources.contains(&source)
    }

    /// 当前成员最小 q。
    pub fn min_member_q(&self) -> f64 {
        self.members
            .iter()
            .map(|member| member.q)
            .fold(f64::INFINITY, f64::min)
    }

    /// 加入成员并刷新置信度；不在这里做融合数学。
    pub fn push_member(&mut self, member: Membership) {
        self.sources.insert(member.source);
        self.members.push(member);
        self.confidence = self.min_member_q();
        self.version = self.version.wrapping_add(1);
    }

    /// 删除一个成员；返回是否删除。
    pub fn remove_member(&mut self, track_id: TrackId) -> bool {
        let before = self.members.len();
        self.members.retain(|member| member.track_id != track_id);
        let removed = self.members.len() != before;
        if removed {
            self.sources.clear();
            self.sources
                .extend(self.members.iter().map(|member| member.source));
            self.confidence = self.min_member_q();
            self.version = self.version.wrapping_add(1);
        }
        removed
    }

    /// 记录一次融合状态。
    pub fn push_history(&mut self, state: FusionState) {
        self.history.push(state);
        self.history.sort_by(|a, b| {
            a.time
                .partial_cmp(&b.time)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        self.state = state;
        self.version = self.version.wrapping_add(1);
    }

    /// 按置信度刷新发布状态。
    pub fn refresh_status(&mut self, auto: f64, review: f64) {
        self.status = if self.confidence >= auto {
            FusedStatus::Confirmed
        } else if self.confidence >= review {
            FusedStatus::Review
        } else {
            FusedStatus::Tentative
        };
    }
}
