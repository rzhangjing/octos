# 0025：P2（第一部分）—— `AcpConnection::in_process` + 字节流传输验证

## 1. zed 侧新增构造入口

`crates/desktop/crates/agent_servers/src/acp/v1.rs`（+184 行，additive，不改任何现有调用点）：

```rust
pub async fn in_process(
    agent_id: AgentId,
    project: Entity<Project>,
    transport: impl agent_client_protocol::ConnectTo<Client> + 'static,
    agent_server_store: WeakEntity<AgentServerStore>,
    default_mode: Option<acp_v2::SessionConfigValueId>,
    default_config_options: HashMap<String, AgentConfigOptionValue>,
    cx: &mut AsyncApp,
) -> Result<Self>
```

与 `stdio()` 的差异：

| 环节 | stdio | in_process |
| --- | --- | --- |
| 传输 | `transport::spawn_stdio` 子进程 + `Lines` | 调用方传入任意 `ConnectTo<Client>`（内存通道 / 字节流） |
| 子进程 | `OwnedChild` | `None` |
| stderr | 子进程 stderr 任务 | `Task::ready(())` |
| 退出状态 | `child.exit_status()` | `futures::future::pending()`（由 transport 关闭驱动 drain） |
| gemini auth 覆盖 | 需要原命令行 | 跳过（直接走 `auth_methods::from_v1`） |

其余（capabilities 协商、会话列表、默认 model/config、settings 订阅、`refresh_auth_status`）与 `stdio` 完全一致。

## 2. octos 侧：传输泛化 + 字节流入口

`crates/octos-acp-ipc`：

| 改动 | 说明 |
| --- | --- |
| `serve_echo(transport: impl ConnectTo<Agent>)` | 不再绑定 `Channel` |
| `roundtrip_echo(transport: impl ConnectTo<Client>)` | 同上 |
| `serve_echo_bytes<W, R>(outgoing, incoming)` | 新增：用 `tokio-util::compat` 把 tokio 字节流适配成 `futures_io`，再交给 `ByteStreams` |
| 依赖 | + `tokio-util = { version = "0.7", features = ["compat"] }` |

## 3. 验证（两个测试都通过）

```
running 2 tests
test tests::should_roundtrip_over_in_process_channel ... ok
test tests::should_roundtrip_over_byte_streams ... ok
test result: ok. 2 passed; 0 failed; finished in 2.04s
```

- `channel`：`Channel::duplex()`（同 crate 版本，最省事）；
- `byte_streams`：`tokio::io::duplex(64 KiB)` + `tokio::io::split` → **这正是跨 crate 版本互通的通道**：
  zed 侧（ACP 5.4）与 octos 侧（ACP 1.2）唯一能共享的就是字节流。

## 4. 校验

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos-acp-ipc --offline` | ✅ 2 passed / 2.04s |
| `cargo check --bin ewfuse --offline` | ✅（agent_servers 改动后仍编译） |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 **58** / 漂移 0（新增登记 `crates/agent_servers/src/acp/v1.rs`） |
| `check-octos-untouched` | ✅ OK |

## 5. 下一步（P2 第二部分）

1. 新建 `crates/desktop/crates/octos_bridge`：
   - `OctosRuntime`：专用线程 + tokio runtime（8 MiB 栈）；
   - 用 `tokio::io::duplex` 建字节通道，octos 侧跑 `octos_acp_ipc::serve_echo_bytes`（后续换成真 Agent）；
   - 宿主侧返回 `agent_client_protocol(5.4)::ByteStreams`；
2. 用 `AcpConnection::in_process(...)` 消费该传输，**验证 5.4 客户端 ↔ 1.2 服务端的 wire 兼容**
   （这是 P2 的第二个关键断言，未验证前不能认为桥接成立）；
3. 兼容后注册内置 `AgentServer`（面板里出现 "octos"）。

## 6. 已知风险

- 若 wire 不兼容（字段/方法差异），需在桥接层做版本适配：优先尝试把 octos 侧 ACP 依赖升到 5.x
  （octos `acp.rs` 的 API 面较小，改动可控），而不是在 zed 侧降级。
