//! 融合状态历史和乱序插入。

use track_core::{FusionState, TrackError};

use crate::FusionEngine;

/// 按时间排序的融合状态历史。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FusionHistory {
    /// 按时间升序保存的融合状态。
    states: Vec<FusionState>,
}

impl FusionHistory {
    /// 创建空历史。
    pub fn new() -> Self {
        Self::default()
    }

    /// 插入一帧；时间相同则保留较新的输入。
    pub fn insert(&mut self, state: FusionState) {
        match self
            .states
            .binary_search_by(|candidate| candidate.time.partial_cmp(&state.time).unwrap())
        {
            Ok(index) => self.states[index] = state,
            Err(index) => self.states.insert(index, state),
        }
    }

    /// 最近一帧。
    pub fn latest(&self) -> Option<&FusionState> {
        self.states.last()
    }

    /// 按时间查找最近的状态。
    pub fn at(&self, time: f64) -> Option<&FusionState> {
        let index = self.states.partition_point(|state| state.time <= time);
        index
            .checked_sub(1)
            .and_then(|index| self.states.get(index))
    }

    /// 所有状态，按时间升序。
    pub fn states(&self) -> &[FusionState] {
        &self.states
    }

    /// 重新按顺序融合全部历史。
    pub fn replay(&self, engine: &FusionEngine) -> Result<Option<FusionState>, TrackError> {
        let Some(first) = self.states.first() else {
            return Ok(None);
        };
        let mut fused = *first;
        for state in self.states.iter().skip(1) {
            fused = engine.fuse(&fused, state)?;
        }
        Ok(Some(fused))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(time: f64) -> FusionState {
        FusionState::new(time, [time, 0.0, 0.0], [0.0; 3])
    }

    #[test]
    fn out_of_order_inserts_are_sorted() {
        let mut history = FusionHistory::new();
        history.insert(state(2.0));
        history.insert(state(1.0));
        history.insert(state(3.0));
        assert_eq!(history.states()[0].time, 1.0);
        assert_eq!(history.states()[2].time, 3.0);
        assert_eq!(history.latest().unwrap().time, 3.0);
    }

    #[test]
    fn replay_returns_latest_fused_state() {
        let mut history = FusionHistory::new();
        history.insert(state(1.0));
        history.insert(state(2.0));
        let fused = history.replay(&FusionEngine::default()).unwrap().unwrap();
        assert!(fused.time >= 2.0);
    }
}
