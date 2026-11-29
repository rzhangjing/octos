# 0024：S2 —— 进程内 ACP 传输验证 + `octos-acp-ipc` 骨架（P1 起点）

## 结论：✅ 进程内 ACP 可行

`agent_client_protocol 1.2.0` 自带 `Channel::duplex()`，两端在同一进程里分别以 **Agent** 与 **Client**
角色 `connect_to`，可以完成完整往返（initialize → session/new → prompt → 收到流式通知）。**不需要子进程。**

实测（`cargo test -p octos-acp-ipc --offline`）：

```
running 1 test
test tests::should_roundtrip_over_in_process_channel ... ok
test result: ok. 1 passed; 0 failed; ... finished in 2.03s
```

带 `--nocapture` 时可见四步全部走通：

```
[s2] client: initialized connection
[s2] client: initialize ok
[s2] client: new_session ok
[s2] client: prompt ok
[s2] client: connect_with finished
```

## 新增：`crates/octos-acp-ipc`（octos workspace 成员，41 members）

| 内容 | 说明 |
| --- | --- |
| `serve_echo(channel)` | 最小 ACP agent（initialize / session-new / prompt → 回 `pong`），验证传输层；P1 会把这里替换成真正的 octos `AgentFactory` |
| `roundtrip_echo(channel)` | 客户端侧往返封装（initialize → session/new → prompt，收集通知） |
| `#[tokio::test]` | 内存通道往返断言（2 秒完成） |

依赖：`agent-client-protocol = "1.2"`、`tokio`（workspace）。**离线可构建**（crates.io 缓存已就绪）。

## 过程中排除的两个坑

| 坑 | 现象 | 处理 |
| --- | --- | --- |
| 在 ewfuse 里加 `acp12`（1.2.0 重命名依赖） | Cargo 尝试联网拉取，持续 `spurious network error` | 放弃在 ewfuse 侧做 S2 原型；改在 octos 侧（同版本、缓存可用）验证 |
| 测试结束不退出 | 服务端 future 一直等通道，`server.await` 挂住 | 用 `tokio::time::timeout(2s, server)` 收尾 |

## 校验

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos-acp-ipc --offline` | ✅ 1 passed, 2.03s |
| `cargo build --bin ewfuse --offline` | ✅ 24s，exe 600.4 MB（S1 后体积不变） |
| `cargo check --bin ewfuse --offline` | ✅（已回退 S2 临时依赖） |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 57 / 漂移 0 |
| `check-octos-untouched` | ✅ OK（白名单新增：`crates/octos-acp-ipc/`、根 `Cargo.lock`） |
| octos members | 40 → **41** |

## 对 P1 的意义

- `serve_echo` 的位置就是 P1 里 `serve(transport, factory)` 的位置：把 echo 换成 **真正的 octos AgentFactory**
  （复用 `octos-cli/src/commands/acp.rs` 里的 `AgentFactory` 构建逻辑）即可；
- zed 侧（P2）只需给 `AcpConnection` 加一个 `in_process(transport)` 构造，客户端逻辑完全复用；
- 版本注意：zed 用 `agent-client-protocol =5.4.0`，octos 用 `1.2.0`。S2 证明 1.2.0 端的传输可用；
  P2 需要用 zed 的 5.4.0 客户端连 1.2.0 服务端，属于**跨版本 wire 兼容**验证（下一轮 P2 首件事）。
