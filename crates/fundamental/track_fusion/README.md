# track_fusion

航迹融合数学与状态历史。

- `FusionEngine::fuse`：CI 融合
- `FusionEngine::fuse_bsc`：已知互协方差的 BSC 融合
- `FusionHistory`：按时间排序的历史与乱序插入
- `cluster_confidence`：成员最小 q
- `refresh_confidence`：刷新融合航迹置信度

只依赖 `track_core`，不依赖关联、网格或模型。

```rust
use track_fusion::FusionEngine;

let engine = FusionEngine::default();
let _ = engine;
```
