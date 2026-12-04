//! EW GIS 第二阶段：独立的 `winit` 宿主。
//!
//! 场景、相机、输入状态与渲染器都位于库中的 [`ew_gis::viewer`]；本可执行文件
//! 只解析命令行与环境变量（经由 [`ew_gis::app::Config`]），然后运行 `winit`
//! 事件循环（[`ew_gis::app::run`]）。嵌入式宿主（例如 Zed 的 GPUI 窗口）链接
//! 的是库，永远不会走到这个文件。

/// 进程入口：初始化日志、解析配置、运行事件循环。
///
/// 日志级别来自 `RUST_LOG`，未设置时回退到 `ew_gis=info,wgpu_core=warn,
/// wgpu_hal=warn`——这保证正常运行只打印一行就绪信息，而 wgpu 内部的样板
/// 警告不会淹没验收输出。
///
/// 本函数返回 `()`：`main` 是进程边界，没有上层调用者可以处理错误，所以任何
/// 初始化/运行期失败都会记录日志、打印到 stderr，并以退出码 1 结束进程，方便
/// 脚本化验收按退出码判定失败。
fn main() {
    // `format_timestamp_millis` 让性能日志（帧耗时、重建耗时）能和外部采样
    // 工具的时间轴对齐。
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("ew_gis=info,wgpu_core=warn,wgpu_hal=warn"),
    )
    .format_timestamp_millis()
    .init();

    // 命令行参数优先于环境变量，具体合并规则在 `Config::from_args_and_env`。
    let config = ew_gis::app::Config::from_args_and_env();
    if let Err(error) = ew_gis::app::run(config) {
        // 同时走日志与 stderr：日志可能被宿主重定向，stderr 则总能出现在终端。
        log::error!("ew_gis exited with an error: {error}");
        eprintln!("ew_gis: {error}");
        std::process::exit(1);
    }
}
