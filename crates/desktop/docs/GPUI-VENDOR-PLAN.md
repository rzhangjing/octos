# 把 gpui-kit 及其依赖的 gpui 代码放进 `crates/`（方案分析，未改代码）

> 结论：**技术上可行**（全部 Apache-2.0、registry 源码完整、版本都是精确 `=x.y.z`）。
> 但先注意一个事实：**`gpui-kit` 目前在我们的代码里没有被使用**——只有
> `crates/ewfuse/Cargo.toml` 的一行声明，没有任何 `gpui_kit::` 引用。
> 如果目的只是给 gpui 打 EW GIS 的共享纹理补丁，其实**不需要 vendor gpui-kit**，只需要 vendor `gpui-pre` 系列。

## 1. gpui-kit 的真实依赖图（0.11.0）

```
ewfuse
 └─ gpui-kit 0.11.0               默认 features = component + assets + x11
     ├─ gpui  (package = gpui-pre) =0.3.14      ← 真正的 gpui 实现
     ├─ gpui_macros (gpui-pre-macros) =0.3.14
     ├─ gpui-base 0.11.0
     │   ├─ gpui-pre、gpui-pre-macros、gpui-pre-sum-tree
     │   └─ gpui-fast ?（optional，未启用）
     ├─ gpui-component 0.11.0     （默认 features 启用）
     │   ├─ gpui-pre、gpui-base、gpui-component-macros
     │   ├─ gpui-kit-assets 0.11.0
     │   └─ gpui-pre-macros、gpui-pre-sum-tree
     └─ gpui-kit-assets 0.11.0    （默认 features 启用，1849 个图标/字体文件）
```

`gpui-fast 0.1.19` 是另一套 gpui 实现（longbridge 的加速分支），**我们的 features 没有启用它**，所以不需要 vendor。

`gpui-pre 0.3.14` 自身的依赖（都要 vendor 才能离线自洽）：

```
gpui-pre
 ├─ gpui-pre-macros、gpui-pre-collections、gpui-pre-shared-string、
 │  gpui-pre-util、gpui-pre-refineable、gpui-pre-derive-refineable、
 │  gpui-pre-sum-tree、gpui-pre-http-client、gpui-pre-scheduler
 └─ 可选：gpui-pre-bench-metrics（profiler 相关）、ztracing 两个 crate
```

平台层：`gpui_platform` → `gpui-pre-platform`，Windows 上再依赖 `gpui-pre-windows`。
`gpui-pre-apple/ios/linux/macos/web` 只在对应目标平台编译，Windows 构建不需要 vendor。

## 2. 候选 vendor 集与体积

从本机 registry 缓存实测（源码目录，不含 target）：

| 档 | 内容 | crate 数 | 文件数 | 体积 |
| --- | --- | --- | --- | --- |
| **A（最小，够打补丁）** | `gpui-pre` + `gpui-pre-windows` | 2 | 198 | ≈ 9.0 MB |
| **B（推荐，Windows 全量）** | A + `gpui-pre-platform` + 9 个 `gpui-pre-*` 支持 crate + ztracing 两个 | 15 | 308 | ≈ 10.1 MB |
| **C（你字面要求的“gpui-kit 也放入”）** | B + `gpui-kit` + `gpui-base` + `gpui-component` + `gpui-component-macros` + `gpui-kit-assets` | 20 | 2753 | ≈ 22.0 MB |

（`gpui-fast` 200 文件 / 5.35 MB + `gpui-pre-reqwest` 83 文件 不需要。）

关键点：`gpui-kit` 只依赖 `gpui`（即 `gpui-pre =0.3.14`）的**超集 API**。因此 **B 档 + registry 版 gpui-kit 也能正常工作**；把 gpui-pre 换成我们打了补丁的本地副本，不会破坏 gpui-kit。

## 3. 落地方式（不改 249 个 manifest）

把源码目录放到 `crates/` 下（保留 registry 源里的 Cargo.toml / LICENSE / README）：

```
crates/
  gpui-pre/                  # 0.3.14
  gpui-pre-windows/          # 0.3.14
  gpui-pre-platform/         # 0.3.14
  gpui-pre-macros/           # ...
  gpui-pre-collections/
  gpui-pre-shared-string/
  gpui-pre-sum-tree/
  gpui-pre-util/
  gpui-pre-refineable/
  gpui-pre-derive-refineable/
  gpui-pre-http-client/
  gpui-pre-scheduler/
  gpui-pre-bench-metrics/
  gpui-pre-ztracing/
  gpui-pre-ztracing-macro/
  # C 档再加：
  gpui-kit/ gpui-base/ gpui-component/ gpui-component-macros/ gpui-kit-assets/
```

根 `Cargo.toml`：

```toml
[workspace]
# 与 fundamental 同样的处理：不并入根 workspace（保持 265 成员不变）
exclude = ["crates/fundamental", "crates/gpui-pre", "crates/gpui-pre-windows", "..."]

[patch.crates-io]
gpui-pre = { path = "crates/gpui-pre" }
gpui-pre-windows = { path = "crates/gpui-pre-windows" }
gpui-pre-platform = { path = "crates/gpui-pre-platform" }
# ... 每个 vendor 的 crate 一条
gpui-kit = { path = "crates/gpui-kit" }   # 仅 C 档
```

