# 单 workspace 合并执行方案（octos + desktop + ewfuse）

> 状态：**方案文档，未修改代码**。所有结论均来自本仓库实测（2026-11-29）。
> 目标：`cd E:\Rust\octos && cargo build` 一条命令编译全部 266 个成员（octos 41 + desktop 219 + tooling 5 + ewfuse 1），产物全部落 `E:\Rust\octos\target`。

## 1. 现状

| 项 | 根 | `crates/desktop` | `crates/ewfuse` |
| --- | --- | --- | --- |
| 独立 workspace | 是（41 成员） | 是（219 成员） | 是（1 成员） |
| `workspace.dependencies` | 113 条 | 527 条 | 无（全部显式） |
| `[patch.crates-io]` | 1 条 | 13 条 | 13 条（同 desktop） |
| 锁文件包数 | 1101 | 1763 | 1 |
| 工具链 | 默认 gnu 1.98.1 | 1.98.1-gnu | 1.98.1-gnu |

`cargo build` 只构建"当前目录所属 workspace"的成员，所以根只编 octos。

## 2. 已实测的关键障碍

### 2.1 依赖规格冲突（36 处）

desktop 的 219 个 crate 全部通过 `dep.workspace = true` 引用 desktop 的 workspace 依赖；合并到根后，同名依赖只能有一个 spec，而两侧有 36 处规格冲突，其中多条**语义不兼容**：

| crate | octos | desktop/zed |
| --- | --- | --- |
| reqwest | crates.io 0.12 | **zed-reqwest git fork** |
| tree-sitter | crates.io 0.24 | **git fork 0.28** |
| html5ever | 0.35 | 0.39 |
| rand | 0.8 | 0.9 |
| toml | 0.8 | 0.9 |
| tower-http | 0.6 | 0.4.4 |
| dirs / which | 5 / 7 | 6 / 8 |
| webpki-roots | 0.26 | 1.0 |

**对策：把 219 个 crate 的 `.workspace = true` 依赖全部展开为显式依赖**（共 3523 条 dotted + 725 条 inline + 2 条多行 + 1 条引号 key），每条按 desktop 的 workspace spec 渲染，`path` 改为相对该 crate 的路径。这样每个 crate 自带自己的 zed 侧规格，根 `[workspace.dependencies]` 只服务 octos crate，36 处冲突消失。

已用一个临时脚本在副本上跑通：3523 条全部展开、0 条缺失；随后 `cargo metadata --no-deps` 得到 262 成员（当时不含 tooling）。回滚后无残留。

### 2.2 cargo `links` 冲突（硬限制）

cargo 规定：**同一个 `links` 值全图只能有一个包**。两侧 `links` 集合对比（在线 `cargo metadata` 实测）：

| 共享 `links` | octos 版本 | desktop 版本 | 是否会冲突 |
| --- | --- | --- | --- |
| **tree-sitter** | 0.24（registry） | 0.28（git fork） | **是**（已实测报错） |
| **libsqlite3-sys** | 0.38.2（rusqlite 0.40.1） | 0.30.1（sqlez） | **是**（0.x 不兼容） |
| aws-lc-rs / aws-lc-sys | 1.18.1 / 0.45 | 1.19.0 / 0.47 | 统一解析到 1.19.0/0.47（`^1.18` 兼容） |
| wasm-bindgen-shared | 0.2.108 | 0.2.129 | 否（同 0.2 段，自动统一） |
| zstd-sys | 2.1.2 | 2.0.16 | 否（同 2.x，自动统一） |
| prettyplease / rayon-core / ring | 相同 | 相同 | 否 |
| 其余 | 各侧独有 | 各侧独有 | 否 |

#### tree-sitter（必解）

