# 0048：集成 zed 的 `crates/fundamental`（EW GIS / Model Test）

> 后续变更（2026-12-21）：`crates/fundamental` 已并入根 workspace，
> `crates/fundamental/Cargo.toml` 和 `crates/fundamental/Cargo.lock` 已移除，
> 根 workspace 统一使用根 `Cargo.lock`。下面保留的是首次集成时的历史记录。

## 集成方式（与 zed 相同）

zed 的做法是：`crates/fundamental` 保留自己的 workspace 根，zed 根用 `exclude` 把它排除，
由入口 crate `crates/zed` 以 path 依赖引入：

```toml
# zed 根 Cargo.toml
exclude = ["crates/fundamental", ...]
# crates/zed/Cargo.toml
ew_gis = { path = "../fundamental/ew_gis", features = ["host-shared"] }
models_core = { path = "../fundamental/models_core" }
```

本仓库照此办理：

| 文件 | 改动 |
| --- | --- |
| 根 `Cargo.toml` | `exclude = ["crates/fundamental"]`（保留了 `resolver = "2"`） |
| `crates/ewfuse/Cargo.toml` | 新增 `ew_gis = { path = "../fundamental/ew_gis" }`、`models_core = { path = "../fundamental/models_core" }`、`smallvec = { version = "1.6", features = ["union", "const_new"] }` |
| `crates/ewfuse/src/zed/ew_gis.rs`、`ew_gis/renderer.rs`、`model_test.rs` | 从 `E:\Rust\zed\crates\zed\src\zed\` 原样拷贝 |
| `crates/ewfuse/src/zed.rs` | `pub mod ew_gis; pub mod model_test;`；注册 `OpenEwGis` / `OpenModelTest` 两个 action；`init()` 里调用 `ew_gis::init(cx)`、`model_test::init(cx)` |
| `crates/desktop/crates/zed_actions/src/lib.rs` | 新增 `OpenEwGis`、`OpenModelTest` |
| `crates/ewfuse/src/zed/app_menus.rs` | Help 菜单新增 **EW GIS**、**Model Test** 两项（顺序与 zed 一致） |

> 说明：zed 的 Help 菜单里还有 Dameng / Admin Demo / Octos 三项，对应本仓库没有的三棵树，未添加。

## 与 zed 的唯一差异：Windows 共享纹理路径

zed 在 Windows 上走 `host-shared`（D3D12 共享纹理 + `gpui::ExternalSurface`）以获得零拷贝呈现。
本仓库的 gpui 是 crates.io 的 `gpui-pre 0.3.14`，**没有 `ExternalSurface`**（`gpui::surface` 只在 macOS/iOS 存在），
因此：

- 不启用 `ew_gis` 的 `host-shared` feature；
- 拷贝过来的 `ew_gis.rs` / `renderer.rs` 中去掉了 `FrameMessage::Shared` / `run_shared` / `SharedTarget` 分支，
  统一走 **CPU 回读**（`viewer.render_rgba()` → `RenderImage`），与 macOS/Linux 路径一致；
- `image` 在 `crates/ewfuse` 里由可选依赖改为普通依赖（EW GIS 回读帧需要 `image::ImageBuffer`/`Frame`）。

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo metadata`（离线） | ✅ 解析通过（265 成员，fundamental 不并入根 workspace） |
| `cargo check -p ewfuse` | ✅ |
| `cargo build -p ewfuse` | ✅ |
| `ZED_EW_GIS_OPEN=1` 启动 | ✅ 打开 `EW GIS` 窗口，地球/散点渲染正常（截图确认） |
| `ZED_MODELTEST_OPEN=1` 启动 | ✅ 打开 `Model Test` 窗口（Train/Test/clustering 按钮齐全，截图确认） |
| `check-octos-untouched` | ✅ 允许 `exclude = ["crates/fundamental"]` 与 `crates/fundamental` 嵌套 workspace 例外 |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 276 / 未登记 0 / 上游漂移 0 |

## 目录

`crates/fundamental/` 随仓库提交（123 个文件，含 7 个 crate 的源码、文档、示例与 assets；
其 `target/` 已在 `.gitignore` 中忽略）。

## 构建磁盘说明

集成后 debug 产物明显增大（`ewfuse.exe` 607 MB → **760 MB**，多了 ew_gis/wgpu/burn 依赖）。
本机 `target/debug` 一度达到 143 GB（其中 incremental 86 GB、release 35 GB），
一度导致 `cargo build` 报 `os error 112（磁盘空间不足）`。处理：

- 删除 `target/release`（release 包已产出在 `dist/`，需要时用 `package-ewfuse.ps1 -Release` 重建）；
- 删除 `target/debug/incremental`；
- 释放后剩余 115 GB，全量 `cargo build` 4.9 分钟通过、**0 warnings**。
