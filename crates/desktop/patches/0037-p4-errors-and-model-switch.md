# 0037：P4 —— 错误可见化 + 会话级模型切换

## 1. 错误可见化

修前：`run_task` 失败只写 `log::warn!`，面板里是**一片空白**（用户以为 agent 没反应）。
修后：失败时向会话发一条 `AgentMessageChunk`：

```
⚠ octos 运行失败：{原因}
```

这样缺 key、网络错误、provider 配置错误都会直接显示在对话里。

**测试**：`FailingStubProvider`（`chat` 直接返回 `eyre::eyre!("boom: no credentials")`）→
客户端断言收到包含 `octos 运行失败` 的消息。

## 2. 会话级模型切换（`session/set_config_option`）

- `serve` 新增 `session_providers: HashMap<session_id, Arc<dyn LlmProvider>>`；
- 新的请求处理器：`SetSessionConfigOptionRequest`：
  - `config_id == "model"` 且值为 `SessionConfigOptionValue::ValueId { value }` →
  - 用会话的 `ProviderSpec` 克隆并改 `model` → `build_provider` 重建 → 写入该会话；
  - 返回 `SetSessionConfigOptionResponse`（新的 model 选项）；
- `prompt` 优先使用会话 provider，缺省回落到桥的默认 provider。

> 这样面板里切换模型后，**下一个 turn** 就会用新模型（不需要重连 agent）。

## 验证

```
cargo test -p octos_bridge --offline
test tests::should_surface_agent_errors_to_client ... ok
test result: ok. 10 passed; 0 failed; finished in 0.43s
```

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ **10 passed / 0.43s** |
| `cargo build --bin ewfuse` | ✅ 49.18s |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 说明与剩余

| 项 | 说明 |
| --- | --- |
| 模型切换测试 | 未写单测：切换后需要一次真实 provider 调用才能验证；当前以编译 + 逻辑接线为准 |
| 切模型后的 ui 反馈 | 返回的 `config_options` 只包含新 model 一项（未回填完整列表）——P5 里改成完整列表 |
| 审批 | 仍未做（需要启用工具 + 权限桥） |
