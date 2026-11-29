# 0034：P3.4 —— 取消真正可用（延迟响应修复）

## 上一轮为什么失败

`session/prompt` 处理器**在 handler 内 await 整轮任务**，导致 ACP 5.4 的 dispatch 循环被占住，
`session/cancel` 通知只能排队到 turn 结束才被处理 —— 所以"取消"永远姗姗来迟。

## 修复：延迟响应（deferred response）

```rust
.on_receive_request(async move |request: PromptRequest, responder, cx| {
    let mut run = spawn_run(...);
    let octos_abort = run.task.abort_handle();

    let handle = tokio::spawn(async move {
        // ... 事件循环：StreamChunk / ReasoningChunk / ToolCall ...
        let cancelled = /* run.task 被 abort 则为 true */;
        // 关键：responder 活到 turn 结束才 respond
        let _ = responder.respond(PromptResponse::new(if cancelled {
            StopReason::Cancelled
        } else {
            StopReason::EndTurn
        }));
        Ok::<(), Error>(())
    });

    running.insert(session_key, octos_abort);   // 运行表只存 octos 的 AbortHandle
    tokio::spawn(async move { let _ = handle.await; running.remove(&key); });

    Ok(())   // ← handler 立刻返回，dispatch 循环腾出来处理 cancel 通知
})
.on_receive_notification(async move |note: CancelNotification, _cx| {
    if let Some(octos) = running.remove(&note.session_id.0.to_string()) {
        octos.abort();   // 只 abort octos 任务；事件循环看到 JoinError::cancelled 后回 Cancelled
    }
    Ok(())
}, on_receive_notification!())
```

要点：
1. `Responder` 被 move 进后台任务，**不在 handler 里 respond**；
2. handler 立即 `Ok(())`，dispatch 循环恢复，cancel 通知能被处理；
3. cancel 只 abort octos 任务，事件循环自然结束并回 `stop_reason = Cancelled`。

## 验证（新增确定性测试）

```
cargo test -p octos_bridge --offline
test tests::should_cancel_running_prompt ... ok
test result: ok. 8 passed; 0 failed; finished in 0.43s
```

测试：`StubProvider` 延迟 **5 秒**；客户端在 300ms 后发 `CancelNotification`；
断言 `stop_reason == Cancelled` 且整体耗时 `< 4s`（实际 0.43s 内完成全部 8 个测试）。

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ **8 passed / 0.43s**（含取消） |
| `cargo build --bin ewfuse` | ✅ 48.61s |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 剩余

| 项 | 状态 |
| --- | --- |
| 工具卡片真实断言 | ⬜ 需要一个返回 `tool_calls` 的 stub + 注册一个玩具工具 |
| `session/set_config_option` | ⬜ 面板切模型需重建 provider |
| 审批 | ⬜ 需先启用工具 |
