//! 每帧渲染目标：窗口路径的深度缓冲，以及按需创建的离屏 sRGB 颜色目标
//! （带 `COPY_SRC`，用于截图回读）。
//!
//! 生命周期约定：`DepthTarget` / `OffscreenTarget` 随窗口尺寸变化重建，重建是
//! "整对象替换"而不是原地扩容——wgpu 纹理一旦创建就不可改变尺寸。交换链路径
//! 每帧向 `GpuContext::surface` 取当前帧纹理，本模块只申请深度附件。

use wgpu::TextureFormat;

/// 全局统一的深度格式：32 位浮点、单采样、无模板。
///
/// 选 `Depth32Float` 而不是 `Depth24Plus`：地球壳层与瓦片平面之间只有极小
/// 的深度差，24 位定点在这些距离上会 z-fighting；而所有管线都显式声明该格式，
/// 因此交换链与离屏目标可以共用同一套管线，不需要额外变体。
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// 一份深度附件，尺寸与当前颜色目标严格一致。
///
/// 不变量：`texture` 与 `view` 指向同一分配；`width`/`height` 至少为 1（wgpu
/// 不接受零尺寸纹理），所以调用方可以安全地用它们计算宽高比。
pub struct DepthTarget {
    /// 持有深度分配本身；`view` 才是各 pass 绑定的对象。字段保留是为了让
    /// 纹理活到 `view` 被释放之后（`TextureView` 不持有父纹理的所有权）。
    #[allow(dead_code)]
    pub texture: wgpu::Texture,
    /// 渲染通道使用的默认视图（全部 mip、全部层）。
    pub view: wgpu::TextureView,
    /// 实际分配宽度，已钳制到 >= 1。
    pub width: u32,
    /// 实际分配高度，已钳制到 >= 1。
    pub height: u32,
}

impl DepthTarget {
    /// 按给定尺寸创建深度纹理与视图。
    ///
    /// 参数 `device` 用来分配 GPU 资源；`width`/`height` 会被钳制到至少 1，
    /// 因此窗口最小化时不会创建非法纹理。返回的对象持有纹理与视图，调用方
    /// 负责在尺寸变化时替换它。
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        // 单 mip、单采样：本 crate 不做 MSAA，也不对深度做采样。
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis depth"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            width: width.max(1),
            height: height.max(1),
        }
    }

    /// 尺寸变化时重建；尺寸相同则直接返回，避免每帧无谓地重新分配。
    ///
    /// 复杂度 O(1)（忽略驱动内部的分配成本）。注意旧对象在 `*self = ...`
    /// 时立刻释放，因此调用方必须保证上一帧的命令缓冲已经不再引用旧视图——
    /// 查看器在每帧开始处重建，天然满足该顺序。
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.width == width.max(1) && self.height == height.max(1) {
            return;
        }
        *self = Self::new(device, width, height);
    }
}

/// 离屏颜色 + 深度目标，只在截图捕获与无头/嵌入式查看器里分配。
///
/// 与交换链路径的区别仅在于颜色纹理由这里持有，并且额外声明了 `COPY_SRC`，
/// 使 `copy_texture_to_buffer` 可以把像素读回 CPU。GPU 生命周期：整个对象由
/// 查看器持有，尺寸变化时重建；重建前必须确保在飞的命令缓冲已完成，否则
/// 会等待队列空闲（查看器在 `poll` 之后才替换）。
pub struct OffscreenTarget {
    /// 颜色分配；`color_view` 是渲染通道绑定的视图。
    pub color: wgpu::Texture,
    /// 默认视图，格式与 `GpuContext::format` 一致（sRGB）。
    pub color_view: wgpu::TextureView,
    /// 配套深度附件，保证离屏路径的遮挡关系与窗口路径完全相同。
    pub depth: DepthTarget,
    /// 分配宽度。之所以在此重复记录，是因为回读时不能信任调用方对窗口尺寸的
    /// 认知——调整尺寸后的一帧里，嵌入式查看器的目标与 GPU 上下文的尺寸可能
    /// 短暂不一致。
    pub width: u32,
    /// 分配高度。
    pub height: u32,
}

impl OffscreenTarget {
    /// 创建离屏颜色纹理（带 `COPY_SRC`）、默认视图和配套深度目标。
    ///
    /// `format` 必须与管线使用的颜色格式一致，否则渲染通道校验会失败；实践中
    /// 它总是 `GpuContext::format`。尺寸被钳制到至少 1。
    pub fn new(device: &wgpu::Device, width: u32, height: u32, format: TextureFormat) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis screenshot color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            // `COPY_SRC` 是截图回读的唯一理由；普通窗口颜色纹理不需要它。
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let depth = DepthTarget::new(device, width, height);
        Self {
            color,
            color_view,
            depth,
            width,
            height,
        }
    }
}
