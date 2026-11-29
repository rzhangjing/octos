# C 方案详细实施计划：把 gpui-kit 与 gpui-pre 全家 vendor 到 `crates/`

> 状态：**待你审阅，尚未改动任何代码**。
> 目标：`gpui-kit` 及其依赖的 gpui 实现（`gpui-pre` 系列）在仓库内有一份可修改源码，
> 通过 `[patch.crates-io]` 让现有 249 个 manifest 无需改动即可使用本地副本；
> 之后在这份源码上落地 zed@`540284a2` 的 **EW GIS 共享纹理（零拷贝）** 优化。

## 0. 前置确认（需要你拍板）

| # | 决策点 | 建议 |
| --- | --- | --- |
| D1 | vendor 目录放哪：`crates/<crate>/` 还是 `crates/vendor/<crate>/` | 建议 `crates/vendor/`（与 265 成员区分清晰，exclude 一条通配；用户说“crate 下”，两者都在 crates 下） |
| D2 | C 档范围：是否包含 `gpui-base` / `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` | 若短期只改 gpui 与 gpui-kit，可先只 vendor **gpui-kit + gpui-pre 全家**（C-lite，约 370 文件/11 MB）；完整 C 档 20 个 crate / 2753 文件 / 22 MB |
| D3 | 是否同批落地 EW GIS 共享纹理补丁（Phase 2） | 建议分两个 PR：Phase 1 先只做 vendor（行为不变、可验证），Phase 2 再改 gpui + host |
| D4 | 是否先把工作区里 `crates/fundamental` 的 28 个未提交变更提交 | 建议先提交，作为本计划的干净基线 |

## 1. 范围与体积（本机 registry 实测）

### 1.1 gpui-pre 全家（Windows 构建必需）

| crate | 版本 | 文件 | 体积 |
| --- | --- | --- | --- |
| gpui-pre | 0.3.14 | 170 | 8.36 MB |
| gpui-pre-platform | 0.3.14 | 10 | 0.29 MB |
| gpui-pre-windows | 0.3.14 | 28 | 0.63 MB |
| gpui-pre-macros | 0.3.14 | 21 | 0.15 MB |
| gpui-pre-collections | 0.3.14 | 8 | 0.03 MB |
| gpui-pre-shared-string | 0.3.14 | 6 | 0.02 MB |
| gpui-pre-sum-tree | 0.3.14 | 9 | 0.14 MB |
| gpui-pre-util | 0.3.14 | 7 | 0.04 MB |
| gpui-pre-refineable | 0.3.14 | 6 | 0.02 MB |
| gpui-pre-derive-refineable | 0.3.14 | 6 | 0.03 MB |
| gpui-pre-http-client | 0.3.14 | 7 | 0.05 MB |
| gpui-pre-scheduler | 0.3.14 | 10 | 0.13 MB |
| gpui-pre-bench-metrics | 0.3.14 | 6 | 0.11 MB |
| gpui-pre-ztracing | 0.3.14 | 8 | 0.05 MB |
| gpui-pre-ztracing-macro | 0.3.14 | 6 | 0.01 MB |
| **小计** | | **308** | **≈10.1 MB** |

### 1.2 gpui-kit 集群（完整 C 档）

| crate | 版本 | 文件 | 体积 | 说明 |
| --- | --- | --- | --- | --- |
| gpui-kit | 0.11.0 | 60 | 1.10 MB | 入口，依赖上面全家 |
| gpui-base | 0.11.0 | 236 | 5.49 MB | kit 基础层 |
| gpui-component | 0.11.0 | 291 | 4.41 MB | 60+ 组件 |
| gpui-component-macros | 0.11.0 | 9 | 0.03 MB | 组件宏 |
| gpui-kit-assets | 0.11.0 | 1849 | 0.94 MB | 图标/字体资源（文件数大头） |
| **小计** | | **2445** | **≈11.9 MB** |

**合计**：20 个 crate、2753 个文件、约 22 MB（不含 target）。

不 vendor：
- `gpui-fast`（200 文件 / 5.35 MB，feature 未启用）；
- `gpui-pre-apple/ios/linux/macos/web/wgpu`（非 Windows 目标；如需交叉编译再加，124 文件 / 3.4 MB）；
- `gpui-pre-reqwest`（gpui-kit-assets 的依赖，保持 registry）；
- 所有第三方依赖（windows 0.62/0.58、image、wgpu、syntect 等）保持 crates.io。

许可证：全部 Apache-2.0（`gpui-pre`、`gpui-kit`、`gpui-base`、zed gpui 均已确认），每个 vendor 目录保留 `LICENSE-APACHE`/`LICENSE`；另加 `docs/THIRD-PARTY-NOTICES.md` 记录来源与版本。

## 2. 目录与 Cargo 配置

```
crates/
  vendor/                      # D1 建议位置
    gpui-pre/                  # 0.3.14
    gpui-pre-platform/
    gpui-pre-windows/
    gpui-pre-macros/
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
    gpui-kit/
    gpui-base/
    gpui-component/
    gpui-component-macros/
    gpui-kit-assets/
```

