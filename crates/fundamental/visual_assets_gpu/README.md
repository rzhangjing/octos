# visual_assets_gpu

原生 `wgpu` 3D 渲染层；不使用 WebGL、WebGPU 浏览器 API 或 Node.js。

## 内容

- `SceneRenderer`：可复用的无窗口 wgpu 渲染器。
- 6 个程序化三维场景：`smart-city`、`smart-park`、`smart-energy`、`aerospace-ops`、`ai-compute`、`cyber-sec`。
- 每个场景使用 ray-marched SDF 灯光与主题配色，由 WGSL 着色器渲染。
- 输出 RGBA8 像素或 PNG 字节，可直接交给 GPUI `ImageFormat::Png`。

## 使用

```rust
use visual_assets::ThemeId;
use visual_assets_gpu::{SceneId, ScenePalette, SceneRenderer, PREVIEW_HEIGHT, PREVIEW_WIDTH};

let renderer = SceneRenderer::new()?;
let palette = ScenePalette::from_theme(ThemeId::CampusJade.theme());
let png = renderer.render_png(
    SceneId::SmartCity,
    palette,
    PREVIEW_WIDTH,
    PREVIEW_HEIGHT,
)?;
```

环境没有可用 GPU 适配器时，`SceneRenderer::new()` 返回 `RenderError::Adapter`，客户端适配层会显示降级提示。

## 验证

```bash
cargo run --offline -p visual_assets_gpu --example render_scenes -- visual_assets_scenes
cargo test --offline -p visual_assets_gpu
cargo test --offline -p visual_assets_gpu -- --ignored
```
