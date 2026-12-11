//! 地球通道：对合并后的四叉树瓦片网格发起一次索引绘制。
//!
//! 网格只在 LOD 集合、图集层分配或极冠开关变化时由 `GlobeScene::update` 重建；
//! 其余帧本通道复用已有缓冲，只重写相机 uniform。因此每帧成本与瓦片数量无关，
//! 只与"是否发生重建"有关。

use crate::gpu::GpuContext;
use crate::gpu::pipelines::{
    CameraUniform, GlobeCullMode, create_globe_glow_pipeline, create_globe_pipeline,
    make_pipeline_layout, tile_bind_group_layout,
};
use crate::scene::globe::GlobeScene;

/// 地球网格渲染通道。
///
/// 与瓦片通道共享图集与相机布局，但网格来源完全不同：这里画的是"合并后的四叉树
/// 网格"，顶点在 ECEF 空间，索引是 `Uint32`。
///
/// GPU 生命周期：管线与绑定组在构造时创建一次；顶点/索引缓冲由 `GlobeScene`
/// 持有并在重建时整体替换，这里只引用其当前的 `slice`。不变量：
/// `scene.index_count` 与 `scene.index_buffer` 的容量一致，否则
/// `draw_indexed` 会读越界（由场景构建保证）。
pub struct GlobePass {
    /// 地球管线：深度写入、alpha 混合；背面剔除由 [`GlobeCullMode`] 选择。
    pipeline: wgpu::RenderPipeline,
    /// 大气光晕管线：同一网格外扩 1.2%、剔除正面、加法混合、不写深度。
    glow_pipeline: wgpu::RenderPipeline,
    /// 当前管线的背面剔除模式；默认 `Back`。
    cull_mode: GlobeCullMode,
    /// 绑定组 0：相机 uniform + 瓦片纹理数组 + 采样器。
    bind_group: wgpu::BindGroup,
    /// 相机 uniform 缓冲，复用瓦片通道的 80 字节布局。
    ///
    /// 与瓦片通道分离：地球使用 ECEF 轨道相机，
    /// 平面是局部透视相机），共用一个缓冲会在同一帧里互相覆盖。
    uniform: wgpu::Buffer,
}

impl GlobePass {
    /// 创建地球管线与绑定组。
    ///
    /// 复用 `tile_bind_group_layout`：地球着色器同样需要 UBO、`D2Array` 纹理和
    /// 过滤采样器，共享布局可以让瓦片图集同时服务平面与地球两条路径，省去一次
    /// 图集拷贝。`array_view`/`sampler` 的所有权仍属于 `TileSystem`。
    pub fn new(
        gpu: &GpuContext,
        format: wgpu::TextureFormat,
        array_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> Self {
        Self::with_cull_mode(gpu, format, array_view, sampler, GlobeCullMode::Back)
    }

    /// 用指定的剔除模式创建地球通道。
    ///
    /// 当前默认 [`GlobeCullMode::Back`]。`None` 只用于未来的地下相机或
    /// 地球 translucency；管线在构造时预建，切换模式不会产生逐帧重建。
    pub fn with_cull_mode(
        gpu: &GpuContext,
        format: wgpu::TextureFormat,
        array_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        cull_mode: GlobeCullMode,
    ) -> Self {
        let layout = tile_bind_group_layout(&gpu.device);
        let pipeline_layout = make_pipeline_layout(&gpu.device, "ew_gis globe", &layout);
        let pipeline = create_globe_pipeline(&gpu.device, format, &pipeline_layout, cull_mode);
        let glow_pipeline = create_globe_glow_pipeline(&gpu.device, format, &pipeline_layout);
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis globe camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ew_gis globe bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        Self {
            pipeline,
            glow_pipeline,
            cull_mode,
            bind_group,
            uniform,
        }
    }

    /// 当前使用的背面剔除模式。
    pub fn cull_mode(&self) -> GlobeCullMode {
        self.cull_mode
    }

    /// 写入本帧的地球相机。
    ///
    /// `view_proj` 是 ECEF 空间里 `proj * view` 的 `f32` 结果；绝不要把
    /// `view` 单独降精度后与巨大的 ECEF 顶点相减——那会在近平面附近丢失数米
    /// 精度，产生闪烁。
    pub fn set_camera(&self, gpu: &GpuContext, view_proj: glam::Mat4, eye: [f32; 3]) {
        let uniform = CameraUniform::new(view_proj, eye);
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// 录制地球网格的索引绘制。
    ///
    /// 空网格（首帧尚未构建，或整个地球都被剔除）直接返回，避免绑定零长度
    /// 缓冲。索引格式固定为 `Uint32`：z=16 的合并网格顶点数会超过 65535。
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, scene: &GlobeScene) {
        if scene.index_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, scene.vertex_buffer.slice(..));
        pass.set_index_buffer(scene.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        // 单实例、单范围的索引绘制：所有瓦片已经在场景构建时合并进同一对缓冲。
        pass.draw_indexed(0..scene.index_count, 0, 0..1);

        // 大气光晕：只画表面三角形（`0..grid_index_count`）。裙边是沿法线向内
        // 下垂的薄墙，外扩 1.2% 之后会在圆盘内部凸出到地球前面，通过深度测试
        // 后被画成一圈圈亮线——所以光晕必须跳过 `grid_index_count..` 那一段。
        if scene.grid_index_count > 0 {
            pass.set_pipeline(&self.glow_pipeline);
            pass.draw_indexed(0..scene.grid_index_count, 0, 0..1);
        }
    }
}