为什么用 `[patch]` 而不是改 249 个 manifest：

- 现状：249 个 manifest 写的是 `gpui = { package = "gpui-pre", version = "=0.3.14" }`；
- `[patch.crates-io]` 会把这些全部重定向到本地路径，**版本号保持 0.3.14 / 0.11.0 即可**；
- 被 patch 的 crate 之间也是 `=0.3.14` 的精确依赖，同样会被 patch 解析到本地副本（这一点需要在 `cargo metadata` 里验证，见第 6 节）。

需要 `exclude` 的原因：放在 workspace 根下的 path 包会被 Cargo 自动吸成成员；排除后它们保持独立，不改变 265 成员、`cargo fmt --all`、`check-octos-untouched` 等既有约束。

## 4. 与 EW GIS 提效的关系

vendor 之后就能落地之前分析的 309 行补丁（`536...`？不，是 `c90cf84 修复刷新频率` 一侧）：

| 改动 | 行数 | 可移植性（已核对） |
| --- | --- | --- |
| `gpui/src/elements/surface.rs` | +10/−2 | 与 gpui-pre 0.3.14 **零差异** |
| `gpui/src/scene.rs` | +25 | 手工落点（`ExternalSurface` 结构 + `PaintSurface.external`） |
| `gpui/src/window.rs` | +28 | 手工落点（`paint_external_surface`） |
| `gpui_windows/src/directx_renderer.rs` | +196 | 与 gpui-pre-windows 0.3.14 仅 **2 行**漂移 |
| `gpui_windows/src/shaders.hlsl` | +40 | **零差异** |

另外还需要：恢复 `crates/ewfuse/src/zed/ew_gis.rs`、`renderer.rs` 的 shared 分支，`ew_gis` 依赖加 `features = ["host-shared"]`。完成后日志会从 `CPU readback` 变成 `presenting through a shared D3D12 texture`。

## 5. 三条路线对比

| 路线 | 做法 | 体积 | 风险 | 工作量 |
| --- | --- | --- | --- | --- |
| **B（推荐）** | vendor gpui-pre 全家（Windows 15 个），gpui-kit 继续用 registry | +10 MB | 低-中 | 0.5 天 |
| **C（你的字面要求）** | B + gpui-kit/base/component/macros/assets | +22 MB | 低-中 | +0.5 天 |
| 0（最省） | 先删掉未使用的 `gpui-kit` 依赖（`crates/ewfuse/Cargo.toml` 一行），再只做 B | +10 MB | 低 | 更少 |

补充：`gpui-kit` 当前没有任何 `gpui_kit::` 使用点，且默认 features 会拉入 `gpui-base`（236 文件）+ `gpui-component`（291 文件）+ `gpui-kit-assets`（1849 文件）。如果近期不打算用它，**先删依赖**比 vendor 更划算；如果后面要用，再按 C 档放进 `crates/`。

## 6. 验证清单（实施时）

| 检查 | 期望 |
| --- | --- |
| `cargo metadata --offline` | 所有被 patch 的包 source 变成 `path+file:///.../crates/gpui-pre` 等 |
| `cargo build -p ewfuse --offline` | 通过，0 新增 warning |
| 启动主界面 + `ZED_EW_GIS_OPEN=1` | 正常；应用 309 行补丁后日志出现 shared D3D12 |
| `check-octos-untouched.ps1` | 仍 265 成员、单一 workspace（vendor 目录已在 exclude 例外中） |
| `cargo fmt --all` | 不触碰 vendor 目录（非成员） |
| 许可证 | 每个 vendor 目录保留 LICENSE；新增 `docs/THIRD-PARTY-NOTICES.md` |

## 7. 风险

1. **`[patch]` 作用域**：被 exclude 的 patched crate 内部依赖是否都走本地 patch，需要在 `cargo metadata` 验证；若不行，退化为把这些 crate 设为成员（成员数 +15/20）。
2. **gpui-pre-windows 的 windows feature 集**：共享纹理补丁需要 D3D11 共享资源相关 API（`OpenSharedResource1` 等），可能需要给 vendor 的 `Cargo.toml` 补 features；zed 侧的补丁已证明这些 features 在 0.62 可用。
3. **上游升级成本**：以后升级 gpui-kit/gpui-pre 时，需要重新拷贝源码并重放补丁；补丁本身要落进 `crates/desktop/patches/`。
4. **构建时间**：首次会重编 gpui 及其下游（约 10–20 分钟），之后增量正常。

## 8. 建议

1. 先确认 `gpui-kit` 是否真的要用：不用就先删依赖（零成本）；
2. 要做 EW GIS 零拷贝：走 **B 档**（gpui-pre 全家 vendor 到 `crates/` + `[patch.crates-io]`），gpui-kit 暂留 registry；
3. 若你确实要把 gpui-kit/base/component 也纳入仓库维护，再升级到 **C 档**（+5 个 crate、+12 MB）。

> 另注：当前工作区里 `crates/fundamental` 还有一组**未提交**的更新（`labels.rs`、`text.rs`、`scene/plot/*` 等 17 个新文件，来自 zed@540284a2 的“优化标绘显示”）。HEAD 里的 fundamental 是较早版本；上面的性能结论基于工作区版本。是否要把这组更新提交，等你确认（不影响本方案）。
