//! 航迹关联与融合共享的领域模型、配置和基础数学。

mod config;
mod error;
mod features;
mod fused;
mod ids;
pub mod math;
mod output;
mod source;
mod track;
mod traits;

pub use config::AfLamConfig;
pub use error::TrackError;
pub use features::PairFeatures;
pub use fused::{FusedTrack, Membership};
pub use ids::{FusedId, FusedStatus, MembershipStatus, SourceId, TrackId};
pub use math::{Covariance3, Vector3};
pub use output::{AfLamOutput, PipelineStats};
pub use source::{SourceProfile, SourceSet};
pub use track::{FusionState, Track, TrackPoint, TrackSummary};
pub use traits::PairScorer;
