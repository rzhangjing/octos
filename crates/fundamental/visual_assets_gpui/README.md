# visual_assets_gpui

GPUI 原生客户端适配层，依赖 `visual_assets` 与 `visual_assets_gpu`。

## 内容

- `VisualAssetsGallery`：可复用的 GPUI 视图。
- 11 个分类标签：7 个组件分类、3 个标题分类、1 个 `3D 场景` 分类。
- 组件分类每页 9 个（3 × 3），标题分类每页 6 个（2 × 3），3D 场景一页 6 个（3 × 2）。
- 7 套主题切换。
- 全部 262 个组件、290 款标题和 6 个 wgpu 场景预览。

`visual_assets_gpui` 使用 `gpui::img` 和 `ImageFormat::Svg` 渲染全彩 SVG。GPUI 自带的 `gpui::svg()` 元素会将 SVG 转成 alpha mask，并用文字颜色着色，适合单色图标，不适合本库的多色素材。

## 使用

```rust
use gpui::AppContext as _;
use visual_assets_gpui::VisualAssetsGallery;

// 在 GPUI 窗口创建回调中：
let gallery = cx.new(|_| VisualAssetsGallery::new());
```

也可以指定初始主题：

```rust
use visual_assets::ThemeId;
use visual_assets_gpui::VisualAssetsGallery;

let gallery = cx.new(|_| VisualAssetsGallery::with_theme(ThemeId::CyberCyan));
```

`ewfuse` 的 `Help > Visual Assets Test` 窗口直接使用该视图；设置环境变量 `ZED_VISUAL_ASSETS_TEST_OPEN=1` 可在启动时打开。
可用 `ZED_VISUAL_ASSETS_TEST_TAB=scene`（或 `frame`、`chart`、`title-main` 等）把窗口启动到指定分类。

## 验证

```bash
cargo test --offline -p visual_assets_gpui
cargo clippy --offline -p visual_assets_gpui --all-targets -- -D warnings
```
