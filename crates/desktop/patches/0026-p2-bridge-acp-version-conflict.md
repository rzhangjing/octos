# 0026：P2（第二部分）—— `octos_bridge` 与 ACP 版本冲突的处置

## 关键发现：ACP 1.2 与 5.4 不能共存于同一构建图

原计划是"octos 侧 ACP 1.2 服务端 + zed 侧 ACP 5.4 客户端，经字节流互通"。实测 cargo 直接拒绝：

```
error: failed to select a version for `agent-client-protocol-schema`.
  ... required by package `agent-client-protocol v1.2.0`   → schema = "=1.4.0"
  ... previously selected package `agent-client-protocol-schema v1.19.0`  (zed 的 ACP 5.4.0 需要)
  versions that meet the requirements `=1.4.0` are: 1.4.0
```

两个 ACP 版本的 schema 依赖是同一 semver 大版本（1.x），cargo 会统一到同一个版本，而 1.2.0 用了
**精确 pin `=1.4.0`** → 无解。**"跨版本 ACP 桥接"这条路走不通**。

## 处置：桥接层自带 ACP 服务端（5.4），octos 走原生 API

新 crate `crates/desktop/crates/octos_bridge`（port workspace 成员）：

| 组件 | 说明 |
| --- | --- |
| `HostTransport` | zed 侧可用的传输（`ByteStreams<Compat<WriteHalf<DuplexStream>>, Compat<ReadHalf<DuplexStream>>>`） |
| `OctosBridge` | 持有 octos 运行时线程（`std::thread` + tokio runtime，8 MiB 栈）；`Drop` 时等待退出 |
| `start_echo_bridge()` | 建 `tokio::io::duplex(256 KiB)`，octos 线程里跑 ACP **服务端（5.4）**，返回宿主侧传输 |
| `serve_echo(transport)` | 最小 ACP 服务端（initialize / session-new / prompt → `pong`），P2.5 换成调用 `octos_agent::Agent::run_task` |

这样依赖图里**只有一套 ACP（5.4）**；octos 的 `octos-acp-ipc`（1.2）继续留在 octos workspace 里
作为独立验证（S2 证据），但**不参与 ewfuse 二进制**。

## 验证

```
cargo test -p octos_bridge --offline
test tests::should_roundtrip_over_bridge_transport ... ok
test result: ok. 1 passed; finished in 0.04s
```

即：ACP 5.4 客户端 ↔ 桥接层 5.4 服务端，经**字节流**（`tokio::io::duplex`）在 40 ms 内完成
initialize → session/new → prompt → 收到 `pong`。这与 zed `AcpConnection::in_process` 将要走的路径完全一致。

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 1 passed / 0.04s |
| `cargo check --bin ewfuse` | ✅ |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 58 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 对后续阶段的影响

1. **P2.5（provider 适配）与"真 Agent"合并**：桥接层服务端要自己把 octos 的 `ProgressEvent`
   映射成 ACP `SessionUpdate`（约 300–450 行），并在 `prompt` 里调 `Agent::run_task`。
   K2（ewfuse 设置 → octos `LlmProvider`）是在**同一个文件**里注入 provider，天然合一。
2. **octos 侧无需任何 ACP 改动**：不需要把 `octos-acp-ipc` 接进 ewfuse；它只保留作 S2 验证与未来独立使用。
3. `AcpConnection::in_process` 已就绪（0025），P3 只需在 `Project` 上下文里创建它并注册内置 AgentServer。

## 已知风险

- 桥接层要自己实现 ACP 服务端语义（initialize 能力声明、session/new 的参数、prompt 的流式与取消）。
  zed 的 ACP 客户端对 `agent_capabilities` 敏感（例如 `session.delete`、`mcp` 能力），
  需要按 zed 期望声明最小能力集；P3 联调时逐项补齐。
