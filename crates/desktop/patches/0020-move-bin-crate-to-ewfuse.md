# 0020：把 ewfuse 执行体 crate 改名为 `crates/ewfuse`（方案 A）

## 背景

`crates/desktop/crates/zed` 这个包（package `zed`，`[[bin]] name = "ewfuse"`）是唯一产出 `ewfuse.exe` 的 crate。
按"只动执行体"的要求，把它重命名为 `crates/desktop/crates/ewfuse`，包名保持 `zed`（避免牵动更多字符串）。

## 改动清单

| 文件 | 改动 |
| --- | --- |
| `crates/zed/` → `crates/ewfuse/` | 目录整体重命名（含 `resources/`、`RELEASE_CHANNEL`、`test_fixtures/`） |
| `Cargo.toml` | `members`: `"crates/zed"` → `"crates/ewfuse"`；`default-members` 同步 |
| `crates/windows_resources/src/windows_resources.rs` | `ICON_DIR = CARGO_MANIFEST_DIR + "/../zed/resources/windows"` → `"/../ewfuse/resources/windows"` |
| `crates/release_channel/src/lib.rs` | `include_str!("../../zed/RELEASE_CHANNEL")` → `"../../ewfuse/RELEASE_CHANNEL"` |
| `crates/remote_server/build.rs` | `include_str!("../zed/Cargo.toml")` → `"../ewfuse/Cargo.toml"` |

## 校验脚本增强

`vendor-zed.ps1` 原来只按上游路径逐文件比对，目录改名后会报 52 个"未登记缺失"。
新增 **重命名映射**支持：

- 新文件 `scripts/renamed-crates.txt`：`crates/zed -> crates/ewfuse`
- `-Check` / `-Apply` 都会先经过 `Get-DestRel` 映射，再比对/写盘
- `expected-changes.txt` 里 11 条 `crates/zed/*` 迁移为 `crates/ewfuse/*`，并登记本次新改的 3 个文件

## 验证

- `cargo check -p ewfuse` ✅、`cargo build -p ewfuse` ✅（6m55s，exe 513.6 MB）
- 启动冒烟 ✅（窗口标题 `design`，238 MB）
- `vendor-zed.ps1 -Check`：**缺失 10 / 被改 41 / 上游漂移 0**（未登记 0）→ exit 0
- `check-octos-untouched`：OK

## 未完成：方案 B（移到 `E:\Rust\octos\crates\ewfuse`）被 Cargo 结构约束卡住

实测把目录移到 `octos/crates/ewfuse` 后，即使 port workspace 写 `members = ["../ewfuse"]`，
Cargo 仍把这个 crate 归给**最近的祖先 workspace**（`E:\Rust\octos\Cargo.toml`），报：

```
error inheriting `publish` from workspace root manifest's `workspace.package.publish`
Caused by: `workspace.package.publish` was not defined
```

原因：octos 根 workspace 没有 `workspace.package.publish`，而该 crate 依赖 `workspace = true` 继承。
已回滚到方案 A（目录移回、members 与 3 处路径复原），树保持可构建。

可行路线（待决策）：
1. 在 octos 根 `Cargo.toml` 加 `exclude = ["crates/ewfuse"]`（**一行 octos 改动**），再试 `members = ["../ewfuse"]`；
2. 给移出后的 crate 自带 `[workspace]` + 把 ~200 条 `workspace = true` 依赖改写成显式 path（工作量大）；
3. `octos\crates\ewfuse` 做成指向 `crates/desktop/crates/ewfuse` 的 **junction**（零改动，但不是真实目录）。
