# 能否同步 zed@540284a2 的 EW GIS 显示效率改动（分析，未改代码）

> 目标提交：`https://github.com/rzhangjing/zed` 的 **`540284a27f932afdc5aa206f887bf737dd932a2d`**
> 结论：**“标绘优化”已经在当前项目里；“刷新频率（零拷贝共享纹理）”没有同步，且需要改 gpui 才能同步。**

## 1. 这个提交其实是一个合并，包含两条独立改动

```
540284a27  Merge branch 'main' of https://github.com/rzhangjing/zed
├─ c90cf84  修复刷新频率      ← 第一父
└─ e86df7f  优化标绘显示      ← 第二父
```

| 对照 | 内容 | 涉及范围 |
| --- | --- | --- |
| `c90cf84..540284a27`（相对第一父） | **优化标绘显示** | 36 个文件，全部在 `crates/fundamental/ew_gis/**`（scene/plot、labels、text、pipelines、shaders、camera、viewer） |
| `e86df7f..540284a27`（相对第二父） | **修复刷新频率** | `crates/gpui`（surface/scene/window）、`crates/gpui_windows`（directx_renderer + shaders.hlsl）、`crates/zed`（ew_gis host + Cargo）、`crates/fundamental/ew_gis/src/gpu/shared.rs` |

## 2. 当前项目状态

### 2.1 标绘优化：已同步 ✅

`crates/fundamental` 是从 `E:\Rust\zed`（HEAD 正是 `540284a27`）整体拷贝的。
实测两边 **135 个文件完全一致**（除 target）——也就是说 `优化标绘显示` 的全部改动（含
`scene/plot/element.rs`、`labels.rs`、`text.rs`、`text_pass.rs`、各 shader、camera 等）当前项目**已经具备**。

当前 debug 构建实测（`ZED_EW_GIS_OPEN=1`，1920×1080 请求）：

```
[ew-gis] headless viewer started: 1920x1080
[ew-gis] 11.9 fps: internal scale 0.75 -> 1440x810
[ew-gis] 35.8 fps: internal scale 0.50 -> 960x540
[ew-gis] 960x540 (scale 0.50): frames 301-600 in 7.65 s (39.2 fps presented, last render+readback 3.20 ms)
[ew-gis] 960x540 (scale 0.50): frames 601-900 in 7.66 s (39.2 fps presented, last render+readback 1.90 ms)
```

即：**渲染本身约 2–3 ms**，瓶颈已经不在标绘，而在 **CPU 回读 + 上传**（`render_rgba()` 的
`copy_texture_to_buffer` + `map_async` + `poll(wait)` + BGRA 交换 + atlas 上传）。

### 2.2 刷新频率修复（零拷贝）：未同步 ❌

`修复刷新频率` 这条改动是“**wgpu(D3D12) 渲染 → 共享 NT 句柄 + 共享 fence → gpui 的 D3D11 渲染器直接合成**”，
CPU 完全不参与。它需要 zed 在这几处新增的代码：

| 文件 | 改动量 | 当前项目状态 |
| --- | --- | --- |
| `crates/gpui/src/elements/surface.rs` | +10 / -2 | ❌ 没有（gpui 是 crates.io `gpui-pre 0.3.14`） |
| `crates/gpui/src/scene.rs` | +25（`ExternalSurface` 结构 + `PaintSurface.external` 字段） | ❌ |
| `crates/gpui/src/window.rs` | +28（`Window::paint_external_surface`） | ❌ |
| `crates/gpui_windows/src/directx_renderer.rs` | +196（导入共享纹理、fence 等待、合成管线） | ❌ |
| `crates/gpui_windows/src/shaders.hlsl` | +40（surface 顶点/像素着色器） | ❌ |
| `crates/zed/src/zed/ew_gis.rs` | +294 | ⚠️ 有对应文件，但**我们拷贝后删掉了 shared 分支**（586 行 vs zed 624 行） |
| `crates/zed/src/zed/ew_gis/renderer.rs` | +569 | ⚠️ 同上（545 行 vs 650 行） |
| `crates/fundamental/ew_gis/src/gpu/shared.rs` | +341 | ✅ 文件在（随 fundamental 拷贝），但 feature `host-shared` 未启用、未参与编译 |
| `crates/zed/Cargo.toml` | `ew_gis` 加 `features = ["host-shared"]` | ❌（我们当前是无 feature 依赖） |

**为什么当初删掉**：本项目的 gpui 是 crates.io 的 `gpui-pre 0.3.14`，它的
`gpui::surface` 只在 macOS/iOS 存在，没有 `ExternalSurface`。已确认 crates.io 上
`gpui-pre` 最高就是 **0.3.14**（本地 index 缓存列出的版本为 0.3.0–0.3.14），没有更新的发布版可用。

## 3. 同步可行性：可以，但需要给 gpui 打补丁

