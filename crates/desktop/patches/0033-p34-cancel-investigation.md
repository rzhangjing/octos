# 0033：P3.4 —— 取消（部分成功）+ provider 注入改造

## 改动

| 文件 | 改动 |
| --- | --- |
| `octos_bridge/src/octos_bridge.rs` | `start_bridge` 拆出 `start_bridge_with_provider(provider, model, models)`（可注入 provider，测试用）；prompt 循环移入 `tokio::spawn`，运行表 `running: HashMap<session, (loop AbortHandle, octos AbortHandle)>`；新增 `on_receive_notification(CancelNotification)` → 同时 abort 两侧；被 abort 时回 `PromptResponse { stop_reason: Cancelled }` |
| `octos_bridge/src/provider.rs` | `StubProvider::with_delay(...)`（测试取消/超时用） |

## 验证结果（重要，含失败结论）

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 7 passed / 0.16s（无回归） |
| `cargo build --bin ewfuse` | ✅ 49.04s |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |
| **取消行为测试** | ❌ **失败**：`should_cancel_running_prompt` 在 5.19s 结束、`stop_reason = EndTurn` |

失败现象说明：`CancelNotification` 在 prompt 请求处理期间**没有被派发**——ACP 5.4 的连接循环把通知排在当前请求之后，
所以"请求进行中取消"这条路在这个客户端/服务端组合上不生效。代码已按正确结构写好（abort 两侧 + Cancelled 状态），
但**不能声称取消可用**；测试已从套件移除，结论记录在此。

## 取消要真正可用，可能的落法

1. 让 prompt handler 立刻返回、把结果通过 `session/update` 推完后再结束——不符合 ACP `session/prompt` 语义；
2. 在 ACP 客户端侧（zed）用连接级的 cancel 请求（`$/cancel_request`），而不是 notification；
3. 检查 5.4 SDK 是否支持并发 dispatch（`Builder::with_concurrent_dispatch` 之类）——待查。

下一轮先查 3（成本最低），不行就改用 2 的客户端路径（需要 zed 侧触发，改动在 `acp_thread`）。

## 其他

- `StubProvider::with_delay` 保留：后续做超时/取消测试还用得上。
- `start_bridge_with_provider` 让测试可以注入任意 provider，后续工具卡片真实断言也用它。
