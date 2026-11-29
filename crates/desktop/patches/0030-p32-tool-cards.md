# 0030：P3.2（第一部分）—— 工具卡片：octos 工具事件 → ACP `ToolCall`

## 改动

`crates/desktop/crates/octos_bridge/src/octos_bridge.rs`（`serve` 的 prompt 循环）：

| octos `ProgressEvent` | ACP `SessionUpdate` |
| --- | --- |
| `ToolStarted { name, tool_id, arguments }` | `ToolCall(ToolCall::new(id, name).kind(Execute).status(InProgress).raw_input(arguments))` |
| `ToolProgress { tool_id, message, .. }` | `ToolCallUpdate(id, fields.status(InProgress).content([Text(message)]))` |
| `ToolCompleted { tool_id, success, output_preview, .. }` | `ToolCallUpdate(id, fields.status(Completed/Failed).content([Text(output_preview)]))` |

这样 zed 的会话线程会把 octos 的工具调用渲染成**标准工具卡片**（标题、状态、输入、输出预览），
与内置 agent / 子进程 agent 的表现一致。

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 6 passed / 0.16s（无回归） |
| `cargo check --bin ewfuse` | ✅ |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

> 说明：当前 `StubProvider` 不产生工具调用，所以测试链路只覆盖文本事件；
> 工具映射是**编译级验证 + 按 schema 构造**。下一轮会加一个"返回工具调用"的 Stub，
> 让 `ToolStarted → ToolCall` 走一遍真实断言。

## 仍未做（P3.2 剩余）

| 项 | 说明 |
| --- | --- |
| 取消 | `CancelNotification` 已导入但未接：需要把 prompt 循环放进独立 task 并存 `AbortHandle` |
| 审批 | octos `request_permission` → ACP `RequestPermission`（需先启用工具） |
| 模型清单 | `session config options` 上报可用模型（K2 的 `available_models`） |
