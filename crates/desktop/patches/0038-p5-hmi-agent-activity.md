# 0038：P5 —— 显控融合（agent 动态进入 HMI）

## 目标

让显控面板（HMI）不只是"看系统指标"，还能**看到 agent 在做什么** —— 这是"显控 + agent"融合的第一条真实链路。

## 实现

### 1. 桥接层的活动流（`octos_bridge::activity`）

```rust
pub enum AgentActivityKind {
    TurnStarted,
    ToolStarted { name },
    ToolCompleted { name, success },
    Error { message },
    TurnFinished { cancelled },
}

pub fn record(kind: AgentActivityKind);      // 保留最近 64 条
pub fn recent(limit: usize) -> Vec<AgentActivity>;   // 新的在前
```

记录点（`octos_bridge::serve`）：

| 时机 | 事件 |
| --- | --- |
| prompt 开始 | `TurnStarted` |
| `ToolStarted` | `ToolStarted { name }` |
| `ToolCompleted` | `ToolCompleted { name: tool_id, success }` |
| 任务失败 | `Error { message }` |
| turn 结束（含取消） | `TurnFinished { cancelled }` |

### 2. HMI 面板新增"Agent 动态"区块

`ewfuse_hmi` 依赖 `octos_bridge`，`render_agent_activity(cx)` 每帧读取 `activity::recent(6)`，显示：

```
Agent 动态
  2s 前  调用工具 echo
  1s 前  工具 echo 完成
  0s 前  完成
```

（无活动时显示"暂无活动"。）

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo check -p ewfuse_hmi` | ✅ |
| `cargo test -p octos_bridge` | ✅ **11 passed / 0.43s**（新增 `should_keep_recent_activity_newest_first`） |
| `cargo build --bin ewfuse` | ✅ 56.62s |
| 启动冒烟 | ✅ `empty project`，232 MB RSS |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 说明与后续

| 项 | 说明 |
| --- | --- |
| 视觉验证 | 未做截图（需要打开 HMI 窗口并触发一次 agent turn）；当前是"编译 + 单测 + 启动"级 |
| 反向联动（HMI→agent） | 还没做：例如 HMI 上点某条报警→ 让 agent 分析。可作为下一步 |
| 事件范围 | 目前只有 turn/tool/error；还没接 `FileModified`、`TokenUsage` |
