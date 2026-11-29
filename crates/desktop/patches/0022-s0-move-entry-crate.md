# 0022：S0 —— 把 `ewfuse` 入口 crate 移到 `octos/crates/`（结构改造）

## 目标与结果

| 目标 | 结果 |
| --- | --- |
| octos 根 workspace 排除新 crate | ✅ `exclude = ["crates/ewfuse"]`；octos `cargo metadata` = 40 members，不含 ewfuse |
| 入口 crate 移到 `octos/crates/ewfuse` | ✅ 源码、resources、RELEASE_CHANNEL 全部随迁 |
| port workspace 继续可用 | ✅ 219 members，`cargo metadata` 通过 |
| 迁移后可构建、可运行 | ✅ `cargo build --bin ewfuse` 4m19s；exe 513.7 MB；启动冒烟通过 |

## 与计划的偏离（重要）

计划里假设"port workspace 用 `members = ["../ewfuse"]` 收编外部 crate"。**实测不可行**：

```
error inheriting `edition` from workspace root manifest's `workspace.package.edition`
Caused by: failed to find a workspace root
```

Cargo 解析 `workspace = true` 时按**最近的祖先 workspace** 查找；`octos/crates/ewfuse` 的祖先是 octos 根，
而 octos 根已把它 `exclude`，于是"找不到 workspace root"。port workspace 在 `members` 里写 `../ewfuse` 也不参与继承解析。

因此实际做法（**S0 的最终形态**）：

1. 被移动的 crate 自带 `[workspace]`，成为**独立 workspace**；
2. 把它的全部 `workspace = true` 依赖改写成显式依赖（脚本生成）：
   - path 依赖 → `../desktop/crates/...`
   - registry 依赖 → 复制 port 的版本/features 规格
3. `crates/ewfuse/Cargo.lock` 从 port 的 lock **seed**（否则会解析出更新的传递依赖，例如 `yawc 0.4.4` 缺少 `with_connector`）
4. 复制 port 的 `[patch.crates-io]`（`windows-capture` 等 fork 必须用 git 版本，否则 `zed-scap` 编译失败）
5. 复制 port 的 `[profile.dev]` 等配置（含 `debug = 0`、`strip = "symbols"`）；**不复制会导致链接失败**（`ld: bad value`）
6. 新增 `rust-toolchain.toml`（`1.98.1-x86_64-pc-windows-gnu`）；不钉工具链会与 port 共用 target 时混入不同 rustc 产物
7. `crates/ewfuse/.cargo/config.toml`：`target-dir = "../desktop/target"`（复用 67 GB 构建缓存，避免再占一份）
8. port workspace 的 `members`/`default-members` 移除对 `../ewfuse` 的引用

## 3 处路径耦合（已同步）

| 文件 | 现在指向 |
| --- | --- |
| `crates/desktop/crates/windows_resources/src/windows_resources.rs` | `/../../../ewfuse/resources/windows` |
| `crates/desktop/crates/release_channel/src/lib.rs` | `include_str!("../../../../ewfuse/RELEASE_CHANNEL")` |
| `crates/desktop/crates/remote_server/build.rs` | `include_str!("../../../ewfuse/Cargo.toml")` |

## 校验脚本调整

| 脚本 | 调整 |
| --- | --- |
| `scripts/renamed-crates.txt` | 映射改为 `crates/zed -> ../ewfuse`（入口 crate 已不在 port 树内） |
| `scripts/expected-changes.txt` | 14 条 `crates/ewfuse/*` 迁移为 `../ewfuse/*` |
| `scripts/check-octos-untouched.ps1` | 白名单：`?? crates/ewfuse/`（新增目录）、` M Cargo.toml`（仅 exclude 一行）；diff 排除这两处 |

## 验证

| 检查 | 结果 |
| --- | --- |
| octos `cargo metadata --no-deps` | ✅ 40 members，无 ewfuse |
| `crates/desktop` `cargo metadata --no-deps` | ✅ 219 members |
| `crates/ewfuse` `cargo build --bin ewfuse` | ✅ 4m19s，`desktop/target/debug/ewfuse.exe` 513.7 MB |
| 启动冒烟 | ✅ 窗口正常（PID 30500，300 MB） |
| `vendor-zed.ps1 -Check` | ✅ 缺失 10 / 被改 57 / 上游漂移 0（未登记 0） |
| `check-octos-untouched.ps1` | ✅ OK（白名单仅上述两处） |

## 对后续阶段的影响

- 以后**构建入口是 `crates/ewfuse`**（`cargo build --bin ewfuse`），不是 port 根；
- port workspace 仍作为依赖库集合存在（`cargo check -p ewfuse_hmi` 等照样可用）；
- S1 加 octos 依赖时，直接加到 `crates/ewfuse/Cargo.toml`（显式 path 依赖，注意 `default-features = false`）。
