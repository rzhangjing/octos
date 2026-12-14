//! 航迹融合：CI、BSC、历史、乱序和置信度。

mod ci;
mod confidence;
mod history;

pub use ci::{FusionEngine, multiply, transpose};
pub use confidence::{cluster_confidence, geometric_mean_q, refresh_confidence};
pub use history::FusionHistory;