### 2.1 根 `Cargo.toml`

```toml
[workspace]
resolver = "2"
# fundamental 保留自己的 workspace 根；gpui vendor 目录不并入成员（保持 265 成员）
exclude = [
    "crates/fundamental",
    "crates/vendor",
]

[patch.crates-io]
gpui-pre = { path = "crates/vendor/gpui-pre" }
gpui-pre-platform = { path = "crates/vendor/gpui-pre-platform" }
gpui-pre-windows = { path = "crates/vendor/gpui-pre-windows" }
gpui-pre-macros = { path = "crates/vendor/gpui-pre-macros" }
gpui-pre-collections = { path = "crates/vendor/gpui-pre-collections" }
gpui-pre-shared-string = { path = "crates/vendor/gpui-pre-shared-string" }
gpui-pre-sum-tree = { path = "crates/vendor/gpui-pre-sum-tree" }
gpui-pre-util = { path = "crates/vendor/gpui-pre-util" }
gpui-pre-refineable = { path = "crates/vendor/gpui-pre-refineable" }
gpui-pre-derive-refineable = { path = "crates/vendor/gpui-pre-derive-refineable" }
gpui-pre-http-client = { path = "crates/vendor/gpui-pre-http-client" }
gpui-pre-scheduler = { path = "crates/vendor/gpui-pre-scheduler" }
gpui-pre-bench-metrics = { path = "crates/vendor/gpui-pre-bench-metrics" }
gpui-pre-ztracing = { path = "crates/vendor/gpui-pre-ztracing" }
gpui-pre-ztracing-macro = { path = "crates/vendor/gpui-pre-ztracing-macro" }
gpui-kit = { path = "crates/vendor/gpui-kit" }
gpui-base = { path = "crates/vendor/gpui-base" }
gpui-component = { path = "crates/vendor/gpui-component" }
gpui-component-macros = { path = "crates/vendor/gpui-component-macros" }
gpui-kit-assets = { path = "crates/vendor/gpui-kit-assets" }
```

要点：
- 版本号必须保持 `0.3.14` / `0.11.0`（所有依赖都是精确 `=x.y.z`）；
- 249 个 manifest 的 `gpui = { package = "gpui-pre", version = "=0.3.14" }` 一行不改；
- 已验证（临时沙箱）`exclude` + `[patch]` 组合可用，且被 patch 的 crate 之间的互相依赖**也会解析到本地副本**（用 `proc-macro2` + `unicode-ident` 做了链路验证）。

### 2.2 复制与清理规则

