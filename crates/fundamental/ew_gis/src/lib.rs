//! EW GIS：原生 `wgpu` WGS84 四叉树 LOD 地球。
//!
//! 本 crate 以库的形式提供，宿主可以嵌入手势/渲染逻辑，而不必启动独立的
//! `winit` 可执行程序：
//!
//! * [`viewer::Viewer`] 持有 GPU 设备、瓦片图集、3D 地球、矢量标绘、
//!   MVT 叠加层以及地球相机，并负责把一帧渲染到窗口表面
//!   （[`viewer::Viewer::render_to_view`]）或离屏纹理后回读
//!   （[`viewer::Viewer::render_rgba`]）。它不创建窗口，也从不启动 `winit`。
//! * [`app`] 是独立宿主：一个 `winit` 窗口、输入、HUD、脚本化验收动作，以及
//!   截图/基准测试的退出策略，内部驱动一个 [`viewer::Viewer`]。
//!
//! `cargo run -p ew_gis` 仍然会构建并运行由 `main.rs` 产生的可执行文件，而
//! `main.rs` 只负责 [`app::run`] 前后的参数/环境变量处理。
//!
//! 各子模块的职责边界见下方逐条说明；除 [`app`] 与 `main` 之外的模块都可
//! 在无窗口环境下单独使用。

/// 独立 `winit` 宿主：窗口创建、事件循环、输入路由、HUD 与退出策略。
pub mod app;
/// 矢量数据导入：GeoJSON / Shapefile 读取并转换成标绘图形。
pub mod data;
/// 宿主侧事件队列：`ViewerEvent` 及其推送/排空机制。
pub mod events;
/// 标绘文档导出（GeoJSON 序列化）。
pub mod export;
/// GPU 基础设置：设备/队列/表面、离屏帧目标、管线与纹理工具。
pub mod gpu;
/// 输入绑定、修饰键与手势契约。
pub mod input;
/// 纯数学层：相机、地理坐标、瓦片编号与 LOD 判定，不依赖 GPU。
pub mod math;
/// 可扩展的右键菜单核心：上下文、provider、解析与标绘命令。
pub mod menu;
/// 渲染层：把场景数据编码进命令缓冲区的各个 pass。
pub mod render;
/// 场景层：平面、地球、标绘、图标、标签与拾取（pick）的实现。
pub mod scene;
/// 离屏回读与 PNG 编码，供独立窗口的 `--screenshot` 和嵌入式宿主使用。
pub mod screenshot;
/// 文本排版与字形图集，用于标签、图标与屏幕空间装饰。
pub mod text;
/// 瓦片系统：在线/本地/程序化影像提供方、上传队列与图集页管理。
pub mod tiles;

/// 无窗口查看器：场景状态、输入处理与每帧渲染入口。
pub mod viewer;
