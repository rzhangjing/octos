//! GPU 子系统入口：设备上下文、每帧渲染目标、渲染管线与图集纹理。
//!
//! 这一层只负责 wgpu 资源的创建与生命周期，不包含任何场景语义；场景几何由
//! `scene` 模块提供，绘制顺序由 `render` 模块编排。所有子模块的公开类型都被
//! `lib.rs` 或查看器直接使用，因此这里的 `pub use` 是稳定的对外契约。

/// 设备/表面初始化：适配器选择、sRGB 交换链配置、无表面（离屏）模式。
pub mod context;
/// 每帧渲染目标：窗口深度缓冲，以及需要回读时的离屏颜色目标。
pub mod frame;
/// 渲染管线与 bind group 布局的集中定义地。
pub mod pipelines;
/// 通过共享 D3D12 纹理向宿主进程呈现帧（仅 Windows + `host-shared`）。
#[cfg(all(feature = "host-shared", target_os = "windows"))]
pub mod shared;
/// 固定尺寸的 RGBA8 纹理数组，用作瓦片 LRU 堆与第 0 层世界底图。
pub mod texture;

/// 重新导出设备上下文，避免调用方到处写 `context::GpuContext`。
pub use context::GpuContext;

/// 宿主通过共享纹理呈现时必须使用的后端。
///
/// `None` 表示"没有偏好"：宿主不在 Windows 上，或者它并不与本 crate 共享
/// 纹理。取值只在 Windows 上被限定为 DX12，因为共享句柄来自
/// `wgpu::hal::dx12`，换成 Vulkan 后同一块纹理无法被宿主的 D3D12 设备打开。
#[cfg(target_os = "windows")]
pub const HOST_SHARED_BACKENDS: Option<wgpu::Backends> = Some(wgpu::Backends::DX12);

/// 非 Windows 平台没有共享纹理通道，因此显式返回 `None`，让宿主自行选择后端。
#[cfg(not(target_os = "windows"))]
pub const HOST_SHARED_BACKENDS: Option<wgpu::Backends> = None;
