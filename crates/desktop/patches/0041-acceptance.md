# 0041：总体验收（S0–P6 证据汇总）

## 一次性复核（本轮实测）

| 项 | 命令 | 结果 |
| --- | --- | --- |
| 桥接测试 | `cargo test -p octos_bridge --offline` | ✅ **11 passed / 0.42s** |
| octos ACP 传输测试 | `cargo test -p octos-acp-ipc --offline` | ✅ **2 passed / 2.03s** |
| 构建 | `cargo build --bin ewfuse --offline` | ✅ 35.05s（增量） |
| 启动冒烟 | 直接运行 exe | ✅ 存活、窗口 `empty project`、234 MB RSS、**panic 0** |
| 上游漂移 | `vendor-zed.ps1 -Mode Check` | ✅ 缺失 10 / 被改 60 / 未登记 0 / 漂移 0 |
| octos 未污染 | `check-octos-untouched.ps1` | ✅ OK |
| 打包产物 | `crates/desktop/dist` | ✅ `ewfuse-1.31.0-windows-x64.zip` 158.5 MB |
| 补丁记录 | `patches/00*` | 38 篇 |

## 各阶段证据

| 阶段 | 关键证据 |
| --- | --- |
| **S0 结构** | octos 根 `Cargo.toml` 加 `exclude = ["crates/ewfuse"]`；入口 crate 移到 `crates/ewfuse` 并成为独立 workspace；3 处路径耦合（windows_resources / release_channel / remote_server）已改；octos members 40（不含 ewfuse） |
| **S1 链接** | `crates/ewfuse` 依赖 octos-core/agent/memory/llm（agent、llm 关默认特性）；`EWFUSE_OCTOS_SMOKE=1` 输出 `octos smoke ok: task_id=… tools=0 store=in_memory` |
| **S2 进程内 ACP** | `octos-acp-ipc` 的 `Channel::duplex()` 往返测试 2 项通过（channel + byte_streams） |
| **P1 库化** | `octos-acp-ipc` crate（传输泛化 + `serve_echo_bytes`）；octos 侧零 ACP 改动 |
| **P2 桥接** | `octos_bridge`：`start_bridge` / 字节流 / 5.4 ACP 服务端 / 会话表；关键发现：ACP 1.2 与 5.4 因 schema 精确 pin 无法共存，桥接层自带 5.4 服务端 |
| **P2.5 K2** | `ProviderSpec` + `build_provider`（OpenAI 兼容）+ keychain 读取（`ApiKey::load_from_system_keychain`）+ Stub 回退；`cargo check -p agent_servers` 通过 |
| **P3 面板** | `CustomAgentServer` 特判 `octos` → `AcpConnection::in_process`；默认 settings 声明 `agent_servers.octos`；启动无 panic |
| **P4 健壮性** | 桥生命周期注册表（不再 `mem::forget`）；错误可见化（`FailingStubProvider` 测试）；取消（延迟响应修复，`should_cancel_running_prompt` 通过）；会话级模型切换；模型清单 `config_options` |
| **P5 显控融合** | `octos_bridge::activity` 事件流；HMI 新增"Agent 动态"区块；截图 `docs/screenshots/p5-hmi-window.png` 可见该区块 |
| **P6 打包** | `scripts/package-ewfuse.ps1`；产物 158.5 MB zip（含 exe/cmd/LICENSE/2 份文档） |

## 测试清单（11 + 2）

`octos_bridge`：
1. `should_roundtrip_over_bridge_transport`
2. `should_run_octos_agent_over_acp`
3. `should_expose_model_config_options_on_new_session`
4. `should_cancel_running_prompt`
5. `should_emit_tool_cards_for_octos_tools`
6. `should_surface_agent_errors_to_client`
7. `should_keep_recent_activity_newest_first`
8. `should_run_agent_with_stub_provider`
9. `should_default_deepseek_base_url`
10. `should_fall_back_to_stub_without_model`
11. `should_use_stub_when_key_missing_for_cloud_provider`

`octos-acp-ipc`：
1. `should_roundtrip_over_in_process_channel`
2. `should_roundtrip_over_byte_streams`

## 明确遗留（不在"已完成"范围内）

| 项 | 原因 / 影响 |
| --- | --- |
| **release 包** | 本机磁盘仅 16.3 GB，zed 规模 release 构建需 20–40 GB；脚本支持 `-Release`，需换机器 |
| **审批桥（`request_permission`）** | 面板审批卡片未接；当前 Stub/无工具时不触发，真实工具启用前必须补 |
| **UI 级"发一条 prompt 看回复"** | 需要交互式操作 agent 面板；已用 ACP 客户端单元测试覆盖同一链路，但没做 GUI 点击验证 |
| **HMI→agent 反向联动** | 只做了 agent→HMI 单向 |
| **并发连接** | 同一 agent 并行多连接会共享最后一座桥（面板当前一对一，未触发） |
| **`available_models` 全量** | 只回填当前模型，未汇总 settings 里各 provider 的模型列表 |
