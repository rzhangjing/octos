# 0028：P2.5（第二部分）—— 桥接层跑通 octos Agent（端到端，无 UI）

## 新增

`crates/desktop/crates/octos_bridge/src/agent_session.rs`（~120 行）：

| 类型/函数 | 说明 |
| --- | --- |
| `ChannelReporter` | 实现 octos 的 `ProgressReporter`，把 `ProgressEvent` 转发到 tokio channel |
| `spawn_run(provider, prompt, workdir) -> AgentRun` | 在 octos 运行时上 `Agent::new(...).with_reporter(...)` + `run_task(TaskKind::Code{instruction})` |
| `AgentRun { task, events }` | 任务句柄 + 事件流；调用方 `select!` 两者 |

`octos_bridge.rs` 重写为真实会话服务端：

- `start_bridge(ProviderSpec)`：按 K2 构造 provider → 起 octos 线程 → 建字节流 → 返回宿主侧传输；
- `serve(transport, provider)`：
  - `initialize` → 声明最小能力集；
  - `session/new` → 生成 session id、记录 cwd；
  - `session/prompt` → 取 cwd、拼 prompt 文本、`spawn_run`，然后 `select!`：
    - `StreamChunk` → `AgentMessageChunk`
    - `ReasoningChunk` → `AgentThoughtChunk`
    - 任务结束 → 若没有流式增量，则用 `TaskResult.output` 兜底发一条；
    - 最后回 `PromptResponse(EndTurn)`。

## 验证（端到端，无网络）

```
cargo test -p octos_bridge --offline
test tests::should_run_octos_agent_over_acp ... ok
test agent_session::tests::should_run_agent_with_stub_provider ... ok
test provider::tests::* ... ok (4)
test result: ok. 6 passed; 0 failed; finished in 0.17s
```

`should_run_octos_agent_over_acp` 的链路：

```
ACP 5.4 客户端 → initialize → session/new → prompt("hello octos")
   → 桥接层 spawn_run → octos Agent(StubProvider) 跑完一轮
   → 收到 AgentMessageChunk（非空）→ PromptResponse(EndTurn)
```

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 6 passed / 0.17s |
| `cargo check --bin ewfuse` | ✅ |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 58 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 尚未覆盖（P3 补齐）

| 项 | 现状 | 计划 |
| --- | --- | --- |
| 工具卡片 | `ToolStarted/ToolProgress/ToolCompleted` 目前被忽略 | 映射成 ACP `ToolCall` / `ToolCallUpdate` |
| 审批 | octos `request_permission` 尚未桥接 | 面板审批卡片 → ACP 回传 |
| 取消 | 未处理 `session/cancel` | 接 octos `turn_cancel_token` |
| 模型清单 | 未上报 `session config options` | 由 K2 的 `ProviderSpec.model`/available_models 生成 |
| 多会话隔离 | session 表只有 cwd | 每会话一个 Agent 实例 |

## 下一步（P3）

1. 在 ewfuse 里读 `LanguageModelSettings` + `CredentialsProvider` → `ProviderSpec`；
2. `start_bridge(spec)` 拿到 `HostTransport`，用 `AcpConnection::in_process(...)` 建连接；
3. 注册内置 `AgentServer`（面板出现 "octos"），默认选中；
4. 冒烟：启动 → 面板 → 一轮对话（StubProvider 或真实 key）。