- octos 仅在 `crates/octos-agent/src/tools/code_structure.rs` 使用，且 **feature `ast` 门控**；
- 代码已是新 API：`Parser::set_language(&ts_language.into())`，`ts_language` 是 grammar crate 的 `LanguageFn`（0.23 grammar 已提供）；
- zed 用 git fork 0.28 + 大量 grammar crate。

**推荐 T2：把 octos 的 `tree-sitter` 依赖改成与 zed 同一个 git rev（0.28）**。

- 改动面：根 `[workspace.dependencies] tree-sitter = { git = ..., rev = cf5d3a... }`；grammar crate 保持 0.23（它们只依赖 `tree-sitter-language`，与 parser 版本解耦）；
- 代码适配：预计 0 处或极少（`set_language` 已是新签名）；编译验证即可；
- 备选 T1：vendor `tree-sitter 0.24`、把 `links` 改为 `tree-sitter-octos`，root patch 指向它。风险：patch 会作用于所有 registry 的 `tree-sitter` 需求（zed 的 grammar 若要求 ^0.25 会解析失败），维护负担大。

#### libsqlite3-sys（必解）

- zed 侧只有 `sqlez` 直接用它（`use libsqlite3_sys::*`，用到的都是 `sqlite3_open/exec/prepare/bind/step` 等稳定 FFI）；
- octos 侧 `rusqlite 0.40.1` → `libsqlite3-sys 0.38.2`。

**推荐 S1：把 `sqlez` 的 `libsqlite3-sys` 升到 0.38（bundled）**，改动仅 Cargo.toml 一行 + 编译验证；备选 S2：降 octos 的 rusqlite 到 0.30 系列（要改 octos-cli/fleet 代码，风险更高）。

### 2.3 包名冲突

| 冲突 | 处理 |
| --- | --- |
| `clock`：octos 的 `crates/app-skills/time`（技能，无被依赖） vs zed 的 `crates/desktop/crates/clock` | 把 octos 技能包改名为 `clock_skill`（`[[bin]]` 仍叫 `clock`；bin 名全局无冲突，已实测 38 个 bin 无重名） |

### 2.4 lints

根 `[workspace.lints.rust] unsafe_code = "deny"`；zed 219 个 crate 全部 `[lints] workspace = true`，其中大量使用 `unsafe`。

**方案**：根去掉全局 `unsafe_code = deny`，合并 desktop 的 rust/clippy lints；octos 侧若需保留该约束，改为 41 个 octos crate 各自 `[lints.rust] unsafe_code = "deny"`（可选，后续做）。

### 2.5 其他必须处理的点

| 项 | 处理 |
| --- | --- |
| desktop 的 `[workspace.package]` 只有 `publish`/`edition` | 根补 `publish = false`（edition 已有） |
| profiles | 根吸收 ewfuse 的 dev 调优（`debug=0`/`strip`/proc-macro opt-level）控制体积；补 desktop 的 `release`/`release-fast` 供打包 |
| patch | 根合并 13 条 zed fork + `krilla` |
| 工具链 | 根 `rust-toolchain.toml` = 1.98.1-x86_64-pc-windows-gnu |
| target | 根 `.cargo/config.toml`：`[build] target-dir = "target"`、`[net] git-fetch-with-cli = true` |
| 子 workspace 文件 | 删除 `crates/desktop/{Cargo.toml,Cargo.lock,rust-toolchain.toml,.cargo/config.toml}`、`crates/ewfuse/{Cargo.toml 的 workspace/patch/profile,.cargo/config.toml,rust-toolchain.toml,Cargo.lock}` |
| tooling | `crates/desktop/tooling/{compliance,corgi,crates_io_client,perf,xtask}` 需展开依赖并作为成员；`tooling/lints` 保持独立（自己的 nightly） |
| dylint 元数据 | 根 `[workspace.metadata.dylint]` 路径改为 `crates/desktop/tooling/lints` |
| port 脚本 | `vendor-zed.ps1`、`check-octos-untouched.ps1`、`renamed-crates.txt`、`expected-changes.txt` 语义失效，需替换为单 workspace 校验脚本 |

