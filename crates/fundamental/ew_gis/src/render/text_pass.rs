//! 标签通道：为每个屏幕空间四边形发起一次实例化绘制。
//!
//! 字形、标签底板与引线共用一个 R8 图集和一条管线，因此即使一帧有数百个标签，
//! 也只需要一次 draw call。实例列表每帧在 CPU 侧重建（标签布局依赖相机），
//! 这让渲染器在帧与帧之间不保留任何文字状态。
//!
//! ## 生命周期
//!
//! 图集只在字形集合变化时由 `TextEngine` 重新光栅化并调用 `upload_atlas` 覆盖；
//! 实例缓冲随标签数量增长而扩容（2 的幂），屏幕 uniform 只在视口尺寸变化时写入。
//! 三者互不依赖，因此"移动相机"这类帧只需要重写实例缓冲。

use bytemuck::cast_slice;

use crate::gpu::GpuContext;
use crate::gpu::pipelines::{
    ScreenUniform, TextInstance, create_text_pipeline, make_pipeline_layout, text_bind_group_layout,
};
use crate::text::ATLAS_SIZE;

/// 实例缓冲的初始容量（实例个数）。
///
/// 取 4096 而不是"按屏幕面积估算"：一屏中文标签通常几百个，4096 足够覆盖绝大多数
/// 情况；真正的上限由扩容逻辑处理，因此这里只影响第一帧的分配次数。
///
/// 4096 足以覆盖满屏中文标签的首帧；超出时 `upload` 会按 2 的幂扩容，扩容是
/// 低频事件（只在标签数量创出新高时发生），所以初始值偏保守是划算的。
const INITIAL_INSTANCES: u64 = 4096;

/// 屏幕空间标签渲染通道。
///
/// 所有坐标都是像素，因此本通道与场景模式（平面/地球）完全无关：无论底图是什么，
/// 标签的实例数据都由同一个 `TextEngine` 生成。
///
/// GPU 资源生命周期：图集纹理常驻，仅由 `upload_atlas` 覆盖内容而不重建；
/// 实例缓冲在容量不足时重建（旧缓冲由 wgpu 在 GPU 用完后回收）；屏幕 uniform
/// 只在视口尺寸变化时重写。不变量：`count` 永远不超过 `instance_capacity`，
/// 由 `upload` 的扩容分支保证。
pub struct TextPass {
    /// 标签管线：无深度写入、`Always` 深度比较，按声明顺序覆盖绘制。
    pipeline: wgpu::RenderPipeline,
    /// 绑定组 0：屏幕 uniform + 字形图集 + 采样器。
    bind_group: wgpu::BindGroup,
    /// 视口尺寸 uniform（含倒数，供着色器换算像素）。
    ///
    /// 存倒数是为了让着色器用一次乘法代替两次除法：每个实例都要把像素换算成
    /// NDC，除法在片元/顶点阶段会被执行数千次。
    screen_uniform: wgpu::Buffer,
    /// 持有图集纹理；`bind_group` 引用其视图，故必须保留所有权。
    ///
    /// 字段本身在构造后不再被直接读取，但没有它，`bind_group` 里的视图会悬空。
    atlas: wgpu::Texture,
    /// 标签实例缓冲，容量随需增长。
    instances: wgpu::Buffer,
    /// 实例缓冲当前可容纳的实例个数。
    instance_capacity: usize,
    /// 本帧要绘制的实例个数。
    count: usize,
    /// 最近一次写入 uniform 的视口尺寸，用于跳过重复写入。
    screen: [f32; 2],
}

