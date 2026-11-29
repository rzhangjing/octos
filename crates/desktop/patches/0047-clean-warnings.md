# 0047：清理编译警告

目标：`cargo build` 零 warning（本次输出里列出的全部类别）。

## 1. Cargo 清单警告

| 警告 | 原因 | 处理 |
| --- | --- | --- |
| `patch livekit ... was not used in the crate graph` | 合并后依赖图里只有 `livekit-protocol`/`livekit-runtime`，没有名为 `livekit` 的包 | 删除根 `[patch.crates-io]` 的 `livekit` 条目 |
| `profile package spec gpui_macros ... did not match` | 上游包名是 `gpui-pre-macros` | `gpui_macros` → `gpui-pre-macros` |
| `profile package spec derive_refineable ... did not match` | 包名是 `gpui-pre-derive-refineable` | 改名 |
| `profile package spec refineable ... did not match` | 包名是 `gpui-pre-refineable` | 改名 |

## 2. 代码警告

| 位置 | 警告 | 处理 |
| --- | --- | --- |
| `octos_bridge` | `cancelled` 先赋值后覆盖、首值未读 | 改为 `let cancelled = loop { ... break match result { ... } }`，只在 break 时确定 |
| `ewfuse_hmi` | 未使用 `Action` | 从 `gpui::` 导入中移除 |
| `onboarding/onboarding.rs` | 未使用 `Vector`、`VectorName` | 移除导入 |
| `onboarding/basics_page.rs` | `user_store` 未使用 | 参数改为 `_user_store` |
| 同上 | `render_registry_agent_button` / `render_zed_agent_button` / `render_ai_section` 未使用 | 加 `#[allow(dead_code)]`（Agent Setup 卡片当前未挂载，保留代码便于恢复） |
| `file_finder` | `Match::Channel` 变体从未构造 | 变体加 `#[allow(dead_code)]`（云通道搜索停用，保留匹配分支完整性） |
| `ewfuse/src/main.rs` | 未使用导入 `future::self`、`FIRST_OPEN`、`maybe`、`NotifyResultExt` | 移除 |
| 同上 | `kvp` 未使用 | 删除该行 |
| 同上 | `task` 赋值后从未读取（`cx.spawn` 的 Task 被立即 drop，会取消后台打开动作） | 改为 `cx.spawn(...).detach_and_log_err(cx)`，行为与其它分支一致 |
| 同上 | `maybe_debug_surface` 的 `cx` 与外层闭包的 `cx` 未使用 | 改为 `_cx` |

## 3. 附带修复

`crates/desktop/scripts/expected-changes.txt` 的注释头曾被写成一行（首个条目 `../ewfuse/Cargo.toml` 粘在注释里），
导致 `vendor-zed -Check` 误报 `UNEXPECTED ../ewfuse/Cargo.toml`。已重建为 ASCII 注释头 + 逐条路径（共 299 条）。

## 4. 验证

| 检查 | 结果 |
| --- | --- |
| `cargo build` | ✅ exit 0，**0 warnings** |
| `cargo test -p octos_bridge` | ✅ 11 passed |
| 启动冒烟（debug 包） | ✅ `empty project`，277 MB RSS |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 276 / 未登记 0 / 上游漂移 0 |
| `Cargo.lock` | 随 patch 删除更新（已提交） |