对 `gpui-pre 0.3.14` / `gpui-pre-windows 0.3.14` 与 zed@`e86df7f`（打补丁前的基线）做了逐文件对比：

| 文件 | zed 基线行数 | gpui-pre 0.3.14 行数 | 差异行数 | 补丁可移植性 |
| --- | --- | --- | --- | --- |
| `elements/surface.rs` | 114 | 114 | **0** | ✅ 可直接应用 |
| `scene.rs` | 1179 | 1375 | 210 | ⚠️ 手工落点（新增 struct + 字段，位置明确） |
| `window.rs` | 10035 | 10212 | 295 | ⚠️ 手工落点（新增一个方法） |
| `gpui_windows/directx_renderer.rs` | 1905 | 1907 | **2** | ✅ 补丁几乎可直接应用（`import_surface` / `SurfacePipeline` / `draw`） |
| `gpui_windows/shaders.hlsl` | 1185 | 1185 | **0** | ✅ 可直接应用 |

依赖版本也对得上：

- 两边都是 `windows 0.62`（`ID3D12Resource` / `ID3D12Fence` 类型一致）；
- 共享纹理跨 API 传递用的是 **裸 HANDLE + fence 值**（`ExternalSurface { texture: isize, fence: isize, ... }`），
  不共享 wgpu 类型，所以 ew_gis 的 git wgpu 30 与 gpui-pre 的 registry wgpu 30.0.1 不需要统一。

### 推荐方案 A：vendor + patch `gpui-pre` 与 `gpui-pre-windows`

1. 把 `gpui-pre 0.3.14`、`gpui-pre-windows 0.3.14` 从 registry 缓存复制到 `vendor/gpui-pre*`；
2. 在根 `Cargo.toml` 增加：
   ```toml
   [patch.crates-io]
   gpui-pre = { path = "vendor/gpui-pre" }
   gpui-pre-windows = { path = "vendor/gpui-pre-windows" }
   ```
3. 把 `修复刷新频率` 的 4 处 gpui 改动移植进 vendor 副本（约 309 行；surface/hlsl 零漂移、renderer 仅 2 行漂移）；
4. 恢复 `crates/ewfuse/src/zed/ew_gis.rs`、`ew_gis/renderer.rs` 的 shared 分支（可直接用 `E:\Rust\zed` 的版本覆盖，
   再按我们的 crate 路径改 `crate::` 引用）；
5. `crates/ewfuse/Cargo.toml`：`ew_gis = { path = "../fundamental/ew_gis", features = ["host-shared"] }`；
6. 验证：`cargo build -p ewfuse` → `ZED_EW_GIS_OPEN=1` → 日志出现
   `[ew-gis] presenting through a shared D3D12 texture at …`，且不再自适应降到 960×540，帧率接近 60fps。

**工作量**：0.5–2 天（取决于 scene.rs/window.rs 落点是否顺利）；**风险**：中（gpui 核心 patch 可能影响其它 UI；
vendor 后与 crates.io 版本分叉，需要长期维护）。

### 方案 B：把 gpui 换回 zed 本地 crate

直接用 `E:\Rust\zed` 的 `crates/gpui`、`crates/gpui_windows`（以及配套的 gpui_platform 等）替换 `gpui-pre`。
能拿到全部上游修复，但这是把整个"换底"方案推翻（12 个 gpui 相关 crate + 219 个 zed crate 的依赖全部改回路径依赖），
工作量和风险都远大于方案 A。

### 方案 C：不动 gpui，只优化 CPU 回读路径

保持现状，靠已同步的标绘优化 + release 构建；可再调 `min_scale`/`max_pixels`（目前 0.50 / 960×540 是自适应结果）。
零风险，但无法突破 CPU 回读 + 上传的带宽上限（当前 debug 约 39 fps；release 估计 50–60 fps，但分辨率仍受限）。

## 4. 建议

- 如果目标只是“标绘更快”——**已经达成**（`优化标绘显示` 已在项目里）。
- 如果要“1920×1080 满分辨率 60fps、CPU 不参与合成”——需要方案 A：给 `gpui-pre` 打共享纹理补丁。
  由于 `surface.rs`/`shaders.hlsl` 零漂移、`directx_renderer.rs` 仅 2 行漂移，**移植难度比预期低**，建议先做。

## 5. 验证清单（方案 A 完成后）

| 检查 | 期望 |
| --- | --- |
| `cargo build -p ewfuse` | 通过，0 新增 warning |
| 启动 `ZED_EW_GIS_OPEN=1` | 日志出现 `shared D3D12 texture`，无 `CPU readback` 回退 |
| 帧率日志 | 1920×1080 下接近 60fps，不再降到 960×540 |
| 主界面其它窗口 | 正常渲染（gpui patch 不影响普通 UI） |
| 失败回退 | 移除 `[patch]` 与 `host-shared`，恢复我们当前的 shared-strip 版 host 文件 |
