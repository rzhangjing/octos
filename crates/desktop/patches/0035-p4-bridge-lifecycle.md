# 0035：P4 —— 桥生命周期受管（去掉 `mem::forget`）

## 问题

`AcpConnection` 不持有额外数据，桥线程无处挂靠，上一版用 `std::mem::forget(bridge)`：
**每次重新连接 octos agent 都会泄漏一个 OS 线程 + 一个 tokio runtime**，长时间使用会累积。

## 修复

`octos_bridge` 增加进程级注册表：

```rust
static BRIDGES: Mutex<Option<HashMap<String, OctosBridge>>> = Mutex::new(None);

pub fn keep_alive(agent_id: impl Into<String>, bridge: OctosBridge) {
    let mut guard = BRIDGES.lock().expect("bridge registry");
    guard.get_or_insert_with(HashMap::new).insert(agent_id.into(), bridge);
}
```

- `agent_servers/src/custom.rs` 改为 `octos_bridge::keep_alive(agent_id.0.clone(), bridge)`；
- 同一 agent 重连时，旧桥被 `insert` 覆盖 → `Drop` → `join(500ms)` → 线程与 runtime 回收；
- 进程退出时注册表 drop，所有桥整齐回收。

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 8 passed / 0.43s（含取消测试） |
| `cargo check -p agent_servers` | ✅ |
| `cargo build --bin ewfuse` | ✅ 47.53s |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 仍然存在的边界

| 项 | 说明 |
| --- | --- |
| 桥与连接 1:1 | 同一个 agent 的**并行**多个连接会共享最后一个桥（覆盖导致前一个被回收）；当前面板每 agent 一个连接，暂不触发 |
| 断线重连 | 桥线程随传输关闭退出；重连会新建桥并覆盖旧条目 → 已覆盖 |
| 错误提示 | octos 任务失败只 `log::warn`，面板侧看到的是空回复；P4 后续把错误转成 ACP 通知/错误响应 |
