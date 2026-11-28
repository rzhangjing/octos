# ewfuse × octos 单进程融合方案（v2）

> 要求（v2 采纳）：**不启子进程**，octos 作为库直接链进 ewfuse；只把 **ewfuse 执行体这一个 crate** 移到 `octos/crates/` 下，其余 zed fork 保持原位。

## 0. 事实基线（已在本仓核实）

| # | 事实 | 出处 |
| --- | --- | --- |
| 1 | zed 的 Agent 后端抽象是 `acp_thread::connection::AgentConnection`；现有实现 `agent_servers::acp::v1::AcpConnection` 是**子进程 stdio** 版 | `crates/acp_thread/src/connection.rs:95`、`agent_servers/src/acp/v1.rs:1337` |
| 2 | octos 的 ACP 服务端是传输无关的：`Agent::builder(...).connect_to(Stdio::new())`，`connect_to` 接受任意 transport | `crates/octos-cli/src/commands/acp.rs:184` |
| 3 | octos 已有 `agent-client-protocol = "1.2.0"`，可与 zed 侧共用同一版本 | `crates/octos-cli/Cargo.toml` |
| 4 | tokio 两侧都是 `1`（可统一） | 两个 workspace 的 `Cargo.toml` |
| 5 | Cargo 约束：crate 在 octos 仓内但不在 octos workspace 时，`workspace = true` 会继承 octos 根（缺 `workspace.package.publish` → 失败）；只要 octos 根 `exclude` 它，并让 port workspace `members = ["../ewfuse"]` 收编，即可正常继承 | 本仓实测 |

**结论**：单进程 + 进程内 ACP（duplex 管道）是可行且改动最小的路线：octos 不用改 ACP 逻辑，zed 不用改 UI 层，两边只在"传输"这一层接起来。

## 1. 目标结构

```
E:\Rust\octos\
├─ Cargo.toml                        # octos workspace：加 exclude = ["crates/ewfuse"]
├─ crates/                           # octos 本体（octos-agent/llm/memory/bus/...）
│   └─ …
├─ crates/ewfuse/                    # ★ 唯一被移动的 crate（执行体，bin name = ewfuse）
│   ├─ Cargo.toml                    # 依赖 workspace = true（仍由 port workspace 解析）
│   ├─ src/main.rs
│   ├─ src/octos_runtime.rs          # ★ 新增：进程内启动 octos
│   └─ resources/
└─ crates/desktop/                   # zed fork（219 crates，原样保留）
    ├─ Cargo.toml                    # members 增加 "../ewfuse"；default-members = ["../ewfuse"]
    └─ crates/{ewfuse_hmi, octos_bridge, …}
```

- **构建入口**：`cargo build -p ewfuse`（在 `crates/desktop` 下）或 `cargo build --manifest-path crates/ewfuse/Cargo.toml`，二者等价（同一 workspace）。
- **产物**：`crates/desktop/target/debug/ewfuse.exe`（沿用现有 target，不新增 70 GB）。
- octos 的 `cargo build --workspace` 不会碰 ewfuse（已 exclude）。

## 2. 进程内集成架构

```
ewfuse.exe（单进程）
│
├─ gpui 主线程：zed 工作台 + Agent 面板 + 显控面板
│
├─ octos 运行时线程（专用 std::thread，栈 8 MiB，独占 tokio Runtime）
│   ├─ octos-agent: Agent 循环 / ToolRegistry / ToolPolicy / sandbox / 记忆
│   ├─ octos-llm: DeepSeek 等 provider（key 与模型全在 octos 侧）
│   └─ ACP server: Agent::builder(...).connect_to(DuplexStream)
│
└─ ACP client（zed 侧）：acp_thread 的 AgentConnection 新实现
     不 spawn 进程，而是直接持有 DuplexStream 的另一端
```

### 2.1 为什么复用 ACP 而不是直接调 octos API

- zed 的 Agent 面板、工具卡片、审批 UI、流式渲染全部挂在 `AgentConnection` / `acp_thread` 上；
  直接调 octos API 等于把 ACP 的事件模型再实现一遍（会话/流式/工具/权限/取消），工作量和回归风险都高。
- 复用 ACP：octos 侧继续用它**已验证**的 `acp.rs`（含 OUP 分发、会话持久化、权限）；
  zed 侧只多一个 `AgentConnection` 实现（约 300–500 行）。
- "进程内"只改传输层：`Stdio` → `tokio::io::duplex(...)`。

### 2.2 需要新增/改动的东西

| 位置 | 内容 | 规模 |
| --- | --- | --- |
| `crates/octos-acp-ipc`（octos 新增小 crate） | 把 `octos-cli/src/commands/acp.rs` 里构造 Agent 的逻辑抽成可复用的库入口：`serve_duplex(factory, stream)`；不依赖 octos-cli 的 bin 代码 | ~150 行 + 复用 |
| `crates/desktop/crates/octos_bridge`（port 新增） | `impl AgentConnection`：持有 duplex 客户端、把 ACP 通知转成 `AcpThread` 事件；注册 agent 名 "octos (built-in)" | ~400 行 |
| `crates/ewfuse/src/octos_runtime.rs` | 起运行时线程、构建 config、调用 `serve_duplex`、把 client 半端交给 `octos_bridge` | ~150 行 |
| `crates/ewfuse/Cargo.toml` | 增加 `octos-agent`/`octos-llm`/`octos-core`/`octos-acp-ipc` 的 path 依赖（`../octos-agent` …），并用 feature 门控 | 5 行 |

### 2.3 启动时序（单进程）

