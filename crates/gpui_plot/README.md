# gpui_plot

`gpui_plot` 是一个面向 GPUI 的原生绘图库。

## 分层

```text
gpui_plot_core      数据模型、图元协议、坐标变换、Shape IR
gpui_plot           GPUI 渲染、交互、图例、页面布局、SVG/PNG/PDF 导出
gpui_plot_analysis  统计、拟合、信号处理、图像处理
gpui_plot_apps      Origin 风格分析 PlotApp 框架和内置 PlotApp
```

`gpui_plot_core`、`gpui_plot_analysis` 和 `gpui_plot_apps` 不依赖 GPUI。

## Plot 示例

```rust
use gpui_plot::{Line, Plot, PlotBounds, PlotPoint, PlotPoints};

let plot = Plot::new("example").build(|ui| {
    ui.set_bounds(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
    ui.line(Line::new(PlotPoints::from(vec![
        PlotPoint::new(0.0, 0.0),
        PlotPoint::new(10.0, 1.0),
    ])));
});
```

## DataPlot 示例

```rust
use std::sync::Arc;
use gpui_plot::{ColumnRole, DataPlot, DataTable, GraphType};

let table = Arc::new(
    DataTable::new("Book1")
        .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
        .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
);
let plot = DataPlot::new(GraphType::Line)
    .from_table(table)
    .try_into_plot()
    .unwrap();
```

## 多面板和共享 X 轴

```rust
use gpui_plot::{GraphPage, Legend, Plot, PlotBounds, Template};

let shared = Plot::shared_x_handle(PlotBounds::new(0.0, 10.0, 0.0, 1.0));
let top = Plot::new("top")
    .share_x(shared.clone())
    .legend(Legend::right());
let bottom = Plot::new("bottom")
    .share_x(shared)
    .legend(Legend::right());

let page = GraphPage::new()
    .template(Template::Grid {
        rows: 2,
        columns: 1,
    })
    .add_plot(top)
    .add_plot(bottom);
```

`GraphPage::link_x()` 可以自动为所有图层设置共享 X 轴。

## 3D 坐标轴

真实的 3D 图元（如 3D Scatter、Surface、Line、Bars、Ternary、Vector 等）会绘制
投影后的 X/Y/Z 坐标轴、刻度与轴名，并由 `Plot::axes` 控制显示和隐藏。
`Pie3D`、`Donut3D` 这类伪 3D 图不会绘制三维坐标轴；通过 `DataPlot` 构建时
也会关闭通用坐标轴。

## 图显区域对齐

图显区域对齐与共享 X 轴是两件事。图显区域对齐会取组内最大的左右留白，
使 Y 轴、图例占据不同宽度时，数据绘图区域仍然对齐：

```rust
let page = GraphPage::new()
    .template(Template::Grid {
        rows: 2,
        columns: 1,
    })
    .add_plot(top)
    .add_plot(bottom)
    .align_plot_areas();
```

独立 Plot 可以使用：

```rust
use gpui_plot::{Plot, PlotAreaAlignment};

let align = PlotAreaAlignment::shared();
let a = Plot::new("a").align_plot_area(align.clone());
let b = Plot::new("b").align_plot_area(align);
```

## 图例

- 默认位置为右侧停靠面板。
- 支持 `Legend::right()`、`Legend::left()`、`Legend::top()` 等位置。
- `Legend::width` 可固定图例区域宽度，否则根据图例符号和最长文本自动计算。
- 内容超过面板高度时显示滚动条。
- `Legend::show_controls(false)` 可关闭“全部显示 / 全部隐藏”按钮。

## 分析 App

```rust
use gpui_plot_apps::{AppRegistry, AppRunContext, PlotApp};
use gpui_plot::Project;

let mut registry = AppRegistry::with_builtins();
let mut context = AppRunContext::new(Project::new("Demo"));
registry.run("builtin.descriptive-statistics", &mut context).unwrap();
```

自定义 App 实现 `PlotApp` trait。

## 导出

`Plot::to_svg`、`Plot::to_png`、`Plot::to_pdf` 提供静态导出。
`GraphPage::to_svg` 可以将多面板页面导出为单页 SVG。

## 错误处理

图型构建、导出和文件读写统一返回 `PlotError`：

```rust
use gpui_plot::{DataPlot, GraphType, PlotError};

match DataPlot::new(GraphType::Line).try_into_plot() {
    Ok(plot) => { /* 使用 plot */ }
    Err(PlotError::Unsupported(message)) => eprintln!("不支持的图型：{message}"),
    Err(error) => eprintln!("构建失败：{error}"),
}
```

`PlotError` 区分 `Message`、`InvalidData`、`Unsupported`、`Io` 和 `Parse`，
并实现了 `Display` 和 `std::error::Error`。

## 开发检查

```bash
cargo fmt -p gpui_plot_core -p gpui_plot -p gpui_plot_apps -p gpui_plot_analysis -- --check
cargo clippy -p gpui_plot_core -p gpui_plot -p gpui_plot_apps -p gpui_plot_analysis --all-targets -- -D warnings
cargo test -p gpui_plot_core -p gpui_plot -p gpui_plot_apps -p gpui_plot_analysis
```
