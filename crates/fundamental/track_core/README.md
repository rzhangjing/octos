# track_core

航迹关联与融合的共享领域模型。

- `Track` / `TrackSummary`：局部航迹与固定维摘要
- `FusedTrack` / `Membership`：融合航迹与成员关系
- `SourceProfile`：源可信度画像
- `AfLamConfig`：阈值、网格、窗口和融合参数
- `Covariance3`、马氏距离、航向差等基础数学
- `PairScorer`：可替换的候选边打分器

不包含具体关联、融合或流程编排。

```rust
use track_core::{AfLamConfig, Track};

let config = AfLamConfig::default();
config.validate().unwrap();
```
