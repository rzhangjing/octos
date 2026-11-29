# 0044：单一 workspace 合并完成

## 结果

`cd E:\Rust\octos && cargo build` 现在一条命令编译全部 **265 个成员**，产物统一在 `E:\Rust\octos\target`。

实测（本机，2026-11-29）：

| 项 | 结果 |
| --- | --- |
| `cargo metadata` | ✅ 2076 个包 / **265 个成员** |
| `cargo build`（全量） | ✅ **11.3 分钟**，`target/debug` 36 个可执行文件 |
| `target/debug/ewfuse.exe` | ✅ 607.7 MB，启动正常（主窗口 `empty project`，277 MB RSS，无 panic） |
| `target/debug/octos.exe --version` | ✅ `octos 2.1.0-rc.1` |
| `target/debug/cli.exe` | ⚠️ 报「找不到 zed.exe 包」——zed CLI 的 bundle 约定，与合并无关，待后续改名处理 |
| `cargo test -p octos_bridge` | ✅ 11 passed |
| `cargo test -p octos-acp-ipc` | ✅ 2 passed |
| `vendor-zed.ps1 -Mode Check` | ✅ 缺失 10 / 被改 273 / 未登记 0 / 上游漂移 0（漂移校验保留） |
| `check-octos-untouched.ps1` | ✅ 改为合并后不变量校验（单一 workspace、265 成员） |
| `package-ewfuse.ps1 -SkipBuild` | ✅ 从根 target 取 exe，产出 `dist/ewfuse-1.31.0-windows-x64.zip` |
| `target` 体积 / 磁盘剩余 | 60 GB / 114 GB |

## 做法（按 Phase）

### Phase 1 依赖展开

`crates/desktop/scripts/merge-workspace/expand_workspace_deps.py`：

- 把 219 个 desktop crate + 4 个 tooling crate 的 **4308 条** `.workspace = true` 依赖展开为显式依赖；
- 支持 dotted / inline / 多行 inline / 引号 key（`"workspace"= true`）四种写法；
- `path` 按 crate 相对重写；`features`/`optional`/`default-features`/`package` 合并；
- 指向 `crates/clock` 的依赖加 `package = "zed_clock"`（按用户要求：包名冲突时改 zed 的包名）。

### Phase 2–3 清单合并

`crates/desktop/scripts/merge-workspace/merge_workspace.py`：

- 根 `members` += 219 desktop + 4 tooling + ewfuse；删除 `exclude`；
- 根补 `publish = false`（desktop 208 个 crate 继承）；
- lints：去掉全局 `unsafe_code = deny`，并入 desktop 的 rust/clippy；
- patch 并入 13 条 zed fork；profiles 用 ewfuse 调优（debug=0/strip）；
- 删除 `crates/desktop/{Cargo.toml,Cargo.lock,rust-toolchain.toml,.cargo/config.toml}`、`crates/ewfuse` 的 workspace/patch/profile/config/lock；
- 新增根 `rust-toolchain.toml`（1.98.1-gnu）与 `.cargo/config.toml`（`target-dir = "target"`）；
- zed `clock` 包改名 `zed_clock`。

### Phase 4 依赖冲突修复

| 冲突 | 处理 |
| --- | --- |
| `tree-sitter` links（octos 0.24 vs zed 0.28 git） | octos 改用 zed 同一 git rev；`octos-agent --features ast` 直接编译通过（代码已是新 API，无需改动） |
| `libsqlite3-sys`（0.38.2 vs 0.30.1） | `sqlez` 升级到 0.38，编译通过 |
| `agent-client-protocol` 1.2 vs 5.4 | `octos-cli` 的 ACP 实现升级到 5.4（3 个文件、约 1950 行，机械改造）；`octos-acp-ipc` 同步升级 |
| `yawc` 锁漂移（0.4.4 缺 `with_connector`） | `cargo update -p yawc --precise 0.4.2` |
| `async-tungstenite` 多版本（0.32/0.33/0.35） | 固定到 0.33.0（与 zed 一致） |

### Phase 5 编译修复

- octos-cli ACP 5.4 适配：
  - `schema::v1` → `v1::schema`；`Agent.builder()` → `.v1()`；
  - `ProtocolVersion::LATEST` → `V1`；
  - `util::internal_error` → `AcpError::new(ErrorCode::INTERNAL_ERROR, ...)`；
  - `Responder<T>` → `Responder<T, V1>`；
  - 5.4 的 `into_channel_and_future` 返回 `Option<ConnectionDriver>`，补 `expect`。
- `fs_embed!` 运行时路径：exe 上移到仓库根后，dev 模式的 checkout 根变成 `E:\Rust\octos`，
  5 处 `root_relative` 需要加 `crates/desktop/` 前缀（assets / settings / agent templates / grammars / util）。

## 合并后目录约定

| 项 | 值 |
| --- | --- |
| workspace root | `E:\Rust\octos`（唯一） |
| 成员 | 265：octos 41 + desktop 219 + tooling 4（compliance/crates_io_client/perf/xtask）+ ewfuse 1 |
| 排除 | `crates/desktop/tooling/lints`（自带 nightly toolchain 的独立 workspace） |
| target | `E:\Rust\octos\target`（根 `.cargo/config.toml` 指定） |
| 锁文件 | 唯一根 `Cargo.lock` |
| 工具链 | 根 `rust-toolchain.toml` = `1.98.1-x86_64-pc-windows-gnu` |

## 遗留

| 项 | 说明 |
| --- | --- |
| `cli.exe` bundle 检测 | 期望 `zed.exe`/`../Zed.exe`；应用已改名 ewfuse，需后续把 CLI 的 bundle 名称对齐 |
| `tooling/corgi` | 目录存在但没有 `Cargo.toml`，未纳入成员 |
| release 包 | 未构建；`package-ewfuse.ps1 -Release` 可直接用（根 target） |
