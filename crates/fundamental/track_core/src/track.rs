//! 原始航迹、状态和固定维摘要。

use crate::{SourceId, TrackError, TrackId, Vector3};

/// 一个带时间戳的三维状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FusionState {
    /// 时间，秒。
    pub time: f64,
    /// 位置，米。
    pub position: Vector3,
    /// 速度，米/秒。
    pub velocity: Vector3,
}

impl FusionState {
    /// 创建状态。
    pub fn new(time: f64, position: Vector3, velocity: Vector3) -> Self {
        Self {
            time,
            position,
            velocity,
        }
    }

    /// 位置差。
    pub fn position_delta(&self, other: &Self) -> Vector3 {
        [
            self.position[0] - other.position[0],
            self.position[1] - other.position[1],
            self.position[2] - other.position[2],
        ]
    }

    /// 速度差。
    pub fn velocity_delta(&self, other: &Self) -> Vector3 {
        [
            self.velocity[0] - other.velocity[0],
            self.velocity[1] - other.velocity[1],
            self.velocity[2] - other.velocity[2],
        ]
    }
}

/// 航迹的单个观测点，只包含时间和位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackPoint {
    /// 时间，秒。
    pub time: f64,
    /// 位置，米。
    pub position: Vector3,
}

impl TrackPoint {
    /// 创建观测点。
    pub fn new(time: f64, position: Vector3) -> Self {
        Self { time, position }
    }
}

/// 一个源输出的一条局部航迹。
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// 源内航迹 ID。
    pub id: TrackId,
    /// 来源源。
    pub source: SourceId,
    /// 按时间排列的观测点。
    pub points: Vec<TrackPoint>,
}

impl Track {
    /// 创建航迹。
    pub fn new(id: TrackId, source: SourceId, points: Vec<TrackPoint>) -> Self {
        Self { id, source, points }
    }

    /// 时间范围。
    pub fn time_range(&self) -> Option<(f64, f64)> {
        let first = self.points.first()?.time;
        let last = self.points.last()?.time;
        Some((first.min(last), first.max(last)))
    }

    /// 基本合法性检查。
    pub fn validate(&self) -> Result<(), TrackError> {
        if self.points.is_empty() {
            return Err(TrackError::EmptyTrack);
        }
        Ok(())
    }
}

/// 一条航迹的固定维摘要。
#[derive(Clone, Debug, PartialEq)]
pub struct TrackSummary {
    /// 源内航迹 ID。
    pub id: TrackId,
    /// 来源源。
    pub source: SourceId,
    /// 摘要时间。
    pub time: f64,
    /// 摘要位置。
    pub position: Vector3,
    /// 摘要速度。
    pub velocity: Vector3,
    /// 关键帧，用于形状比较。
    pub keyframes: Vec<FusionState>,
    /// 原始点数。
    pub point_count: usize,
}

impl TrackSummary {
    /// 摘要对应的状态。
    pub fn state(&self) -> FusionState {
        FusionState::new(self.time, self.position, self.velocity)
    }

    /// 时间范围。
    pub fn time_range(&self) -> (f64, f64) {
        self.keyframes
            .first()
            .zip(self.keyframes.last())
            .map(|(a, b)| (a.time.min(b.time), a.time.max(b.time)))
            .unwrap_or((self.time, self.time))
    }
}