从 `%USERPROFILE%\.cargo\registry\src\index.crates.io-*\` 复制 `<crate>-<version>`：

- 保留：`Cargo.toml`、`build.rs`、`src/**`、`LICENSE*`、`README*`；
- 删除：`Cargo.lock`、`.cargo-ok`、`.cargo_vcs_info.json`、`Cargo.toml.orig`（避免误认子 workspace 锁、减小体积）；
- 写一个可重复执行的 `crates/desktop/scripts/vendor-gpui.ps1`（从 registry 缓存复制 + 清理 + 校验 sha256），便于以后升级版本时重放。

### 2.3 需要记录到 patches/ 的内容

- `patches/0049-vendor-gpui-kit.md`：vendor 的 crate 列表、版本、来源（crates.io）、目录、patch 表；
- 后续 Phase 2 的 gpui 补丁单独成文，便于升级时重放。

## 3. 分阶段执行

### Phase 0：基线准备（约 0.5 小时）

1. 提交工作区未提交的 `crates/fundamental` 变更（D4），保证干净基线；
2. 新建分支 `gpui-vendor`；
3. 记录当前基线：`cargo build -p ewfuse` 通过、EW GIS 可用（CPU 回读路径）、`dist/` release 包不动；
4. 磁盘检查（当前 E: 剩余 109.7 GB，足够）。

**验收**：`git status` 干净、基线构建通过。

### Phase 1：vendor + patch 接入（约 2–3 小时，含一次重编译）

1. 运行 `vendor-gpui.ps1` 复制 20 个 crate（C-lite 则 16 个）；
2. 根 `Cargo.toml` 增加 `exclude` 与 `[patch.crates-io]`；
3. `cargo metadata --offline` 检查：
   - 20 个包 `source` 为 `null`（path）；
   - `workspace_members` 仍为 265；
4. `cargo build -p ewfuse --offline`（首次会重编 gpui 及其下游，预计 10–25 分钟）；
5. 启动冒烟：主界面、`ZED_EW_GIS_OPEN=1`、`ZED_MODELTEST_OPEN=1`；
6. 运行 `check-octos-untouched.ps1`、`vendor-zed.ps1 -Mode Check`（应不受影响）。

**验收**：构建 0 warning；三个窗口正常；metadata 源为 path；成员数 265；检查脚本全绿。
**失败回退**：删除 `crates/vendor`、移除 `[patch]`/`exclude` 两项、`git checkout Cargo.lock`。

### Phase 2：EW GIS 共享纹理补丁（约 0.5–1.5 天）

1. 在 `crates/vendor/gpui-pre` 落 3 处：
   - `src/elements/surface.rs`：`SurfaceSource::External(ExternalSurface)` + `From` + Windows 分支 `window.paint_external_surface(bounds, *frame)`；
   - `src/scene.rs`：`ExternalSurface { texture: isize, fence: isize, ack_fence: isize, fence_value: u64, generation: u64 }` + `PaintSurface.external`；
   - `src/window.rs`：`paint_external_surface(bounds, frame)`。
2. 在 `crates/vendor/gpui-pre-windows` 落 2 处：
   - `src/directx_renderer.rs`：`import_surface` / `SurfaceImport` / `SurfaceParams` / `SurfacePipeline::new` / `draw` + `Primitive::Surface` 分支；
   - `src/shaders.hlsl`：surface 顶点/像素着色器。
   - 已核对：`gpui-pre-windows` 的 `windows` features 是 zed 侧的**超集**（26 ⊆ 41），D3D11/DXGI 共享资源 API 可用，无需改 features。
3. 恢复 host：
   - `crates/ewfuse/src/zed/ew_gis.rs`、`ew_gis/renderer.rs` 用 `E:\Rust\zed` HEAD（540284a2）的版本覆盖（重新带回 shared 分支）；
   - `crates/ewfuse/Cargo.toml`：`ew_gis = { path = "../fundamental/ew_gis", features = ["host-shared"] }`。
4. 构建 + 验证：
   - 日志出现 `[ew-gis] presenting through a shared D3D12 texture at …`；
   - 1920×1080 下不再自适应降到 960×540，帧率接近 60fps；
   - 主界面/Model Test 不受影响；
   - 与 Phase 0 基线对比 FPS（CPU 回读 vs 共享纹理）。

**验收**：共享纹理日志出现、满分辨率高帧率、截图对比。
**失败回退**：host 两文件恢复为当前 CPU 回读版本、`ew_gis` 去掉 `host-shared`；vendor 本身可保留（不影响功能）。

### Phase 3：收尾（约 2–4 小时）

1. `cargo build`（全 workspace）0 warning；
2. `check-octos-untouched.ps1`、`vendor-zed.ps1 -Check`；
3. release 构建 + 打包（`package-ewfuse.ps1 -Release`，约 20 分钟，视需要）；
4. 文档：`patches/0049-vendor-gpui-kit.md`、`patches/0050-ew-gis-shared-texture.md`、`docs/THIRD-PARTY-NOTICES.md`；
5. 提交（按 Phase 拆 2–3 个提交）。

## 4. 风险与缓解

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| `[patch]` 只覆盖部分依赖树 | 构建仍拉 registry 版本 | `cargo metadata` 校验 20 个包 source=null；`cargo tree --locked` 抽查 |
| gpui-pre 与 zed@e86df7f 在 `scene.rs`/`window.rs` 有 210/295 行漂移 | 手工落点出错 | 按方法粒度移植，每步 `cargo check -p gpui-pre`；补丁记录到 patches/ |
| gpui-pre-windows 渲染器结构差异 | DirectX 导入代码放不进去 | 已核对仅 2 行漂移；如仍失败，先只合入场景/窗口层，渲染器单独适配 |
| 首次全量重编 | 10–25 分钟构建 | 接受；增量后正常 |
| vendor 版本升级需重放补丁 | 维护成本 | `vendor-gpui.ps1` + patches/ 记录 diff，升级时按文档重放 |
| gpui-kit 目前无任何使用点 | 白白编译 2400+ 文件 | 若确认不用，可另做一个小 PR 删除依赖；不影响本计划 |

## 5. 里程碑与工作量

| 阶段 | 内容 | 预计 |
| --- | --- | --- |
| Phase 0 | 基线、分支、提交 fundamental | 0.5 h |
| Phase 1 | vendor + patch 表 + 构建验证 | 2–3 h |
| Phase 2 | 共享纹理补丁 + host 恢复 + FPS 验证 | 0.5–1.5 天 |
| Phase 3 | 全量构建、检查、release/打包、文档、提交 | 2–4 h |
| **合计** | | **1.5–2.5 天** |

## 6. 交付物

1. `crates/vendor/` 下 20 个 crate 源码（Apache-2.0，含 LICENSE）；
2. 根 `Cargo.toml` 的 `exclude` + `[patch.crates-io]`；
3. `crates/desktop/scripts/vendor-gpui.ps1`（可重放）；
4. EW GIS 共享纹理补丁（gpui-pre 3 处 + gpui-pre-windows 2 处）；
5. 恢复后的 host shared 分支 + `host-shared` feature；
6. 文档与 patches 记录、验证截图/日志。

## 7. 请审阅后确认

1. D1 目录位置：`crates/vendor/`（建议）还是 `crates/` 顶层？
2. D2 范围：完整 C（20 crate / 22 MB）还是 C-lite（gpui-kit + gpui-pre，16 crate / 11 MB）？
3. D3 节奏：Phase 1 与 Phase 2 分开提交/评审，还是一次完成？
4. D4 是否先提交 `crates/fundamental` 的未提交变更？
