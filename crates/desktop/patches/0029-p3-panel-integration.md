# 0029：P3（第一部分）—— 内置 octos Agent 接入 zed 的 Agent 面板

## 做法（最小侵入，不改 store/UI）

zed 的 `AgentServerStore` 只从 settings 里的 `agent_servers` 构建"外部 agent"，且全部走子进程。
为了不引入子进程、也不改动 store/UI 的大量代码，采用**在 `CustomAgentServer::connect` 里特判 octos** 的方式：

| 文件 | 改动 |
| --- | --- |
| `crates/agent_servers/Cargo.toml` | 增加依赖 `octos_bridge = { path = "../octos_bridge" }` |
| `crates/agent_servers/src/custom.rs` | 新增 `OCTOS_AGENT_ID = "octos"`；`connect()` 开头特判：构造 `ProviderSpec` → `octos_bridge::start_bridge` → `AcpConnection::in_process(...)`，**不 spawn 子进程**；新增 `octos_provider_spec()` |
| `assets/settings/default.json` | 默认声明 `agent_servers.octos = { type: "custom", command: "octos", args: ["acp"] }`（command/args 仅占位，从不执行） |

`connect()` 返回 `Rc<dyn AgentConnection>`，与子进程 agent 完全同构 —— 面板、线程、工具卡片、
会话历史全部复用 zed 原有逻辑。

## 关键代码

```rust
if agent_id.as_ref() == OCTOS_AGENT_ID {
    let spec = octos_provider_spec();
    return cx.spawn(async move |cx| {
        let (transport, bridge) = octos_bridge::start_bridge(spec)?;
        std::mem::forget(bridge); // 桥线程活到进程结束（P4 换成受管生命周期）
        let connection = crate::AcpConnection::in_process(
            agent_id, project, transport, store, default_mode, default_config_options, cx,
        ).await?;
        Ok(Rc::new(connection) as Rc<dyn AgentConnection>)
    });
}
```

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo check -p agent_servers` | ✅（含 octos_bridge 依赖） |
| `cargo build --bin ewfuse` | ✅ 3m25s（首次含 octos-agent 链接）；settings 修正后增量 23s |
| 启动冒烟 | ✅ 进程存活、窗口 `empty project`、无 panic（232 MB RSS） |
| 设置解析 | ✅ 修掉了 `missing field 'type'`（settings JSON 需要 `"type": "custom"` tag） |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 **60** / 漂移 0（登记 `agent_servers/Cargo.toml`、`custom.rs`） |
| `check-octos-untouched` | ✅ OK |

## 当前状态与缺口

| 项 | 状态 |
| --- | --- |
| 内置 agent 出现在面板 | ✅（settings 声明 + store 注册路径打通；UI 点击验证待交互环境） |
| 进程内连接 | ✅（`in_process` + `start_bridge`，编译与单测级验证完成） |
| Provider 来源 | ⚠️ 暂用环境变量（`EWFUSE_OCTOS_PROVIDER/API_URL/MODEL`、`DEEPSEEK_API_KEY` 等） |
| 设置/钥匙串驱动 | ⬜ P3.1：读 `LanguageModelSettings` + `CredentialsProvider` |
| 工具卡片 / 审批 / 取消 / 模型清单 | ⬜ P3.2：`ToolStarted/ToolCompleted` → ACP `ToolCall`，`session/cancel` → octos cancel token |

## 为什么先用环境变量

`octos_provider_spec()` 只是 P3.1 的占位：读 zed 设置需要 `language_models` 依赖与
`AsyncApp` 上下文的凭据读取，改动面比本轮的"连接打通"大；先把**面板 → 进程内 ACP → octos Agent**
这条骨架跑通，再加配置来源，避免两类问题混在一起排查。

## 启动冒烟命令

```powershell
$env:EWFUSE_OCTOS_MODEL='deepseek-chat'; $env:DEEPSEEK_API_KEY='sk-...'
& 'E:\Rust\octos\crates\desktop\target\debug\ewfuse.exe'
```

（无 key 时 `StubProvider` 会回复"请在设置里填写 API key"，可验证链路。）
