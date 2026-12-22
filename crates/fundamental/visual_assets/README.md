# visual_assets

数据驱动的 Rust 视觉素材组件库首版，对应文章里的「素材组件库」：主题、组件目录、数据图表、加载/空状态、标题素材与组合大屏。输出为 HTML/SVG 片段，不绑定具体前端 UI 框架，可直接交给 Axum、Tauri/WebView，或后续接入 Dioxus/Leptos。

## 当前范围

- **7 套主题**：`ThemeId` 定义 CSS 变量，支持运行时切换 class。
- **34 个代表性 2D 组件变体**：
  - 6 个 Frame：切角、角标、光学准星、全息卡片、电路导轨、凹槽；
  - 5 个 Chart：面积、柱状、仪表、KPI 指标组、波形；
  - 4 个 Header、2 个 Section、4 个 Decoration；
  - 5 个 Loader、4 个 Empty、4 个 Title 样式。
- **4 个内置标题 SVG 样例**，并支持 `TitleLibrary::from_svg_dir` 加载自己的 SVG 标题素材。
- **6 个场景 ID 元数据**：智慧城市、智慧园区、智慧能源、航天测控、智算集群、网络安全。3D 渲染层暂未实现。
- **资产目录 JSON**：`catalog()` / `catalog_json()`。
- **页面组合**：`Header + Frame + Chart` 的 `Screen`，以及完整 HTML 文档 `Page`。
- **示例页面**：`examples/dashboard.rs`。

视觉素材参考自 [liushan-visual-assets](https://github.com/liushan-github/liushan-visual-assets)，但本 crate **没有复制原仓库的 262 个 React 组件或 290 款原始标题素材**；当前内置 SVG 标题是独立生成的示例，后续可在确认素材授权后通过资源包导入完整素材。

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

组件不是 262 个独立 Rust 类型，而是「配置 + 变体 + 通用渲染器」：

```text
FrameVariant / ChartVariant / ...
        ↓
Frame / Chart / Empty / ...
        ↓
HTML/SVG fragment
```

这使后续导入更多变体时主要增加变体描述和资源，而不是复制完整组件实现。组件输出中的用户文本统一经过 `escape_html`；`Frame::content` 等字段接收的是可信 HTML 片段。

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

## 后续阶段

1. 完整导入 262 个组件、290 款标题和 6 个 3D 场景（前提是素材授权明确）。
2. 增加 WebGL/WebGPU 3D 场景适配。
3. 增加 Dioxus/Leptos/Axum 适配层与交互式属性编辑器。
4. 增加按需资源包与 Skill 导出（属于文章里的 Skill 系统，独立于本组件库）。