impl TextPass {
    /// 创建管线、1×1 初始图集（未上传前为全零）、屏幕 uniform 与实例缓冲。
    ///
    /// 图集在首次 `upload_atlas` 前内容是未定义的，但该帧通常还没有标签实例，
    /// 因此不会采样到未初始化数据。
    pub fn new(gpu: &GpuContext, format: wgpu::TextureFormat) -> Self {
        let layout = text_bind_group_layout(&gpu.device);
        let pipeline_layout = make_pipeline_layout(&gpu.device, "ew_gis text", &layout);
        let pipeline = create_text_pipeline(&gpu.device, format, &pipeline_layout);

        let screen_uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis text screen"),
            size: std::mem::size_of::<ScreenUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 图集格式是 Rgba8UnormSrgb：`TextEngine` 把覆盖率写进 R 通道，其余通道
        // 填白，这样同一张图集既能量字形，也能当纯色底板使用（白色纹素拉伸）。
        let atlas = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis label atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let atlas_view = atlas.create_view(&wgpu::TextureViewDescriptor::default());
        // Clamp + 线性过滤：字形边缘需要平滑放大，而 UV 绝不越界（越界会采到
        // 相邻字形的像素，出现"文字粘连"的伪影）。
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ew_gis label sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ew_gis text bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: screen_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // 初始实例缓冲一次分配到位（4096 × 64 B = 256 KiB），避免首帧扩容。
        let instances = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis text instances"),
            size: INITIAL_INSTANCES * std::mem::size_of::<TextInstance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            bind_group,
            screen_uniform,
            atlas,
            instances,
            instance_capacity: INITIAL_INSTANCES as usize,
            count: 0,
            screen: [1.0, 1.0],
        }
    }

    /// 更新视口尺寸（物理像素）。
    ///
    /// 与上一帧相同则直接返回：静止窗口的每帧都会调用本函数，跳过一次 16 字节的
    /// 上传可以省掉一次队列提交记录。
    ///
    /// 尺寸未变时直接返回，避免每帧一次冗余的 16 字节上传；这对静止窗口是
    /// 常见路径。
    pub fn set_screen(&mut self, gpu: &GpuContext, width: f32, height: f32) {
        if self.screen == [width, height] {
            return;
        }
        self.screen = [width, height];
        gpu.queue.write_buffer(
            &self.screen_uniform,
            0,
            cast_slice(&[ScreenUniform::new(width, height)]),
        );
    }

    /// 上传 R8 图集（字节布局已由 [`crate::text::TextEngine`] 排好）。
    ///
    /// 注意参数名虽写作 R8，实际数据是 RGBA8（每像素 4 字节，覆盖率在 R 通道）：
    /// 这样同一张图集既能当字形蒙版，也能当纯色底板使用，省掉一条管线。
    ///
    /// 长度与 `ATLAS_SIZE² × 4` 不符时只告警并跳过：半个图集比旧图集更糟，
    /// 保持旧内容至少能让标签继续可读。
    pub fn upload_atlas(&self, gpu: &GpuContext, data: &[u8]) {
        if data.len() != (ATLAS_SIZE * ATLAS_SIZE * 4) as usize {
            log::warn!(
                "label atlas size {} does not match {}x{}; skipping upload",
                data.len(),
                ATLAS_SIZE,
                ATLAS_SIZE
            );
            return;
        }
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ATLAS_SIZE * 4),
                rows_per_image: Some(ATLAS_SIZE),
            },
            wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
        );
    }

    /// 用本帧的实例列表替换缓冲内容。
    ///
    /// 传入空列表是合法的：它只把 `count` 置 0（本帧不画标签），不会清空缓冲，
    /// 因此下一帧恢复时不需要重新上传。
    ///
    /// 容量不足时按"下一个 2 的幂（不小于初始容量）"重建缓冲——2 的幂可以让
    /// 连续多帧的标签数波动落在同一容量内，避免反复分配。空列表只把计数清零，
    /// 不做零长度写入。
    pub fn upload(&mut self, gpu: &GpuContext, instances: &[TextInstance]) {
        // 只有容量不足时才重建；`next_power_of_two` 让容量翻倍增长，使连续多帧
        // 的标签数波动落在同一容量内，避免反复分配。
        if instances.len() > self.instance_capacity {
            let capacity = instances
                .len()
                .next_power_of_two()
                .max(INITIAL_INSTANCES as usize);
            self.instances = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ew_gis text instances"),
                size: capacity as u64 * std::mem::size_of::<TextInstance>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = capacity;
        }
        if !instances.is_empty() {
            gpu.queue
                .write_buffer(&self.instances, 0, cast_slice(instances));
        }
        self.count = instances.len();
    }

    /// 录制标签绘制：6 顶点 × N 实例，覆盖在已有画面之上。
    /// 渲染通道里最后一次绘制：标签必须压在所有其它内容之上。
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..6, 0..self.count as u32);
    }
}
