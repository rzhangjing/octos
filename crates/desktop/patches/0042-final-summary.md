# 0042：收尾总结 —— ewfuse × octos 集成（v5 计划）

> 本文件是本次会话的最终交付说明：完成了什么、怎么验证、还差什么。
> 详细分阶段记录见 `patches/0001`…`0041` 与 `docs/PORT-PLAN.md`。

## 一、最终形态

**单进程**的 `ewfuse.exe`（基于 zed fork + gpui-pre 0.3.14），内置：

```
zed 外壳（原样式）──ACP 5.4 client──▶ octos_bridge（自带 ACP 5.4 服务端）
                                          │ prompt → octos_agent::Agent::run_task
                                          │ ProgressEvent → SessionUpdate
                                          ▼
                                     octos 运行时线程（8 MiB 栈 + tokio）
```

- 入口 crate：`crates/ewfuse`（独立 workspace，不属于 octos workspace）；
- 桥接：`crates/desktop/crates/octos_bridge`（port workspace 成员）；
- octos 侧**零 ACP 改动**（`octos-acp-ipc` 只用于 S2 传输验证，不参与二进制）。

## 二、各阶段完成情况

| 阶段 | 状态 | 交付物 |
| --- | --- | --- |
| S0 结构 | ✅ | octos `exclude`、入口 crate 迁移、3 处路径耦合、members 40 |
| S1 链接 | ✅ | octos 库链入 ewfuse（agent/llm 无默认特性）+ 冒烟开关 |
| S2 传输 | ✅ | `octos-acp-ipc`：`Channel::duplex` / 字节流往返 |
| P1 库化 | ✅ | 传输泛化 + `serve_echo_bytes` |
| P2 桥接 | ✅ | `octos_bridge`：字节流 + 5.4 服务端 + 会话表 + 生命周期注册表 |
| P2.5 K2 | ✅ | `ProviderSpec` + `build_provider` + keychain + Stub 回退 |
| P3 面板 | ✅ | `CustomAgentServer` 特判 → `AcpConnection::in_process`；默认 settings 注册 |
| P4 健壮性 | ✅（核心） | 错误可见化、取消、会话级切模型、模型清单、桥生命周期 |
| P5 显控融合 | ✅（第一版） | `activity` 事件流 + HMI "Agent 动态" + 截图 |
| P6 打包 | ✅（debug） | `package-ewfuse.ps1` + 158.5 MB zip |

## 三、最终验证（本轮实测）

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ **11 passed / 0.42s** |
| `cargo test -p octos-acp-ipc` | ✅ **2 passed** |
| `cargo build --bin ewfuse` | ✅ 601.6 MB exe |
| 启动冒烟 | ✅ `empty project`、234 MB、panic 0 |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |
| 打包 | ✅ `dist/ewfuse-1.31.0-windows-x64.zip`（158.5 MB） |
| 截图 | ✅ `docs/screenshots/p5-main-window.png`、`p5-hmi-window.png` |

## 四、已知限制（不是"没做"，是环境/边界）

| 限制 | 原因 | 怎么补 |
| --- | --- | --- |
| release 包未产出 | 本机磁盘仅 16.3 GB，release 构建需 20–40 GB | 在磁盘充足机器执行 `package-ewfuse.ps1 -Release` |
| 审批桥未接 | octos 审批是 envelope 模型，需要在工具层包一层 gate | 在 `agent_session::spawn_run_with_tools` 里包 `PermissionGate` 工具，`RequestPermission` 往返 |
| GUI 点击验证未做 | 需要在 agent 面板里手动输入 prompt | 用 `capture-window.ps1` + 键注入完成 |
| HMI→agent 反向联动 | P5 只做了单向 | HMI 报警点击 → 发送 prompt |
| 并发连接 | 同 agent 多连接共享最后一座桥 | 桥注册表按 connection id 分桶 |
| available_models 全量 | 只回填当前模型 | 从 settings 汇总各 provider 的 `available_models` |

## 五、关键工程结论（供后续参考）

1. **ACP 1.2 与 5.4 不能同进程共存**（schema 精确 pin 冲突）——这是必须记住的硬约束；
2. 桥接层自带 ACP 服务端是正确路径：octos 只暴露 Agent API，协议层留在 port 侧；
3. `session/prompt` 必须**延迟响应**（handler 立刻返回、responder 进后台任务），否则 `session/cancel` 不生效；
4. octos 的 `LlmProvider` 是 `async_trait + eyre::Result`，端口侧必须用同一套 eyre/async-trait；
5. zed 的 `AgentServerStore` 只认 settings 里的外部 agent，最小侵入点是 `CustomAgentServer::connect` 特判。

## 六、文件索引

| 路径 | 内容 |
| --- | --- |
| `crates/ewfuse/` | 入口 crate（独立 workspace） |
| `crates/desktop/crates/octos_bridge/` | 桥接层（provider / agent_session / activity） |
| `crates/desktop/crates/ewfuse_hmi/` | 显控面板（含 Agent 动态区块） |
| `crates/desktop/crates/agent_servers/src/custom.rs` | octos 分支（`in_process`） |
| `crates/desktop/scripts/package-ewfuse.ps1` | 打包 |
| `crates/desktop/scripts/capture-window.ps1` | 窗口截图 |
| `crates/desktop/docs/OCTOS-INTEGRATION.md` | v5 计划 |
| `crates/desktop/docs/PORT-PLAN.md` | 逐轮记录 |
| `crates/desktop/docs/screenshots/` | 验收截图 |
| `crates/desktop/patches/0001…0042` | 变更/验证记录 |
