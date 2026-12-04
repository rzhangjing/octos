//! Plot pass: three draws per world copy for the whole vector overlay.
//!
//! `plot_fill` (polygon/circle/sector triangles), `plot_line` (instanced
//! screen-space segments) and `plot_point` (instanced SDF markers) share one
//! `PlotUniform` buffer and one bind group, so switching layers costs a
//! pipeline switch and a vertex-buffer bind, nothing else. An empty layer is
//! skipped entirely.
//!
//! The 2D plane draws the same geometry up to [`PLOT_COPY_SLOTS`] times, once
//! per world copy, when the view straddles the antimeridian. Each copy needs its
//! own camera uniform (a single buffer would make every draw see the last
//! offset), so the slots are pre-created and only the visible ones are drawn.

use crate::gpu::GpuContext;
use crate::gpu::pipelines::{
    PlotUniform, create_plot_fill_pipeline, create_plot_line_pipeline, create_plot_point_pipeline,
    make_pipeline_layout, plot_bind_group_layout,
};
use crate::scene::plot::{BlendMode, ImagePattern, PlotCamera, PlotScene};

/// Maximum number of world copies of the plot geometry in one frame. The plane
/// camera clamp keeps the visible span under two worlds, so two is enough and
/// the third slot is slack.
pub const PLOT_COPY_SLOTS: usize = 3;

pub struct PlotPass {
    fill_pipelines: [wgpu::RenderPipeline; 4],
    line_pipelines: [wgpu::RenderPipeline; 4],
    point_pipelines: [wgpu::RenderPipeline; 4],
    bind_groups: [wgpu::BindGroup; PLOT_COPY_SLOTS],
    uniforms: [wgpu::Buffer; PLOT_COPY_SLOTS],
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    image_view: wgpu::TextureView,
    image_id: Option<u16>,
}

impl PlotPass {
    pub fn new(gpu: &GpuContext, format: wgpu::TextureFormat) -> Self {
        let layout = plot_bind_group_layout(&gpu.device);
        let pipeline_layout = make_pipeline_layout(&gpu.device, "ew_gis plot", &layout);
        let fill_pipelines = std::array::from_fn(|index| {
            create_plot_fill_pipeline(
                &gpu.device,
                format,
                &pipeline_layout,
                BlendMode::ALL[index],
            )
        });
        let line_pipelines = std::array::from_fn(|index| {
            create_plot_line_pipeline(
                &gpu.device,
                format,
                &pipeline_layout,
                BlendMode::ALL[index],
            )
        });
        let point_pipelines = std::array::from_fn(|index| {
            create_plot_point_pipeline(
                &gpu.device,
                format,
                &pipeline_layout,
                BlendMode::ALL[index],
            )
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
        let white = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis plot white image"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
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
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let image_view = white.create_view(&wgpu::TextureViewDescriptor::default());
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
            image_id: None,
        }
    }

    /// Upload the active image pattern used by `FillStyle::Image`. Geometry that
    /// carries UVs samples this texture; non-image fills never read it.
    pub fn set_image(&mut self, gpu: &GpuContext, id: u16, image: &ImagePattern) {
        if self.image_id == Some(id) {
            return;
        }
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis plot image"),
            size: wgpu::Extent3d {
                width: image.width.max(1),
                height: image.height.max(1),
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
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &image.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            wgpu::Extent3d {
                width: image.width.max(1),
                height: image.height.max(1),
                depth_or_array_layers: 1,
            },
        );
        self.image_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.image_id = Some(id);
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

    /// Write one camera, drawing a single copy (the 3D globe path).
    pub fn set_camera(&self, gpu: &GpuContext, camera: &PlotCamera) {
        self.set_cameras(gpu, std::slice::from_ref(camera));
    }

    /// Write one uniform per world copy; extra cameras beyond the slot count
    /// are ignored, and unused slots keep their previous matrix.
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

    /// Draw `copies` world copies of the three layers, in slot order. When the
    /// scene carries draw groups (the layered element path) the ranges are
    /// replayed in group order, so a low-order layer paints underneath a
    /// high-order one even across different primitives.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, scene: &PlotScene, copies: usize) {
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

    /// Draw one run of fill vertices, line instances and point instances.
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
            pass.draw(0..6, lines);
        }
        if !points.is_empty() {
            pass.set_pipeline(&self.point_pipelines[blend.index()]);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, scene.point_buffer.slice(..));
            pass.draw(0..6, points);
        }
    }
}
