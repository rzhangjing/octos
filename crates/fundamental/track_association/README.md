# track_association

AF-LAM 的关联、审计和总流程。

- `summarize_track`：500 点 → 摘要/关键帧
- `SpatialGrid`：3D 空间 + 时间桶候选索引
- `gate_states` / `gate_summaries`：CI 马氏门限与物理门限
- `extract_pair_features`：成对特征
- `GeometryScorer` / `LinearScorer`：可替换边打分
- `assign`：稀疏二部图一对一分配
- `AfLamEngine`：锚点源初始化 → 逐源分配/融合 → 审计
- `split_weak_members` / `merge_duplicate_fused`：融合后校验

依赖 `track_core` 与 `track_fusion`。数据存取由应用层通过 `data_access`
适配，不在本包内直接访问数据库。

```rust
use track_association::AfLamEngine;
use track_core::{AfLamConfig, Track};

let engine = AfLamEngine::geometry(AfLamConfig::default()).unwrap();
let _ = engine;
```
