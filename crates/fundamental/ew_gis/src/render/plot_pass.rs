//! 矢量绘图通道：每个世界副本三次绘制，覆盖整个矢量叠加层。
//!
//! `plot_fill`（多边形/圆/扇区三角形）、`plot_line`（实例化屏幕空间线段）与
//! `plot_point`（实例化 SDF 标记）共享同一个 `PlotUniform` 缓冲和同一个 bind
//! group，因此切换图层只需要切换管线并重新绑定顶点缓冲，别无其他开销。空图层
//! 会被整体跳过。
//!
//! 在 2D 平面下，当视野跨越反子午线时，同一份几何会被绘制最多
//! [`PLOT_COPY_SLOTS`] 次，每个世界副本一次。每个副本需要自己的相机 uniform
//! （共用一个缓冲会让所有绘制都看到最后一次写入的偏移），所以槽位在构造时
//! 预创建，每帧只绘制可见的那些。
//!
//! ## 混合模式与管线
//!
//! 混合状态属于管线状态，无法在绘制时切换，因此每种图元各建 4 条管线（对应 4 种
//! `BlendMode`），`draw_range` 按图层的模式选择。代价是启动时多编译 9 条管线，
//! 换来的是绘制循环里只有一次 `set_pipeline`。
//!
//! ## 深度偏移
//!
//! 三条矢量管线都不使用管线级的深度偏移，而是把偏移放在 `PlotUniform` 里由顶点
//! 着色器加到裁剪空间 `z` 上：偏移量依赖相机的近/远平面，而近/远平面随高度变化，
//! 无法在创建管线时确定。

use crate::gpu::GpuContext;
use crate::gpu::pipelines::{
    PlotUniform, create_plot_fill_pipeline, create_plot_line_pipeline, create_plot_point_pipeline,
    make_pipeline_layout, plot_bind_group_layout,
};
use crate::scene::plot::{BlendMode, ImagePattern, ImagePatternId, PlotCamera, PlotScene};

/// 单帧内矢量几何最多可以有几个世界副本。
///
/// 这个常量同时是 uniform 缓冲、绑定组数组与绑定的上界；增大它会让启动时多分配
/// 每槽位 144 字节的 uniform 与一个绑定组，代价很小，但它也意味着"一次最多画几个
/// 副本"，超出部分会被静默丢弃（`draw` 里的 `min` 钳制）。
///
/// 平面相机的钳制保证可见经度跨度小于两个世界，所以两个槽位够用，第三个
/// 槽位是余量（例如某帧的边界瞬间同时露出三个副本）。槽位数直接决定预建的
/// uniform 缓冲与 bind group 数量，因此不宜随意增大。
pub const PLOT_COPY_SLOTS: usize = 3;

/// 矢量绘图渲染通道。
///
/// 结构上分两层：每个图元 3 条管线（共 9 条），每个世界副本 1 块 uniform + 1 个
/// 绑定组（共 3 套）。两者正交，因此"多画一个世界副本"只需多写一块 uniform。
///
/// GPU 生命周期：三种混合模式 × 三种图元共 9 条管线在构造时创建；每个副本
/// 槽位各有一块 uniform 和一份 bind group；图案纹理在 `set_image` 中按修订号
/// 重建（旧纹理由 wgpu 延迟回收）。不变量：`bind_groups[slot]` 与
/// `uniforms[slot]` 索引一致，且 `image_revision` 与当前 bind group 所绑定的
/// 纹理修订号相同。
pub struct PlotPass {
    /// 填充管线，按 `BlendMode` 索引（4 种模式，含一个占位槽）。
    ///
    /// 之所以要 4 条而不是 1 条：混合状态是 wgpu 的**管线**状态，不能逐次绘制
    /// 切换；每种模式都必须预先编译好。
    fill_pipelines: [wgpu::RenderPipeline; 4],
    /// 线段管线，按 `BlendMode` 索引。
    line_pipelines: [wgpu::RenderPipeline; 4],
    /// 点管线，按 `BlendMode` 索引。
    point_pipelines: [wgpu::RenderPipeline; 4],
    /// 每个世界副本槽位一份绑定组（绑定该槽位的 uniform 与图案纹理）。
    ///
    /// 槽位之间唯一的差别是 0 号绑定指向哪块 uniform；1/2 号绑定共享同一张图案
    /// 纹理与采样器。
    bind_groups: [wgpu::BindGroup; PLOT_COPY_SLOTS],
    /// 每个槽位的相机 uniform 缓冲（跨子午线时每个世界副本一份）。
    uniforms: [wgpu::Buffer; PLOT_COPY_SLOTS],
    /// 保留布局以便 `set_image` 重建 bind group。
    bind_group_layout: wgpu::BindGroupLayout,
    /// 图案纹理采样器（Clamp + 线性过滤）。
    sampler: wgpu::Sampler,
    /// 当前图案纹理视图；初始为 1×1 纯白，使纯色填充也能走同一条管线。
    image_view: wgpu::TextureView,
    /// 已上传图案的修订号；`None` 表示仍是初始白图。
    image_revision: Option<u64>,
}

