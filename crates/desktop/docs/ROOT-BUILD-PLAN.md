# 根目录一键全量构建：分析与实测结论

> 状态：**分析完成，未保留任何代码改动**（仓库已恢复到 `adc94e004 集成octos` 之后的工作区状态）。
> 本文档记录三种方案的实测结果与最终建议。

## 1. 结论先行

| 方案 | 结果 |
| --- | --- |
| A：根 workspace 吸收 ewfuse（desktop 保持独立） | ❌ 不可行：嵌套 workspace 的 crate 作为 path 依赖时，`workspace = true` 继承的是**外层根**，因此必须把 desktop 的 527 条 workspace 依赖搬进根（含 36 处冲突） |
| B：把 desktop 220 个 crate 也并入根（字面 `cargo build` 编全部） | ❌ 当前不可行：cargo 原生库 `links` 冲突（tree-sitter），需要 vendor/改 links 或升级一侧代码；另有后续未知冲突 |
| **C：统一 target + 根级 `build-all`** | ✅ 推荐：不改任何 workspace 清单，一条命令构建三处，产物全部落根 `target` |

## 2. 实测过程与证据

### 2.1 现状

| 项 | 根 | `crates/desktop` | `crates/ewfuse` |
| --- | --- | --- | --- |
| 独立 workspace | 是 | 是 | 是 |
| 成员数 | 41 | 219 | 1 |
| 锁文件包数 | 1101 | 1763 | 1 |
| patch 条目 | 1 | 13（git fork） | 13 |

`cargo build` 只构建当前目录所属 workspace → 根只编 41 个 octos 成员。

### 2.2 方案 A 的失败实验

最小复现（`%TEMP%\nested-ws-test3`）：根 workspace 的成员依赖嵌套 workspace 的 crate：

```
error: inheriting `publish` from workspace root manifest's `workspace.package.publish`
error: inheriting `action_log` from workspace root manifest's `workspace.dependencies.action_log`
```

→ 继承源是**外层根**。于是 A 需要把 desktop 的 `[workspace.package]`/`[workspace.dependencies]`/`[workspace.lints]` 全部搬到根。

依赖合并统计（tomllib 实测）：

| 统计 | 数值 |
| --- | --- |
| 根 workspace.dependencies | 113 |
| desktop workspace.dependencies | 527 |
| 同名 | 43 |
| 同名但规格不同 | 36 |
| desktop 独有 | 484（208 条 path 依赖需重写路径） |

冲突示例（同一名字只能一个 spec）：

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

### 2.3 方案 B 的实际尝试（已全部回滚）

为绕开"一个名字一个 spec"，把 219 个 desktop crate 的 3523 条 `.workspace = true` 依赖**机械展开为显式依赖**（路径按 crate 相对重写），并删除 desktop 的 workspace 清单，把 219 个 crate + ewfuse 加为根成员（262 成员），根补 `publish = false`、lints 合并（去掉全局 `unsafe_code = deny`）、13 条 patch、ewfuse 的 profile 调优。

结果：

| 步骤 | 结果 |
| --- | --- |
| 依赖展开 | ✅ 3523 条全部展开（另有 725 条 inline 形式、2 条多行 features、1 条 `"workspace"= true` 形式也已处理） |
| 包名冲突 | 发现 1 处（octos 的 `clock` 技能 vs zed 的 `clock`），已重命名解决 |
| `cargo metadata --no-deps` | ✅ 262 成员 |
| **完整解析** | ❌ **`tree-sitter` 的 `links = "tree-sitter"` 冲突** |

```
error: failed to select a version for `tree-sitter`.
package `tree-sitter` links to the native library `tree-sitter`,
but it conflicts with a previous package ... tree-sitter v0.24.7 (octos-agent)
```

cargo 规定：**同一个 `links` 值全图只能有一个包**。octos 用 crates.io `tree-sitter 0.24`，zed 用 git fork（0.28）→ 二者不能共存。

### 2.4 要跨过 tree-sitter 的代价

