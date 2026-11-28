# 0008：移除协作 / 多用户栈（已执行）

无法用 diff 表达的改动（删除了 6 个 crate 的整棵目录），因此以变更清单记录。
`scripts/removed-crates.txt` 与 `scripts/expected-changes.txt` 是机器可读版本。

## 删除的 crate（目录已移除，共 6 个）

| crate | 用途 | 为什么能删 |
| --- | --- | --- |
| `collab` | 协作服务端（本地跑 collab server、集成测试） | 运行时不需要；仅测试用 |
| `collab_ui` | 协作面板、联系人、频道 UI | 与 `channel`/`call` 强绑定 |
| `call` | 语音/视频通话（LiveKit） | 纯协作功能 |
| `channel` | 频道（chat channel）模型与存储 | 只服务协作 |
| `livekit_client` / `livekit_api` | LiveKit SDK 封装 | 只服务 `call` |

## 依赖与清单

- 根 `Cargo.toml`：`members` 删 6 项，`[workspace.dependencies]` 删 6 项；
- `crates/zed/Cargo.toml`：删 `call` / `channel` / `collab_ui` 依赖与 `call` 的 dev-dependency，
  `git_ui` 去掉 `features = ["call"]`；
- `crates/title_bar/Cargo.toml`：删 `call` / `channel` / `livekit_client` 依赖与 `call` dev-dependency，
  `test-support` 特性里去掉 `call/test-support`；
- `crates/git_ui/Cargo.toml`：删 `call` 可选依赖与 `call` 特性；
- `crates/file_finder/Cargo.toml`：删 `channel` 依赖。

## 代码改动

| 文件 | 改动 |
| --- | --- |
| `crates/title_bar/src/collab.rs` | **整文件删除**（约 700 行：协作者列表、通话控件、屏幕共享、诊断） |
| `crates/title_bar/src/title_bar.rs` | 删 `pub mod collab;`、`use call::ActiveCall;`、`active_call` 观察与 4 个相关方法、`_diagnostics_subscription` 字段、`render_collaborator_list` / `render_call_controls` 调用；测试里删 `call::init` |
| `crates/file_finder/src/file_finder.rs` | 删 `use channel::ChannelStore;`、`channel_store` 字段与初始化、整段"Add channel matches"（约 60 行）；`Match::Channel` 枚举臂保留（无 crate 依赖，暂不清理） |
| `crates/zed/src/main.rs` | 删 `use collab_ui::channel_view::ChannelView;`、`channel::init` / `call::init` / `collab_ui::init`、整段 `open_channel_notes`/`join_channel` 处理（约 45 行） |
| `crates/zed/src/zed.rs` | 删 `channels_panel` 加载与注册、`collab_panel::ToggleFocus` 的动作注册、测试初始化里的 `channel`/`call`/`collab_ui` |
| `assets/keymaps/default-{windows,linux,macos}.json` | 删除 `CollabPanel` / `ChannelModal` 上下文段与 `collab_panel::*`、`channel_modal::*` 绑定（每个文件 4 段 + 2 行）；**否则启动时 keymap 解析失败并 panic** |

## 验证

- `cargo check -p ewfuse` 通过；`cargo build -p ewfuse` 通过；
- 启动无 panic（此前 `hyper` 的 `no reactor running` 也随之消失，说明它来自协作链路）；
- `scripts/vendor-zed.ps1 -Check`：缺失 1（预期）、被改 15（预期）、漂移 0，退出 0。

## 回退方式

从 `E:\Rust\zed-f126950` 重新 vendor 这 6 个目录，反向应用本清单的清单与代码改动
（`scripts/removed-crates.txt` 清空即视为"未删除"）。