impl PlotPass {
    /// 创建全部管线、槽位缓冲与绑定组，并初始化 1×1 白图。
    ///
    /// 白图的存在让"没有图案"与"有图案"共用一条管线：填充着色器总是采样
    /// 图案纹理，纯色填充把 UV 固定到白图那个纹素上即可。
    pub fn new(gpu: &GpuContext, format: wgpu::TextureFormat) -> Self {
        let layout = plot_bind_group_layout(&gpu.device);
        let pipeline_layout = make_pipeline_layout(&gpu.device, "ew_gis plot", &layout);
        // 每条图元按混合模式建 4 条管线：wgpu 的混合状态是管线状态的一部分，
        // 无法在绘制时动态切换，所以只能预建。
        let fill_pipelines = std::array::from_fn(|index| {
            create_plot_fill_pipeline(&gpu.device, format, &pipeline_layout, BlendMode::ALL[index])
        });
        let line_pipelines = std::array::from_fn(|index| {
            create_plot_line_pipeline(&gpu.device, format, &pipeline_layout, BlendMode::ALL[index])
        });
        let point_pipelines = std::array::from_fn(|index| {
            create_plot_point_pipeline(&gpu.device, format, &pipeline_layout, BlendMode::ALL[index])
        });
        let uniforms = std::array::from_fn(|_| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ew_gis plot camera"),
                size: std::mem::size_of::<PlotUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ew_gis plot image sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        // 1×1 白图：让"没有图案"与"有图案"共用同一条管线。纯色填充把 UV 固定
        // 到这个纹素上，采样结果就是 (1,1,1,1)，与颜色相乘不改变颜色。
        let white = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis plot white image"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &white,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let image_view = white.create_view(&wgpu::TextureViewDescriptor::default());
        // 预建每个槽位的绑定组：槽位的区别只有 uniform 缓冲，纹理与采样器共享。
        // 这样绘制循环里无需重建绑定组，只有图案变化时才整体重建。
        let bind_groups = std::array::from_fn(|slot| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ew_gis plot bind group"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms[slot].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&image_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            })
        });
        Self {
            fill_pipelines,
            line_pipelines,
            point_pipelines,
            bind_groups,
            uniforms,
            bind_group_layout: layout,
            sampler,
            image_view,
            image_revision: None,
        }
    }