| 选项 | 代价 | 风险 |
| --- | --- | --- |
| 升级 octos 到 zed 的 tree-sitter 0.28 git | 改 octos 相关 crate 代码适配 0.28 API | 中高 |
| 降级 zed 到 crates.io 0.24 | zed 的语法高亮/grammar 依赖 0.25+ API | 高（破坏编辑器） |
| vendor tree-sitter 0.24 并改 `links = "tree-sitter-octos"` | 仓库内 vendor + root patch；需要确认没有其他 native `links` 冲突（`onig`、`libgit2`、`sqlite3` 等可能还有） | 中高，且是长期维护负担 |

且这**只是第一个** `links` 冲突，后面可能还有。每个都要单独处理。

## 3. 推荐方案 C

### 3.1 改动

| # | 文件 | 改动 |
| --- | --- | --- |
| 1 | 新增 `E:\Rust\octos\.cargo\config.toml` | `[build] target-dir = "target"`；`[net] git-fetch-with-cli = true`（实测：相对路径按配置文件目录解析 → `E:\Rust\octos\target`） |
| 2 | 新增 `E:\Rust\octos\rust-toolchain.toml` | 1.98.1-x86_64-pc-windows-gnu（与 desktop/ewfuse 一致） |
| 3 | 删除 `crates/ewfuse/.cargo/config.toml` 的 target 覆盖 | 否则从 ewfuse 目录构建仍写 `crates/desktop/target` |
| 4 | 新增 `crates/desktop/scripts/build-all.ps1` | 依次：根 `cargo build` → `crates/desktop` 全量 `--workspace`（可选）→ `crates/ewfuse` `cargo build -p ewfuse`；统一 `--target-dir E:\Rust\octos\target` |
| 5 | `package-ewfuse.ps1` | 已改为从根 `dist/` 取产物；构建命令改为走 build-all 或根 target |
| 6 | `check-octos-untouched.ps1` | 已放行 `?? dist/`；再加 `?? .cargo/`、`?? rust-toolchain.toml`、`?? scripts/build-all.ps1` |

### 3.2 使用

```powershell
cd E:\Rust\octos
pwsh -File crates\desktop\scripts\build-all.ps1          # octos + ewfuse
pwsh -File crates\desktop\scripts\build-all.ps1 -Desktop # 再加 desktop 全量
```

产物统一在 `E:\Rust\octos\target\debug\`（含 `ewfuse.exe`、`octos*.exe`）。

### 3.3 为什么不是字面 `cargo build`

cargo 的语义是"一个 workspace 一次构建"。要让字面 `cargo build` 编三处，只能合并 workspace；而合并被原生库 `links` 冲突（至少 tree-sitter）挡住，解除需要改一侧依赖体系（vendor/升级），属于多日专项且会改变 octos 的依赖图。

## 4. 若仍要做字面合并（方案 B 深化）

后续专项建议按此顺序：

1. vendor `tree-sitter 0.24` 到 `vendor/tree-sitter`，改 `links` 值，root `[patch]` 指向它；
2. 再跑 `cargo metadata`，逐个处理后续 `links` 冲突（`onig_sys`、`libgit2-sys`、`sqlite3-sys`…）；
3. 处理 feature 统一导致的编译错误；
4. 全量 `cargo build` + octos 测试 + ewfuse 冒烟；
5. 评估对 octos 依赖图/二进制体积/构建时间的影响。

预计 2–5 天，且需要回归 octos 全部测试。

## 5. 已回滚

所有 B 尝试的修改已 `git checkout` 还原：

- 根 `Cargo.toml`、`crates/desktop/**`、`crates/ewfuse/**`、`crates/app-skills/time`；
- 删除新增的根 `.cargo/`、`rust-toolchain.toml`；
- 验证：根 `cargo metadata` = **41 成员**；`crates/ewfuse` metadata 通过。

保留的功能性改动：`package-ewfuse.ps1` 输出到项目根 `dist/`、`check-octos-untouched.ps1` 放行 `dist/`。
