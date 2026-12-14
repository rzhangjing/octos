//! AF-LAM 航迹关联：摘要、网格、门限、特征、分配、审计和总流程。

pub mod assignment;
pub mod audit;
pub mod features;
pub mod gate;
pub mod grid;
pub mod model;
pub mod online;
pub mod pipeline;
pub mod preprocess;
pub mod scorer;
pub mod summary;

pub use assignment::{AssignmentMatch, assign};
pub use audit::{
    AuditReport, LamSAuditor, merge_duplicate_fused, refresh_statuses, split_weak_members,
    summary_of,
};
pub use features::extract_pair_features;
pub use gate::{PairGate, gate_states, gate_summaries};
pub use grid::{GridCell, GridEntry, SpatialGrid};
pub use model::{
    Activation, Calibrator, DenseLayer, GbdtModel, GbdtScorer, GbdtTree, MlpModel, MlpScorer,
    TreeNode,
};
pub use online::OnlineAfLam;
pub use pipeline::AfLamEngine;
pub use preprocess::{dedup_source_indices, dedup_source_summaries};
pub use scorer::{GeometryScorer, LinearScorer, sigmoid};
pub use summary::{keyframe_hausdorff, summarize_track, summarize_tracks};
