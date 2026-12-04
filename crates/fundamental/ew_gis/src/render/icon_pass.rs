//! 图标通道：为所有带动画的贴图四边形发起一次实例化绘制。
//!
//! 图标实例由 `IconDemo` 在 CPU 侧生成（位置、朝向、颜色、纹理索引），本通道
//! 只负责把实例缓冲绑上去画一个 6 顶点四边形，所以无论屏幕上有多少个图标，
//! 都只有一次 draw call。

use crate::gpu::GpuContext;
use crate::gpu::pipelines::{
    CameraUniform, create_icon_pipeline, icon_bind_group_layout, make_pipeline_layout,
};

/// 图标覆盖层渲染通道。
///
/// 图标实例由 `IconDemo` 持有并每帧更新（位置随相机变化），本通道只借用它的
/// 缓冲；因此通道与实例数据的所有权是分离的，重建图标不会影响管线。
///
/// GPU 生命周期：管线、绑定组、相机 uniform 都在构造时创建并保持不变；图标
/// 实例缓冲由 `IconDemo` 持有，这里只借用切片。不变量：`draw_count` 由
/// `set_count` 显式设置，必须不超过实例缓冲的容量，否则绘制会越界读顶点数据
/// （wgpu 会校验并在提交时报错）。
pub struct IconPass {
    /// 图标管线：不做深度写入，`LessEqual` 深度测试。
    pipeline: wgpu::RenderPipeline,
    /// 绑定组 0：相机 uniform + 图标纹理 + 采样器。
    bind_group: wgpu::BindGroup,
    /// 相机 uniform 缓冲，平面/地球两种模式共用（切换时整体重写）。
    uniform: wgpu::Buffer,
    /// 本帧要绘制的实例数；0 时整个通道被跳过。
    draw_count: u32,
}

impl IconPass {
    /// 创建图标管线与绑定组。
    ///
    /// `icon_view`/`icon_sampler` 属于 `IconDemo`，本通道不持有所有权；调用方
    /// 必须保证图标纹理活得比通道更久。
    pub fn new(
        gpu: &GpuContext,
        format: wgpu::TextureFormat,
        icon_view: &wgpu::TextureView,
        icon_sampler: &wgpu::Sampler,
    ) -> Self {
        let layout = icon_bind_group_layout(&gpu.device);
        let pipeline_layout = make_pipeline_layout(&gpu.device, "ew_gis icon", &layout);
        let pipeline = create_icon_pipeline(&gpu.device, format, &pipeline_layout);
        // 单块 uniform：2D/3D 切换时直接覆盖，不需要双缓冲，因为绘制总是发生在
        // 写入之后的同一个命令编码器里。
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis icon camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ew_gis icon bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(icon_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(icon_sampler),
                },
            ],
        });
        Self {
            pipeline,
            bind_group,
            uniform,
            draw_count: 0,
        }
    }

    /// 写入相机矩阵与视点。
    ///
    /// 地球模式下上屏的图标需要 ECEF 视点来让公告板朝向相机；平面模式下视点
    /// 位于地面点正上方。矩阵由 `math::camera` 以 `f64` 计算后再降为 `f32`。
    pub fn set_camera(&self, gpu: &GpuContext, view_proj: glam::Mat4, eye: [f32; 3]) {
        let uniform = CameraUniform::new(view_proj, eye);
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// 设置本帧的实例数量。
    ///
    /// `usize` 转 `u32` 在这里是有意的截断：实例缓冲容量由 `IconDemo` 的固定
    /// 上限保证，实际数量远小于 `u32::MAX`。
    pub fn set_count(&mut self, count: usize) {
        self.draw_count = count as u32;
    }

    /// 录制本次绘制：6 顶点 × N 实例。
    ///
    /// 顶点位置由 `vertex_index` 与实例的中心/尺寸属性合成，纹理坐标走实例里
    /// 的图集索引，因此不需要额外的顶点缓冲。
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, instances: &wgpu::Buffer) {
        if self.draw_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw(0..6, 0..self.draw_count);
    }
}
