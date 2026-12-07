//! wgpu 设备/表面的引导代码（wgpu 29）。
//!
//! 两个构造函数共用"适配器 + 设备"这一半逻辑：[`GpuContext::new`] 面向独立的
//! `winit` 窗口（交换链表面），[`GpuContext::new_headless`] 面向"离屏渲染后回读
//! 帧"的宿主（Zed GPUI 窗口）。表面及其配置都是可选的，因此本文件的每个方法在
//! 无头上下文上都是安全的。
//!
//! GPU 资源生命周期：`Instance` 与 `Adapter` 被保活到 `GpuContext` 析构（表面内部
//! 通过 `Instance` 派发，提前释放会让 `Surface` 悬空）；`Device`/`Queue` 由调用方
//! 长期持有。所有资源都在创建它们的线程上使用，因此本类型不实现 `Send`。

use std::sync::Arc;

use winit::dpi::PhysicalSize;
use winit::window::Window;

/// 设备初始化过程中的全部失败原因。
///
/// 每个变体都保留底层错误（`#[from]`），日志与用户提示可以直接打印出驱动给出
/// 的原始信息。错误类型不携带状态，因此可以安全地在构造失败后重试。
#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    /// 无法从窗口创建 wgpu 表面（平台句柄缺失或窗口已销毁）。
    #[error("could not create a wgpu surface: {0}")]
    Surface(#[from] wgpu::CreateSurfaceError),
    /// 没有与表面兼容的 GPU 适配器，或驱动拒绝提供。
    #[error("no compatible GPU adapter: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    /// 适配器存在但设备创建失败（通常是内存不足或特性不足）。
    #[error("could not create a wgpu device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    /// 表面的可用格式里没有任何 sRGB 变体：本 crate 的管线全部按 sRGB 编译，
    /// 无法在此表面上呈现，因此宁可报错也不做隐式格式转换。
    #[error("surface advertises no sRGB format")]
    NoSrgbSurfaceFormat,
}

/// 一个已初始化的 GPU 上下文：实例、适配器、设备/队列，以及可选的交换链表面。
///
/// 这个类型是"所有权根"：所有 wgpu 资源最终都派生自它的 `device`，因此它的生命
/// 周期必须覆盖整个查看器。它与具体的场景/瓦片无关，只关心"能不能画出东西"。
///
/// 不变量：
/// - `surface.is_some()` 与 `config.is_some()` 严格同步（二者同生同灭）；
/// - `width`/`height` 至少为 1，且与 `config` 的尺寸保持一致；
/// - `format` 是 sRGB 格式，离屏目标的颜色格式必须与之相同，才能复用同一批管线。
pub struct GpuContext {
    /// 必须活到表面析构；`Surface` 内部通过这个实例派发。
    ///
    /// 字段本身在设备创建后不再被读取，因此允许 `dead_code`——它的存在就是契约。
    #[allow(dead_code)]
    pub instance: wgpu::Instance,
    /// 选中的物理适配器。保留它是因为共享纹理路径需要回查后端类型与 PID。
    #[allow(dead_code)]
    pub adapter: wgpu::Adapter,
    /// 逻辑设备，所有资源分配都要经过它。
    pub device: wgpu::Device,
    /// 提交队列，所有 `write_buffer`/`write_texture`/`submit` 都走它。
    pub queue: wgpu::Queue,
    /// 交换链表面。无头上下文为 `None`，此时渲染到离屏目标
    /// （见 `screenshot::OffscreenTarget`）。
    pub surface: Option<wgpu::Surface<'static>>,
    /// 表面配置。当且仅当 `surface` 为 `None` 时它也是 `None`。
    pub config: Option<wgpu::SurfaceConfiguration>,
    /// 首选 sRGB 颜色格式。截图/离屏目标也使用它，这样同一批管线可以服务两种
    /// 渲染目标——格式不一致会让渲染通道校验直接失败。
    pub format: wgpu::TextureFormat,
    /// 当前逻辑宽度（物理像素），至少为 1。
    pub width: u32,
    /// 当前逻辑高度（物理像素），至少为 1。
    pub height: u32,
}

impl GpuContext {
    /// 创建一个向 `window` 的交换链呈现的上下文。
    ///
    /// 参数 `size` 是窗口的物理尺寸；内部会用 `max(1)` 消除最小化产生的 0。
    /// 流程：建实例 → 建表面 → 请求高性能适配器 → 请求设备/队列 → 选一个
    /// sRGB 表面格式 → 配置交换链。
    ///
    /// 呈现模式固定为 `AutoVsync`（跟随显示刷新，避免撕裂），帧延迟上限 2。
    /// 失败时返回 [`GpuError`]，不会留下半初始化的状态。
    pub async fn new(window: Arc<Window>, size: PhysicalSize<u32>) -> Result<Self, GpuError> {
        let instance = new_instance(wgpu::Backends::PRIMARY);
        let surface = instance.create_surface(window)?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await?;
        let (device, queue) = request_device(&adapter).await?;

        let caps = surface.get_capabilities(&adapter);
        // 优先取带 `_Srgb` 后缀的格式：颜色计算在线性空间完成，交换链再做
        // sRGB 编码，否则整幅画面会偏暗。没有任何 sRGB 格式时直接失败。
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::has_srgb_suffix)
            .ok_or(GpuError::NoSrgbSurfaceFormat)?;