## 3. 分阶段执行计划

### Phase 0 准备（0.5 h）

1. `git switch -c merge-workspace`；提交当前工作区（含 `dist/` 迁移与文档）。
2. 确认磁盘 ≥ 150 GB（当前 158 GB）；记录当前 `target` 11.5 GB（合并后需重编）。
3. 备份：根 `Cargo.toml`、desktop `Cargo.toml`、desktop/ewfuse `Cargo.lock`（git 已有）。
4. 写工具脚本 `crates/desktop/scripts/merge-workspace/`：
   - `expand_workspace_deps.py`（依赖展开）
   - `merge_workspace.py`（根清单合并/子清单删除）
   - `verify_merged.py`（成员数、无残留 `workspace = true`、无重复包名、links 检查）

### Phase 1 依赖展开（0.5 天，可回滚）

1. 对 `crates/desktop/{crates,tooling}/*/Cargo.toml` 执行展开：
   - dotted（`k.workspace = true`）、inline（`k = { workspace = true, ... }`）、多行 inline、引号 key（`"workspace"= true`）四种形式；
   - 规格来源：desktop 原 `[workspace.dependencies]`；
   - `path` 重写为相对 crate 目录；`features`/`optional`/`default-features`/`package` 合并；
   - `edition.workspace`、`publish.workspace` 保留（由根提供）。
2. 校验：逐个文件 `tomllib` 解析；确认除 `[lints] workspace = true` 与 package 字段外无残留。
3. 回滚：`git checkout -- crates/desktop`。

### Phase 2 根清单合并（0.5 天）

1. `members` 追加：219 个 desktop crate + 5 个 tooling crate + `crates/ewfuse`（共 266）；删除 `exclude`。
2. `[workspace.package]` 补 `publish = false`。
3. lints：去掉 `unsafe_code = deny`，并入 desktop 的 rust/clippy 集合（见 §2.4）。
4. `[patch.crates-io]` 并入 13 条。
5. profiles：dev/dbg 用 ewfuse 调优；补 desktop `release`/`release-fast`。
6. 新增根 `rust-toolchain.toml`、`.cargo/config.toml`。
7. `[workspace.metadata.dylint]` 路径修正。

### Phase 3 移除子 workspace（0.25 天）

1. 删除 `crates/desktop/{Cargo.toml,Cargo.lock,rust-toolchain.toml,.cargo/config.toml}`（保留 `.cargo/gitconfig`，构建脚本仍用 `GIT_CONFIG_GLOBAL`）。
2. 删除 `crates/ewfuse/{Cargo.toml 中 workspace/patch/profile,.cargo/config.toml,rust-toolchain.toml,Cargo.lock}`。
3. octos 技能 `clock` 包改名 `clock_skill`。
4. 校验：`cargo metadata --no-deps` → 266 成员。

### Phase 4 依赖解析与 `links` 冲突（1–2 天）

1. 跑 `cargo metadata`（在线，`GIT_CONFIG_GLOBAL` 指向 desktop 的 gitconfig）。
2. 按 §2.2 解决：
   - tree-sitter：改 octos 的 `tree-sitter` 为 zed 同一 git rev（T2），编译 `octos-agent --features ast` 验证；
   - libsqlite3-sys：sqlez 升 0.38（S1）；
   - aws-lc：若解析未统一，`cargo update -p aws-lc-rs --precise 1.19.0`。
3. 直到 `cargo metadata` 成功，记录最终包数（预计 2600±）。
4. 与 desktop/ewfuse 旧锁比对关键版本（`yawc 0.4.2`、`agent-client-protocol 5.4.0`、`gpui-pre 0.3.14`、`tree-sitter`、`reqwest/zed-reqwest`）；必要时 `--precise` 固定。

### Phase 5 编译修复（2–4 天，主要不确定性）

