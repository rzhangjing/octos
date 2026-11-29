# 0023：S1 —— 把 octos 运行时以库形式链进 ewfuse（spike）

## 改动

| 文件 | 内容 |
| --- | --- |
| `crates/ewfuse/Cargo.toml` | 新增依赖：`octos-core`、`octos-agent`（`default-features = false`）、`octos-memory`、`octos-llm`（`default-features = false`）；新增 `tokio = { version = "1", features = ["rt-multi-thread","time","macros","sync"] }` |
| `crates/ewfuse/src/octos_smoke.rs` | 新增 S1 冒烟：建 8 MiB 栈的 tokio runtime → 构造 `Task`、`ToolRegistry::new()`、`EpisodeStore::in_memory()` → 打印 task id |
| `crates/ewfuse/src/main.rs` | `mod octos_smoke;`；`EWFUSE_OCTOS_SMOKE=1` 时启动即运行该冒烟（默认不触发） |

## 为什么这样写

- S1 只验证"能不能链进来、能不能在本进程里跑 octos 代码"，不接 LLM、不跑工具（真正的会话在 S2/P2 通过进程内 ACP 承担）。
- `octos-agent` 关掉默认特性（`browser` 会拉 `octos-research/browser`），避免引入 chromiumoxide 等重依赖。
- `EpisodeStore::in_memory()` 是 octos 提供的内存后端，不需要落盘。

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo build --bin ewfuse` | ✅ 6m09s（首次，含 octos 依赖编译）；增量 25s |
| 二进制体积 | **513.7 MB → 600.4 MB（+86.7 MB / +16.9%）** |
| 运行冒烟（`EWFUSE_OCTOS_SMOKE=1`） | ✅ stderr 输出：`octos smoke ok: task_id=TaskId(01a22327-…) kind=custom tools=0 store=in_memory` |
| 窗口正常启动 | ✅（PID 13916，标题 `empty project`） |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 57 / 漂移 0（未登记 0） |
| `check-octos-untouched` | ✅ OK |

## 发现的依赖情况

- octos 与 port 的依赖版本**没有冲突**（两边 tokio 都是 1，`agent-client-protocol` 1.2 已存在），`cargo build` 一次通过（除两处小 API 修正）。
- 体积增量 +86.7 MB 主要来自 octos-agent（工具/策略/sandbox/记忆/存储）与 octos-llm。

## 遗留

- 冒烟里有一条 `Error: could not find zed-cli from any of: bin/zed.exe, ./cli.exe`（`install_cli` 的 CLI 查找），与 S1 无关，是直接在 target 目录跑 exe 时的既有提示。
- `octos_smoke` 目前是开发期开关，P2 完成后可删除或保留为诊断入口。

## 下一步（S2）

`Channel::duplex()` + echo `AgentFactory` + `AcpConnection::in_process` 原型，在无 UI 环境下跑通
`initialize` → `session/new` → 一轮 prompt。