        let width = size.width.max(1);
        let height = size.height.max(1);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: Vec::new(),
            // 2 帧的延迟上限：足够让 CPU 提前一帧准备数据，又不会引入明显延迟。
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        log::info!(
            "surface: {}x{}, format {:?}, present AutoVsync, depth Depth32Float",
            width,
            height,
            format
        );

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: Some(surface),
            config: Some(config),
            format,
            width,
            height,
        })
    }

    /// 创建没有表面的上下文：每一帧都渲染到调用方回读的离屏目标。
    ///
    /// 之所以在 `PRIMARY` 后端上创建：离屏路径不需要与任何窗口系统兼容，用系统默认
    /// 的首选后端（Windows 上是 DX12 或 Vulkan）即可获得最好的兼容性。
    ///
    /// 这是**阻塞**接口，因为它是宿主线程唯一能同步调用的形态；绝不能在没有
    /// 允许 `block_on` 的 UI 执行器上调用。离屏路径的格式固定为
    /// [`wgpu::TextureFormat::Rgba8UnormSrgb`]，与窗口路径使用同一批 sRGB 管线。
    pub fn new_headless(width: u32, height: u32) -> Result<Self, GpuError> {
        Self::new_headless_with(width, height, wgpu::Backends::PRIMARY)
    }

    /// 与 [`Self::new_headless`] 相同，但把后端限制为 `backends`。
    ///
    /// 通过共享纹理呈现的宿主需要 Direct3D 12 后端，而在同时装有 Vulkan 的机器
    /// 上 `PRIMARY` 未必会选中 DX12——这正是本函数存在的理由。
    pub fn new_headless_with(
        width: u32,
        height: u32,
        backends: wgpu::Backends,
    ) -> Result<Self, GpuError> {
        pollster::block_on(Self::new_headless_async(width, height, backends))
    }

    /// 无头上下文的异步实现，由两个同步入口共享。
    ///
    /// 与窗口路径的差别只有两点：不创建表面，因而不需要 `compatible_surface`；
    /// 颜色格式直接指定为 `Rgba8UnormSrgb`（没有表面能力表可供协商）。
    async fn new_headless_async(
        width: u32,
        height: u32,
        backends: wgpu::Backends,
    ) -> Result<Self, GpuError> {
        let instance = new_instance(backends);
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                // 没有表面需要兼容：任何能创建设备的适配器都可以。
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await?;
        let (device, queue) = request_device(&adapter).await?;

        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let width = width.max(1);
        let height = height.max(1);
        log::info!("headless: {width}x{height}, format {format:?}");

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: None,
            config: None,
            format,
            width,
            height,
        })
    }

    /// 同时更新记录的尺寸，并在存在表面时重新配置交换链。
    ///
    /// 无头上下文只记录新尺寸：它的离屏目标由持有者负责重新分配
    /// （`viewer::Viewer::resize`）。尺寸未变时提前返回，避免每帧一次
    /// `surface.configure`——那个调用会阻塞并等待在飞的帧。
    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.width && height == self.height {
            return;
        }
        self.width = width;
        self.height = height;
        if let Some(config) = self.config.as_mut() {
            config.width = width;
            config.height = height;
        }
        if let (Some(surface), Some(config)) = (self.surface.as_ref(), self.config.as_ref()) {
            surface.configure(&self.device, config);
            log::info!("resized surface to {width}x{height}");
        } else {
            log::info!("resized headless target to {width}x{height}");
        }
    }

    /// 视口宽高比 `width / height`，高度至少按 1 计算，因此永不除零。
    ///
    /// 相机与投影都通过它接收宽高比，保证不同形状的窗口里几何比例一致。
    pub fn aspect(&self) -> f64 {
        self.width as f64 / self.height.max(1) as f64
    }

    /// 在表面返回 suboptimal/outdated/lost 之后重新配置交换链。
    ///
    /// 对无头上下文是空操作（没有表面可配置）。由查看器在检测到
    /// `SurfaceError::Lost`/`Outdated` 时调用；不重建设备，因此已上传的瓦片
    /// 图集不会丢失。
    pub fn reconfigure(&self) {
        if let (Some(surface), Some(config)) = (self.surface.as_ref(), self.config.as_ref()) {
            surface.configure(&self.device, config);
        }
    }
}

/// 按指定后端创建 wgpu 实例。
///
/// 使用 `new_without_display_handle()`：本 crate 不依赖窗口系统的显示句柄，
/// 无头路径与共享纹理路径都能复用同一个构造函数。
fn new_instance(backends: wgpu::Backends) -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// 从适配器请求逻辑设备与提交队列，并打印适配器信息。
///
/// 这里**不**请求任何可选特性，也使用默认的限制（`Limits::default()`），以便
/// 在集成显卡上也能启动；本 crate 只需要基础的顶点/纹理/渲染附件能力。
/// `MemoryHints::Performance` 让 wgpu 倾向把资源放在显存而不是可共享内存里。
/// 失败时把底层错误包装成 [`GpuError::Device`] 返回。
async fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), GpuError> {
    let info = adapter.get_info();
    log::info!(
        "adapter: {} ({:?}, {:?}), driver {} {}",
        info.name,
        info.backend,
        info.device_type,
        info.driver,
        info.driver_info
    );

    adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("ew_gis device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        })
        .await
        .map_err(GpuError::Device)
}