按依赖顺序分组 `cargo check`：

1. `-p octos-core`、`-p octos-llm`、`-p octos-memory`（应无改动）
2. `-p octos-agent`（`ast` feature：tree-sitter 适配）
3. `-p octos-cli`（rusqlite 相关）
4. `-p agent_servers`、`-p acp_thread`（zed 侧，验证依赖展开正确）
5. `-p ewfuse`（全量 zed 图）
6. 修复类别：feature 统一（tokio/rustls/windows）、tree-sitter API、sqlite 版本、可能的 `cfg` 警告（`unexpected_cfgs` 已 allow）。

### Phase 6 全量验证（0.5 天）

| 门禁 | 命令 | 期望 |
| --- | --- | --- |
| 构建 | `cargo build`（根） | 266 成员全编，`target/debug/` 出 38 个 bin（含 `ewfuse.exe`） |
| octos 测试 | `cargo test -p octos-core -p octos-llm -p octos-agent` | 通过（范围可按时间裁剪） |
| 桥接测试 | `cargo test -p octos_bridge` | 11 passed |
| 冒烟 | 运行 `target/debug/ewfuse.exe` | 窗口正常、无 panic |
| 截图 | `capture-window.ps1` | 主窗口 + HMI |
| 打包 | `package-ewfuse.ps1` | 从根 target 取 exe，生成 `dist/` zip |
| 校验脚本 | 新的单 workspace 校验脚本 | 通过 |

### Phase 7 收尾（0.25 天）

1. 更新 `docs/PORT-PLAN.md`、`docs/OCTOS-INTEGRATION.md`、`docs/ROOT-BUILD-PLAN.md`、`patches/`。
2. 记录：构建时间、exe 体积、target 体积。
3. 合并提交。

## 4. 风险矩阵

| 风险 | 概率 | 影响 | 缓解 |
| --- | --- | --- | --- |
| tree-sitter 0.28 适配超出预期 | 低 | 中 | 先只编 `octos-agent --features ast` 验证；不行退 T1（vendor 改 links） |
| sqlez 升 0.38 出现 FFI 行为差异 | 低 | 中 | 先编 `sqlez` + 跑 sqlez 测试 |
| feature 统一导致 zed 或 octos 编译错误 | 中 | 高 | 分组 `cargo check` 逐步暴露；必要时对冲突 feature 用 `[patch]`/版本钉住 |
| 解析出更多 `links` 冲突 | 中 | 中 | Phase 4 逐个处理；每处理一个提交一次 |
| 构建时间/磁盘（预计 60–120 min、80–120 GB） | 高 | 中 | 先 `cargo clean` 旧 target；磁盘不足则临时换 target 盘 |
| 行为回归（octos 工具/技能） | 中 | 高 | Phase 6 跑 octos 测试 + CLI 冒烟 |
| port 工具脚本失效 | 高 | 低 | Phase 7 替换为单 workspace 脚本 |

## 5. 工作量估算

| 阶段 | 估算 |
| --- | --- |
| Phase 0–3（脚本化 manifest 合并） | 1–1.5 天 |
| Phase 4（links/版本冲突） | 1–2 天 |
| Phase 5（编译修复） | 2–4 天 |
| Phase 6–7（验证/收尾） | 0.5–1 天 |
| **合计** | **4.5–8 天** |

## 6. 需要确认的决策

1. **tree-sitter**：T2（octos 改用 zed 的 0.28 git，推荐）还是 T1（vendor 0.24 改 `links`）？
2. **libsqlite3-sys**：S1（sqlez 升 0.38，推荐）还是 S2（octos rusqlite 降级）？
3. **lints**：接受去掉全局 `unsafe_code = deny` 吗？（若要保留，需给 41 个 octos crate 单独加回）
4. **port 工具链**：合并后 `vendor-zed.ps1` 那套"上游漂移校验"是否保留（需重写）还是改为 git 历史对比？
