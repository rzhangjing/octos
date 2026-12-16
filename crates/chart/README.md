# crates/chart

图表展示层，Windows 桌面端使用 GPUI + WebView2 + ECharts。

## crates

- `chart_core`：图表 ID、路由、主题、错误和数据引用。
- `chart_protocol`：GPUI 宿主与 WebView 页面的消息协议。
- `chart_spec`：ECharts option 构造。
- `chart_host`：GPUI/WebView2 宿主集成。
- `chart_data`：图表数据查询与适配。
- `chart_config`：图表运行时配置。

## web

`web/chart_page` 是独立的 Vite/TypeScript 前端项目：

```text
pnpm install
pnpm typecheck
pnpm build
```

构建产物为 `web/chart_page/dist`，由 `chart_host` 使用。

## Windows WebView2

`wry` 在 Windows 上需要运行时旁边存在 `WebView2Loader.dll`。`ewfuse` 的
`build.rs` 会从 `webview2-com-sys` 拷贝该 DLL 到当前构建目录
（例如 `target/debug/WebView2Loader.dll`）。如果手工复制，请保证 DLL 与
`ewfuse.exe` 在同一目录；同时系统仍需安装 WebView2 Runtime。

## 边界

- `chart_core`、`chart_protocol`、`chart_spec`、`chart_config` 不依赖 GPUI。
- `chart_data` 不依赖 WebView。
- 只有 `chart_host` 直接依赖 GPUI 和 WebView2。
- 一个 WebView2 页面承载图表路由和实例池，不为每个图表创建 WebView。
