//! 固定滞后在线窗口。
//!
//! 观测可以先于或晚于当前水位到达；只有航迹结束时间不晚于
//! `watermark - lag` 的批次才会被提交。这样允许有限乱序，又不会无限
//! 等待迟到数据。

use track_core::{AfLamOutput, SourceProfile, Track, TrackError};

use crate::pipeline::AfLamEngine;

/// 固定滞后在线缓存。
pub struct OnlineAfLam {
    lag_s: f64,
    buffer: Vec<Track>,
    last_watermark: Option<f64>,
}

impl OnlineAfLam {
    /// 创建固定滞后缓存。
    pub fn new(lag_s: f64) -> Result<Self, TrackError> {
        if !lag_s.is_finite() || lag_s < 0.0 {
            return Err(TrackError::InvalidConfig(
                "online lag must be finite and non-negative".into(),
            ));
        }
        Ok(Self {
            lag_s,
            buffer: Vec::new(),
            last_watermark: None,
        })
    }

    /// 加入一条航迹；允许乱序到达。
    pub fn push(&mut self, track: Track) {
        self.buffer.push(track);
    }

    /// 当前缓存数量。
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// 推进水位并处理已完成的窗口。
    pub fn advance(
        &mut self,
        engine: &AfLamEngine,
        watermark: f64,
        sources: &[SourceProfile],
    ) -> Result<Option<AfLamOutput>, TrackError> {
        if !watermark.is_finite() {
            return Err(TrackError::InvalidConfig("watermark must be finite".into()));
        }
        if let Some(previous) = self.last_watermark
            && watermark < previous
        {
            return Err(TrackError::InvalidConfig(
                "watermark must not move backwards".into(),
            ));
        }
        self.last_watermark = Some(watermark);
        let cutoff = watermark - self.lag_s;
        let mut ready = Vec::new();
        let mut retained = Vec::new();
        for track in self.buffer.drain(..) {
            let end = track
                .time_range()
                .map(|(_, end)| end)
                .unwrap_or(f64::INFINITY);
            if end <= cutoff {
                ready.push(track);
            } else {
                retained.push(track);
            }
        }
        self.buffer = retained;
        if ready.is_empty() {
            return Ok(None);
        }
        engine.run(&ready, sources).map(Some)
    }

    /// 强制处理缓存中的全部航迹。
    pub fn flush(
        &mut self,
        engine: &AfLamEngine,
        sources: &[SourceProfile],
    ) -> Result<Option<AfLamOutput>, TrackError> {
        if self.buffer.is_empty() {
            return Ok(None);
        }
        let ready = std::mem::take(&mut self.buffer);
        engine.run(&ready, sources).map(Some)
    }

    /// 当前滞后。
    pub fn lag_s(&self) -> f64 {
        self.lag_s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{FusionState, SourceId, TrackId, TrackPoint};

    fn track(source: u32, id: u64, time: f64) -> Track {
        let state = FusionState::new(time, [0.0, 0.0, 0.0], [0.0; 3]);
        Track::new(
            TrackId(id),
            SourceId(source),
            vec![TrackPoint::new(state.time, state.position)],
        )
    }

    #[test]
    fn late_track_waits_for_watermark() {
        let mut online = OnlineAfLam::new(2.0).unwrap();
        online.push(track(1, 1, 10.0));
        let engine = AfLamEngine::geometry(Default::default()).unwrap();
        let output = online
            .advance(&engine, 11.0, &[SourceProfile::new(SourceId(1))])
            .unwrap();
        assert!(output.is_none());
        let output = online
            .advance(&engine, 13.0, &[SourceProfile::new(SourceId(1))])
            .unwrap();
        assert!(output.is_some());
    }

    #[test]
    fn out_of_order_tracks_are_buffered() {
        let mut online = OnlineAfLam::new(5.0).unwrap();
        online.push(track(1, 1, 8.0));
        online.push(track(1, 2, 7.0));
        assert_eq!(online.len(), 2);
    }
}
