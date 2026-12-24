# visual_assets

数据驱动的 Rust 视觉素材组件库：主题、组件目录、数据图表、加载/空状态、标题素材、组合大屏，以及按完整分类数量原创生成的 262 个组件和 290 款标题。核心输出为 HTML/SVG 片段；原生客户端由 `visual_assets_gpui` 和 `visual_assets_gpu` 提供。

## 当前范围

- **7 套主题**：`ThemeId` 定义 CSS 变量，支持运行时切换 class。
- **34 个手工代表性的 HTML/SVG 组件变体**：
  - 6 个 Frame、5 个 Chart、4 个 Header、2 个 Section、4 个 Decoration、5 个 Loader、4 个 Empty、4 个 Title 样式。
- **完整 262 个原创组件**（`visual_assets::full`）：41 图表容器、32 数据图表、43 大标题、40 小标题、35 装饰、61 加载、10 空状态。
- **完整 290 款原创标题素材**：191 大标题、61 小标题、38 加框小标题。
- **6 个原生 wgpu 3D 场景**：智慧城市、智慧园区、智慧能源、航天测控、智算集群、网络安全。
- **4 个内置标题 SVG 样例**，并支持 `TitleLibrary::from_svg_dir` 加载自己的 SVG 标题素材。
- **原生 GPUI 客户端适配层**：`visual_assets_gpui::VisualAssetsGallery`，按分类分页浏览全部组件、标题和 3D 场景。
- **资产目录 JSON**：`catalog()` / `catalog_json()`。
- **页面组合**：`Header + Frame + Chart` 的 `Screen`，以及完整 HTML 文档 `Page`。
- **示例页面**：`examples/dashboard.rs`。

分类数量和功能规格参考 [liushan-visual-assets](https://github.com/liushan-github/liushan-visual-assets)。本 crate **没有复制原仓库的 React/TSX 组件、SVG 标题、JSON 或 PBR/地形资源**；`full` 模块中的 262 个组件和 290 款标题全部由 Rust 代码程序化原创重绘，视觉设计不保证与原仓库一致。

## 快速开始

```rust
use visual_assets::{Chart, ChartVariant, FrameVariant, Screen, ScreenModule, ThemeId};

let mut screen = Screen::new("园区运营监测").theme(ThemeId::CampusJade);
screen.modules.push(
    ScreenModule::new("今日人流趋势", Chart::new(ChartVariant::Area))
        .subtitle("URBAN TRAFFIC")
        .badge("LIVE")
        .frame(FrameVariant::Chamfer),
);

let html = screen.render_page();
assert!(html.contains("dv-theme-campus-jade"));
```

单独渲染一个容器：

```rust
use visual_assets::{Chart, ChartVariant, Frame, FrameVariant};

let html = Frame::new(FrameVariant::OpticGrid)
    .title("网关吞吐")
    .subtitle("EDGE GATEWAY")
    .badge("SYNC")
    .content(Chart::new(ChartVariant::Waveform).render())
    .render();
```

组件片段本身只返回 HTML/SVG；完整页面请使用 `Page`，或在宿主页面中同时引入 `BASE_CSS` 与 `all_themes_css()`。

生成自定义页面：

```rust
use visual_assets::{Page, ThemeId};

let html = Page::new("园区大屏")
    .theme(ThemeId::CampusJade)
    .body("<main class=\"dv-screen\">...</main>")
    .render();
```

主题切换由 CSS class 完成：

```rust
use visual_assets::{all_themes_css, ThemeId};

let css = all_themes_css();
let class = ThemeId::CampusJade.css_class();
```

## 组件模型

HTML/SVG 组合层不是 262 个独立 Rust 类型，而是「配置 + 变体 + 通用渲染器」：

```text
FrameVariant / ChartVariant / ...
        ↓
Frame / Chart / Empty / ...
        ↓
HTML/SVG fragment
```

这使后续导入更多变体时主要增加变体描述和资源，而不是复制完整组件实现。组件输出中的用户文本统一经过 `escape_html`；`Frame::content` 等字段接收的是可信 HTML 片段。

完整原创素材层使用 `FullComponent` / `FullTitle` 描述，并按分类索引生成：

```rust
use visual_assets::full::{components, titles};
use visual_assets::ThemeId;

assert_eq!(components().len(), 262);
assert_eq!(titles().len(), 290);
let theme = ThemeId::CampusJade.theme();
let first = components().into_iter().next().unwrap();
let svg = first.svg(theme);
assert!(svg.starts_with("<svg"));
```

每个 `FullComponent` 的 `svg(&Theme)` 返回独立 SVG 字符串，`FullTitle` 同样如此；客户端只需提供主题、分类和分页，无需浏览器或 Node.js。

## 标题素材

```rust
use visual_assets::TitleLibrary;

let library = TitleLibrary::builtin();
assert!(library.find("sample-aurora-ribbon").is_some());
let html = library.find("sample-aurora-ribbon").unwrap().render();
```

从目录加载：

```rust
use visual_assets::TitleLibrary;

let library = TitleLibrary::from_svg_dir("assets/titles").unwrap();
```

每个 `.svg` 文件名（去掉扩展名）作为素材 ID，文件内容原样嵌入输出。

完整的 290 款标题向量由 `full::titles()` 提供，分类数量为 191 / 61 / 38。旧的内置 4 个标题样例仍可用于 SSR 页面演示。

## 目录 JSON

```rust
let json = visual_assets::catalog_json().unwrap();
let value: serde_json::Value = serde_json::from_str(&json).unwrap();
assert!(value["components"].is_array());
```

## 示例与验证

```bash
cargo run -p visual_assets --example dashboard -- visual_assets_demo.html
cargo test --offline -p visual_assets
cargo clippy --offline -p visual_assets --all-targets -- -D warnings
cargo fmt -p visual_assets -- --check
```

示例会生成一个可独立打开的 HTML 页面，包含主题切换、代表性组件和图表组合。该页面使用系统字体，不依赖外部网络或 Node.js。

原生客户端适配层与 3D 渲染层：

```bash
cargo test --offline -p visual_assets_gpui
cargo test --offline -p visual_assets_gpu
cargo run --offline -p visual_assets_gpu --example render_scenes -- visual_assets_scenes
cargo test --offline -p visual_assets_gpu -- --ignored
```

`visual_assets_gpui` 已被 `ewfuse` 的 `Help > Visual Assets Test` 中文菜单窗口使用；它通过 GPUI 的 `ImageFormat::Svg` 渲染全彩 SVG（GPUI 的 `svg()` 元素本身是用于单色图标的 alpha mask 渲染器）。

## 后续阶段

1. 为 262 个组件增加可编辑的属性配置、真实数据绑定和可组合的子内容插槽。
2. 为 6 个 wgpu 场景增加相机交互、时间动画和实时参数面板。
3. 增加 Dioxus/Leptos/Axum 适配层与交互式属性编辑器。
4. 增加按需资源包与 Skill 导出（属于文章里的 Skill 系统，独立于本组件库）。
