//! 瓦片通道：为所有可见的平面瓦片发起一次实例化绘制。
//!
//! 几何来源是 `PlaneScene::instances`（每瓦片一个 `TileInstance`），CPU 只在
//! 可见集合变化时重写实例缓冲；绘制本身固定为 6 个顶点 × N 个实例，因此
//! draw call 数与瓦片数无关。

use crate::gpu::GpuContext;
use crate::gpu::pipelines::{
    CameraUniform, create_tile_pipeline, make_pipeline_layout, tile_bind_group_layout,
};
use crate::scene::plane::TileInstance;

/// 实例缓冲预分配的瓦片上限。
///
/// 一个 1080p 视口在 z=16 时最多可见数百块瓦片，1024 为 2 的幂且远超实际峰值，
/// 使缓冲只需在 `TilePass::new` 中分配一次。超出的实例会被静默丢弃（见
/// `upload`），因此这个常量同时是"单帧最多绘制多少瓦片"的硬上限。
const MAX_TILE_INSTANCES: usize = 1024;

/// 平面瓦片渲染通道：管线、绑定组、相机 uniform 与实例缓冲。
///
/// 实例缓冲的容量是固定的：瓦片数超过上限时多余的部分不画（而不是报错），因为
/// "少画几块边缘瓦片"远好于"整帧失败"。这个上限只在极端视口下才会触发。
///
/// GPU 资源生命周期：全部在构造时分配，之后只做 `write_buffer` 更新，不重建；
/// 相机 uniform 每帧写一次，实例缓冲仅在 `upload` 时写。不变量：`draw_count`
/// 永远不超过 `MAX_TILE_INSTANCES`，因此绘制范围始终落在缓冲容量之内。
pub struct TilePass {
    /// 瓦片管线：三角形列表、深度写入、alpha 混合。
    pipeline: wgpu::RenderPipeline,
    /// 绑定组 0：相机 uniform + 纹理数组视图 + 采样器。
    bind_group: wgpu::BindGroup,
    /// `CameraUniform` 的宿主缓冲，随每帧相机更新。
    uniform: wgpu::Buffer,
    /// 实例缓冲，容量固定为 `MAX_TILE_INSTANCES`。
    instances: wgpu::Buffer,
    /// 本帧要绘制的实例数；0 表示跳过整个通道。
    draw_count: u32,
}

impl TilePass {
    /// 创建管线、绑定组与两块缓冲。
    ///
    /// `array_view`/`sampler` 来自 `TileSystem::array`，即 512×512×128 层的
    /// 纹理数组；这里只借用，不持有其所有权，因此调用方必须保证图集比本通道
    /// 活得更久（`Renderer` 同时持有二者，顺序由字段声明决定）。
    pub fn new(
        gpu: &GpuContext,
        format: wgpu::TextureFormat,
        array_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let layout = tile_bind_group_layout(&gpu.device);
        let pipeline_layout = make_pipeline_layout(&gpu.device, "ew_gis tile", &layout);
        let pipeline = create_tile_pipeline(&gpu.device, format, &pipeline_layout);
        // 相机 uniform 用 `COPY_DST`：每帧由 `Queue::write_buffer` 覆盖。
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis tile camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ew_gis tile bind group"),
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
        let instances = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis tile instances"),
            size: (MAX_TILE_INSTANCES * std::mem::size_of::<TileInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            bind_group,
            uniform,
            instances,
            draw_count: 0,
        }
    }

    /// 写入本帧的 view-projection 与视点位置。
    ///
    /// `eye` 位于以相机地面点为原点的渲染空间中，因此数值很小，`f32` 精度
    /// 充足；绝对坐标的 `f64` 运算在 `math::camera` 中完成，到这里已经收敛。
    pub fn set_camera(&self, gpu: &GpuContext, view_proj: glam::Mat4, eye: [f32; 3]) {
        let uniform = CameraUniform::new(view_proj, eye);
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// 上传实例数据并记录绘制数量。
    ///
    /// `count` 先被钳制到 `MAX_TILE_INSTANCES`，再由 `count *
    /// size_of::<TileInstance>()` 推出实际拷贝的字节数，因此即使调用方传入的
    /// `bytes` 比 count 对应的长度更长（或 count 被截断），切片也永远落在
    /// `bytes` 长度之内——这是本函数唯一的越界防线。`count == 0` 时提前返回，
    /// 既避免零长度写入，也让 `draw` 直接跳过。
    pub fn upload(&mut self, gpu: &GpuContext, bytes: &[u8], count: usize) {
        let count = count.min(MAX_TILE_INSTANCES);
        self.draw_count = count as u32;
        if count == 0 {
            return;
        }
        let byte_len = count * std::mem::size_of::<TileInstance>();
        gpu.queue
            .write_buffer(&self.instances, 0, &bytes[..byte_len]);
    }

    /// 录制本次绘制：绑定管线/绑定组/实例缓冲，画 6 顶点 × N 实例。
    ///
    /// 顶点着色器用 `vertex_index` 生成两个三角形（单位方块的 6 个角），实例
    /// 属性给出瓦片在平面上的矩形与纹理层，所以不需要顶点缓冲。
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.draw_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..6, 0..self.draw_count);
    }
}
