# 0021：去 zed 化 L1 + L2（应用标识 / URL scheme / UI 文案 / cargo 包名）

## L2：cargo 包名 `zed` → `ewfuse`

| 位置 | 改动 |
| --- | --- |
| `crates/ewfuse/Cargo.toml` | `[package] name = "zed"` → `"ewfuse"`；4 处 `osx_url_schemes = ["zed"]` → `["ewfuse"]` |
| `Cargo.lock` | 由 cargo 自动重写（`name = "ewfuse"`, version 1.31.0） |
| 文档/补丁/脚本 | `cargo build/check/tree -p zed` → `-p ewfuse`（8 个文件、10 处） |

`[[bin]] name = "ewfuse"` 与 `default-run = "ewfuse"` 不变；`main.rs` 里 `APP_NAME_LOWERCASE == CARGO_BIN_NAME` 的编译期断言仍然成立。

## L1：应用标识与 URL scheme

| 位置 | 改动 |
| --- | --- |
| `crates/release_channel/src/lib.rs` | `app_identifier()`：`Zed-Editor-*` → `Ewfuse-Editor-*`；`app_id()`：`dev.zed.Zed*` → `dev.ewfuse.Ewfuse*` |
| `crates/client/src/client.rs` | `ZED_URL_SCHEME = "zed"` → `"ewfuse"` |
| `crates/agent_skills/agent_skills.rs` | `SKILL_SHARE_LINK_SCHEME = "zed"` → `"ewfuse"`（含测试字符串） |
| 全仓 `zed://` → `ewfuse://` | 13 个文件、59 处：`open_listener.rs`（URL 分发）、`json_schema_store`（`SCHEMA_URI_PREFIX`）、`settings_store`（LSP schema URL）、`settings_ui`（设置页链接）、`open_url_modal`、`windows_only_instance`、`cli`（`URL_PREFIX`）、`terminal`（超链接正则 + 测试）、`zed_actions`、`mentions`（agent 图片/终端/差异引用）、`tooling/xtask`、`assets/settings/default.json`（`$schema`） |
| `crates/onboarding/src/basics_page.rs`、`crates/settings_ui/src/page_data.rs` | 用户可见的 `Zed` → `ewfuse`（如 "Help improve ewfuse"、"ewfuse Agent"、"ewfuse can only allow…"、26 处设置项描述） |

**保留未改**（有意）：`https://zed.dev/...` 文档链接、`zed: open performance profiler` 等命令 ID、`Zed Keybind Context` 内部上下文名、`zed-agent-onboarding` 等元素 id、`BaseKeymap::Zed` 枚举、`zed-cli://` 内部 CLI 通道 scheme、telemetry 事件名。

## 校验脚本

`expected-changes.txt` 新增 16 条（本次 L1 触及但此前未登记的上游文件），现为 **缺失 10 / 被改 57 / 漂移 0（未登记 0）**。

## 验证

- `cargo build -p ewfuse` ✅（513.6 MB，00:14:34）
- 普通启动 ✅（窗口 `design`，238 MB）
- **新 scheme 深链** ✅：`ewfuse.exe ewfuse://settings` → 打开 `ewfuse — Settings` 窗口
- `vendor-zed.ps1 -Check`：缺失 10 / 被改 57 / 上游漂移 0（未登记 0）→ exit 0
- `check-octos-untouched`：OK

## 影响提示

- 旧的 `zed://` 深链**不再被本程序接管**；之前保存的 `zed://` 链接（含 agent 会话里的图片/终端引用）需重新生成。
- Windows 任务栏/通知里的应用标识变为 `dev.ewfuse.Ewfuse-Dev`；若系统里残留旧的 `Zed-Editor-*` 注册项，需要手动清理（本补丁不含卸载逻辑）。
- 外部脚本若调用 `cargo build -p zed`，需改为 `-p ewfuse`。
