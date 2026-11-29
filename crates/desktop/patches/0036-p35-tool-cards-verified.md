# 0036：P3.5 —— 工具卡片真实断言（octos 工具调用 → ACP ToolCall）

## 改动

| 文件 | 改动 |
| --- | --- |
| `octos_bridge/src/agent_session.rs` | `spawn_run_with_tools(provider, prompt, cwd, tools)`（可注入工具注册表）；新增测试玩具工具 `EchoTool`（`#[async_trait]` 实现 `octos_agent::tools::Tool`） |
| `octos_bridge/src/provider.rs` | 新增 `ToolCallingStubProvider`：第一次 `chat` 返回 `echo` 工具调用，第二次返回 `done` |
| `octos_bridge/src/octos_bridge.rs` | 新增 `start_bridge_with_provider_and_tools(provider, model, models, tools_factory)`；`serve` 增加 `tools_factory` 参数；prompt 用 `spawn_run_with_tools` |

## 验证（真实断言，不再是"编译级"）

```
cargo test -p octos_bridge --offline
test tests::should_emit_tool_cards_for_octos_tools ... ok
test result: ok. 9 passed; 0 failed; finished in 0.43s
```

测试流程：

```
客户端 prompt("use the tool")
  → ToolCallingStubProvider 返回 tool_calls:[{ id:"call-1", name:"echo", args:{"text":"hi"} }]
  → octos agent 执行 EchoTool（注册表里注入了它）
  → 桥接层发 SessionUpdate::ToolCall(call-1)
  → 工具完成 → SessionUpdate::ToolCallUpdate(status=Completed)
  → 断言 calls == ["call-1"] 且 statuses 含 "Completed"
```

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ **9 passed / 0.43s** |
| `cargo build --bin ewfuse` | ✅ 57.34s |
| 启动冒烟 | ✅ `empty project`，233 MB RSS |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 意义

工具卡片这条链路现在有**端到端测试**：octos 的 `ToolStarted/ToolCompleted` 确实能被 zed 侧客户端
以标准 `ToolCall` / `ToolCallUpdate` 收到 —— 面板渲染不再依赖"应该可以"。

## 剩余

| 项 | 状态 |
| --- | --- |
| `session/set_config_option` | ⬜ 切模型重建 provider |
| 审批 | ⬜ 需启用工具 + 权限桥接 |
| 错误可见化 | ⬜ `run_task` 失败仅日志 |