    /// 上传 `FillStyle::Image` 当前使用的图案。
    ///
    /// `_id` 目前不参与缓存判定（只按修订号），保留它是为了将来支持多个图案并存
    /// 时按 id 分槽；调用方可以安全地传任意当前图案的 id。
    ///
    /// 带 UV 的几何会采样这张纹理；非图案填充从不读取它（UV 落在白图上）。
    /// 修订号未变时直接返回：图案纹理可能每帧被调用一次，但真正变化的频率很
    /// 低，这个短路避免了每帧重建纹理与 `PLOT_COPY_SLOTS` 份绑定组。
    pub fn set_image(&mut self, gpu: &GpuContext, _id: ImagePatternId, image: &ImagePattern) {
        // 修订号未变直接返回：调用方可能每帧都调用本函数，而图案实际变化很少，
        // 这个短路省掉了每帧一次纹理创建 + 三次绑定组重建。
        if self.image_revision == Some(image.revision()) {
            return;
        }
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis plot image"),
            size: wgpu::Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // 上传前不校验尺寸：`ImagePattern` 的构造方保证 `rgba()` 长度满足
        // `width × height × 4`，否则 wgpu 会在校验层报错而不是越界读。
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            image.rgba(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width() * 4),
                rows_per_image: Some(image.height()),
            },
            wgpu::Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
        );
        self.image_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.image_revision = Some(image.revision());
        // 纹理变了，绑定组必须重建：wgpu 的 bind group 在创建时固定资源，
        // 无法事后替换其中的纹理视图。
        for slot in 0..PLOT_COPY_SLOTS {
            self.bind_groups[slot] = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ew_gis plot bind group"),
                layout: &self.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniforms[slot].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.image_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
        }
    }

    /// 写入单个相机，只绘制一个副本（3D 地球路径）。
    ///
    /// 地球视角下不存在"多个世界副本"的概念（球面上没有接缝），因此这里固定用
    /// 槽位 0；`draw` 收到 `copies = 1` 时也只会画槽位 0。
    pub fn set_camera(&self, gpu: &GpuContext, camera: &PlotCamera) {
        self.set_cameras(gpu, std::slice::from_ref(camera));
    }

    /// 为每个世界副本写一份 uniform；超过槽位数的相机被忽略，未使用的槽位
    /// 保留上一帧的矩阵。
    ///
    /// 一次 `write_buffer` 就是一次 144 字节的上传；三个副本也只有 432 字节，
    /// 相对一帧的带宽可以忽略，因此不需要合并成一次大写入。
    ///
    /// 保留旧矩阵是安全的：`draw` 只遍历 `copies.min(PLOT_COPY_SLOTS)`，未使用
    /// 的槽位不会被读取。
    pub fn set_cameras(&self, gpu: &GpuContext, cameras: &[PlotCamera]) {
        for (slot, camera) in cameras.iter().take(PLOT_COPY_SLOTS).enumerate() {
            let uniform = PlotUniform::new(
                camera.view_proj,
                camera.eye,
                camera.screen,
                camera.depth_bias,
            );
            gpu.queue
                .write_buffer(&self.uniforms[slot], 0, bytemuck::bytes_of(&uniform));
        }
    }

    /// 按槽位顺序绘制 `copies` 个世界副本的三层几何。
    ///
    /// 绘制顺序在副本**外层**、分组**内层**：先画完副本 0 的所有图层，再画副本 1。
    /// 由于副本之间在屏幕上不重叠（它们是同一个世界的不同拷贝），这个顺序不会
    /// 影响视觉结果，但能让状态切换集中在同一个副本内。
    ///
    /// 当场景带有绘制分组（分层元素路径）时，各范围按分组顺序重放，这样低层级
    /// 的图层会压在高层级图层之下——即使二者图元类型不同；否则一次性画完
    /// 全部填充/线/点，顺序由缓冲内的排列决定。
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, scene: &PlotScene, copies: usize) {
        // `copies` 可能大于槽位数（极端跨子午线情形），因此再钳一次；
        // 多余的副本宁可不画，也不能读到未写入的 uniform。
        for slot in 0..copies.min(PLOT_COPY_SLOTS) {
            let bind_group = &self.bind_groups[slot];
            if scene.groups.is_empty() {
                self.draw_range(
                    pass,
                    bind_group,
                    scene,
                    0..scene.fill_vertex_count,
                    0..scene.line_instance_count,
                    0..scene.point_instance_count,
                    BlendMode::Normal,
                );
                continue;
            }
            // 分组按图层顺序重放：同一层内先填充、再线、再点，层与层之间严格
            // 按 groups 的次序，于是低层级图层不会盖住高层级图层。
            for group in &scene.groups {
                self.draw_range(
                    pass,
                    bind_group,
                    scene,
                    group.fill.0..group.fill.1,
                    group.lines.0..group.lines.1,
                    group.points.0..group.points.1,
                    group.blend,
                );
            }
        }
    }

    /// 绘制一段填充顶点、线段实例与点实例。
    ///
    /// 三个范围各自独立判断是否为空：空的填充不会阻止同一层的线段绘制，
    /// 这让"只有描边的多边形"这类几何也能一次调用画完。
    ///
    /// 每次绘制前都重新 `set_bind_group`：虽然同一分组内绑定组不变，但跨分组时
    /// 会切换到不同的 uniform 槽位，提前统一设置可以避免状态跟踪的错误。
    fn draw_range(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        bind_group: &wgpu::BindGroup,
        scene: &PlotScene,
        fill: std::ops::Range<u32>,
        lines: std::ops::Range<u32>,
        points: std::ops::Range<u32>,
        blend: BlendMode,
    ) {
        // 三个分支各自判断：空的填充不应该阻止同一层的线段被绘制。
        if !fill.is_empty() {
            pass.set_pipeline(&self.fill_pipelines[blend.index()]);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, scene.fill_buffer.slice(..));
            pass.draw(fill, 0..1);
        }
        if !lines.is_empty() {
            pass.set_pipeline(&self.line_pipelines[blend.index()]);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, scene.line_buffer.slice(..));
            // 线段是实例化的：6 顶点的基础矩形 + 每个实例一个线段。
            pass.draw(0..6, lines);
        }
        if !points.is_empty() {
            pass.set_pipeline(&self.point_pipelines[blend.index()]);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, scene.point_buffer.slice(..));
            // 点标记同样是实例化的 6 顶点四边形。
            pass.draw(0..6, points);
        }
    }
}
