# 0011：移除调试器实现（DAP）—— 4 个 crate

与 0008 同样，以变更清单记录（目录整体删除，无法用 diff 表达）。
机器可读版本见 `scripts/removed-crates.txt` 与 `scripts/expected-changes.txt`。

## 删除的 crate（4 个）

| crate | 用途 |
| --- | --- |
| `dap_adapters` | codelldb / gdb / go / javascript / python 适配器 |
| `debugger_ui` | 调试面板、断点列表、变量视图、Attach/NewProcess 弹窗 |
| `debugger_tools` | DAP 日志工具条组件 |
| `debug_adapter_extension` | 通过扩展提供 DAP 适配器 |

**保留 `dap` crate**：它是协议/类型层，`editor`（4 处）与 `project`（249 处，含 `DapStore`、
`debugger::*` 模块）深度依赖；删除它需要重写 project 的调试状态机，收益仅为构建时间，
风险与成本不成比例。此决定记录在 `docs/PORT-PLAN.md` §4。

## 清单与依赖

- 根 `Cargo.toml`：`members` 与 `[workspace.dependencies]` 移除上述 4 项；
  同时把 `edit_prediction_cli`、`eval_cli` 从 members 移除（两者只依赖 `debug_adapter_extension`，
  是评测/基准 CLI，产品不需要；目录保留，未删）；
- `crates/zed/Cargo.toml`：移除 4 个依赖；
- `crates/remote_server/Cargo.toml`：移除 `dap_adapters`、`debug_adapter_extension`。

## 代码改动

| 文件 | 改动 |
| --- | --- |
| `crates/zed/src/main.rs` | 删 4 个 init：`debug_adapter_extension::init`、`debugger_ui::init`、`debugger_tools::init`、`dap_adapters::init` |
| `crates/zed/src/zed.rs` | 删 `DebugPanel` 导入与面板加载、`debugger_tools::DapLogToolbarItemView` 工具条项、`use debugger_ui::Start`、测试里的 `debugger_ui::init` |
| `crates/remote_server/src/server.rs` | 删 `dap_adapters::init` |
| `crates/remote_server/src/headless_project.rs` | 删 `debug_adapter_extension::init` |
| `assets/keymaps/default-{windows,linux,macos}.json` | 删除所有 `debugger::*`、`variable_list::*`、`console::WatchExpression`、`new_process_modal::*` 的绑定段（三份合计约 154/161/143 个对象块 + 25 行）；否则启动时 keymap 解析失败 panic |

## 验证

- `cargo check -p ewfuse` / `cargo build -p ewfuse` 通过；
- 启动无 panic（`alive=True panics=0`）；
- `vendor-zed.ps1 -Check`：缺失 1、被改 21、漂移 0，退出 0。

## 回退方式

从 `E:\Rust\zed-f126950` 重新 vendor 这 4 个目录，把 `removed-crates.txt` 对应行删掉，
再反向应用本清单（manifest 与 4 个源文件、3 个 keymap）。