1. `main()` 照旧：gpui 初始化 → 打开主窗口（不阻塞）
2. `octos_runtime::start(cx)`：
   - 创建 `tokio::runtime::Builder::new_multi_thread().worker_stack_size(8 MiB)`
   - 读 octos 配置（`~/.octos/config.json`，与 CLI 共用，保证"一份配置")
   - 在运行时里构建 Agent，`connect_to(duplex_a)`
3. zed 侧拿到 `duplex_b` 客户端 → 注册为默认 agent
4. Agent 面板发消息 → ACP `session/prompt` → octos 跑循环 → 流式回传
5. 工具审批：octos 发 `request_permission` → zed 渲染审批卡片 → 用户选择回传 → **判定在 octos**
6. 退出：先 `session/cancel`，再关运行时（`Runtime::shutdown_timeout(3s)`）

## 3. 分阶段计划

| 阶段 | 内容 | 验收 | 工作量 |
| --- | --- | --- | --- |
| **P0 结构** | octos 根加 `exclude`；`crates/ewfuse` 移入；port members 收编；3 处路径耦合更新（`windows_resources` ICON_DIR、`release_channel` include_str、`remote_server` build.rs） | `cargo check -p ewfuse` 通过；octos 根 `cargo metadata` 不报错 | 0.5d |
| **P1 链接 octos** | ewfuse crate 增加 octos path 依赖（`--no-default-features` 避开 `embed-llama`）；空函数调用打通 | 单进程二进制里能调用 octos 的 `Agent::builder`（编译 + 启动不 panic），记录体积/时间增量 | 1d |
| **P2 进程内 ACP** | 新增 `octos-acp-ipc` + `octos_bridge`；headless 冒烟：构造 duplex → 发一条 prompt → 收到流式回复 | 单测/临时 main 里跑通一轮对话（无 UI） | 2–3d |
| **P3 UI 接入** | 注册为默认 agent；Agent 面板跑通工具调用与审批；设置里隐藏 zed 原生 provider 页 | 面板里选 octos → 读文件 → 审批 → 结果 | 2d |
| **P4 显控融合 + 打包** | HMI 订阅会话/工具事件；单目录发布 | 见 P5 计划 | 2–3d |

合计 **7–10 个工作日**（P2 是主要风险点）。

## 4. 必须先做的三个 spike（每个 ≤ 半天，失败就改方案）

| Spike | 问题 | 通过标准 |
| --- | --- | --- |
| S0 | octos `exclude` + port `members = ["../ewfuse"]` 是否真的能解析 | `cargo metadata` 两边都通过 |
| S1 | 把 `octos-agent` 链进 ewfuse 是否可行（依赖冲突/编译时间/体积） | 编译通过，记录增量（预计 +2–4 分钟、+20–40 MB） |
| S2 | `agent-client-protocol 1.2` 的 transport 是否真的可换（`connect_to(duplex)`） | 无 UI 环境跑通一轮 ACP 对话 |

## 5. 风险与对策

| 风险 | 影响 | 对策 |
| --- | --- | --- |
| octos 的 ACP 服务端与 `agent-client-protocol` 版本/角色耦合（server vs client） | S2 失败 | 先读 `acp.rs` 里 `Agent as AcpAgentRole` 的用法；若不支持 duplex，退一步：在进程内起一个 **loopback TCP**（仍单进程，无外部进程），或自己实现最小 ACP 服务端 |
| `embed-llama` 默认开启（需要 cmake + C++ 工具链） | 编译失败/巨大 | 依赖必须写 `default-features = false, features = ["api"]` |
| 两套 tokio runtime（gpui_tokio + octos） | 阻塞调用卡 UI | octos 全部在专用线程的 runtime 上跑；跨线程只用 channel，禁止在 gpui runtime 里 block |
| octos panic 会带走 UI | 崩溃 | octos 调用包 `catch_unwind`；panic hook 记录 + 面板提示；不 panic 到主线程 |
| `log`/`tracing` 两套初始化 | 日志丢失/冲突 | octos 侧关闭自己的 subscriber，统一走 zed 的 logger（加一个适配层） |
| 单进程二进制体积/启动时间增长 | 体验退化 | P1 记录基线；必要时把 octos 依赖做成 feature（默认开） |
| 全局状态冲突（`~/.octos` vs `%APPDATA%\ewfuse`） | 数据串味 | octos 继续用 `~/.octos`；ewfuse 用 `%APPDATA%\ewfuse`；明确边界写入文档 |

## 6. 与 v1（双进程）的取舍说明

| 维度 | 双进程 ACP | 单进程（本方案） |
| --- | --- | --- |
| 依赖合并 | 不合并 | 合并（octos 8 crates 进 ewfuse 进程） |
| 崩溃隔离 | 强 | 弱（需 catch_unwind） |
| 审批/沙箱边界 | 天然隔离 | 同进程，靠 octos 的 ToolPolicy/sandbox 保证 |
| 改动面 | 只改配置 | 新增 3 个 crate/module + 1 个 ACP 传输适配 |
| 风险 | 低 | 中（集中在 S2） |

## 7. 需要你确认

1. **允许 octos 根 `Cargo.toml` 加一行 `exclude = ["crates/ewfuse"]`**（唯一必须的 octos 配置改动）？
2. **允许 octos 新增一个库 crate `crates/octos-acp-ipc`**（复用 ACP 服务端，不改 octos-cli）？
3. 先做 **S0/S1/S2 三个 spike** 再开工 P0–P4，可以吗？（建议：S2 不通过就回到 v1 双进程作为兜底）
