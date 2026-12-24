//! Native `wgpu` renderer for the visual-assets 3D preview layer.
//!
//! The six scene previews are procedural ray-marched shaders. They use the same
//! theme colors as the 2D component library and do not depend on WebGL,
//! WebGPU, or a browser runtime.

use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use thiserror::Error;

/// Width used for cached scene previews in the client adapter.
pub const PREVIEW_WIDTH: u32 = 640;
/// Height used for cached scene previews in the client adapter.
pub const PREVIEW_HEIGHT: u32 = 360;

const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A native wgpu rendering failure.
#[derive(Debug, Error)]
pub enum RenderError {
    /// No adapter was available for the requested backend.
    #[error("no suitable GPU adapter: {0}")]
    Adapter(String),
    /// The device or pipeline could not be created.
    #[error("GPU device error: {0}")]
    Device(String),
    /// Reading the rendered texture back failed.
    #[error("GPU readback failed: {0}")]
    Readback(String),
    /// Encoding the rendered image failed.
    #[error("image encoding failed: {0}")]
    Image(#[from] image::ImageError),
}

/// The six 3D preview scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SceneId {
    /// Smart city digital twin.
    SmartCity,
    /// Smart park operations.
    SmartPark,
    /// Smart energy grid.
    SmartEnergy,
    /// Aerospace ground control.
    AerospaceOps,
    /// AI compute cluster.
    AiCompute,
    /// Cyber-security operations.
    CyberSec,
}

impl SceneId {
    /// Every implemented scene.
    pub const ALL: [Self; 6] = [
        Self::SmartCity,
        Self::SmartPark,
        Self::SmartEnergy,
        Self::AerospaceOps,
        Self::AiCompute,
        Self::CyberSec,
    ];

    /// Stable scene identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::SmartCity => "smart-city",
            Self::SmartPark => "smart-park",
            Self::SmartEnergy => "smart-energy",
            Self::AerospaceOps => "aerospace-ops",
            Self::AiCompute => "ai-compute",
            Self::CyberSec => "cyber-sec",
        }
    }

    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::SmartCity => "智慧城市",
            Self::SmartPark => "智慧园区",
            Self::SmartEnergy => "智慧能源",
            Self::AerospaceOps => "航天测控",
            Self::AiCompute => "智算集群",
            Self::CyberSec => "网络安全",
        }
    }

    fn numeric(self) -> u32 {
        match self {
            Self::SmartCity => 0,
            Self::SmartPark => 1,
            Self::SmartEnergy => 2,
            Self::AerospaceOps => 3,
            Self::AiCompute => 4,
            Self::CyberSec => 5,
        }
    }
}

/// Colors applied to a rendered scene.
#[derive(Clone, Copy, Debug)]
pub struct ScenePalette {
    /// Primary accent.
    pub primary: [f32; 3],
    /// Secondary accent.
    pub secondary: [f32; 3],
    /// Background / fog color.
    pub background: [f32; 3],
}

impl ScenePalette {
    /// Derive a palette from a visual-assets theme.
    pub fn from_theme(theme: &visual_assets::Theme) -> Self {
        Self {
            primary: parse_hex(theme.primary),
            secondary: parse_hex(theme.secondary),
            background: parse_hex(theme.background),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    scene: [u32; 4],
    primary: [f32; 4],
    secondary: [f32; 4],
    background: [f32; 4],
    resolution: [f32; 2],
    padding: [f32; 2],
}

impl Uniforms {
    fn new(scene: SceneId, palette: ScenePalette, width: u32, height: u32) -> Self {
        Self {
            scene: [scene.numeric(), 0, 0, 0],
            primary: [
                palette.primary[0],
                palette.primary[1],
                palette.primary[2],
                1.0,
            ],
            secondary: [
                palette.secondary[0],
                palette.secondary[1],
                palette.secondary[2],
                1.0,
            ],
            background: [
                palette.background[0],
                palette.background[1],
                palette.background[2],
                1.0,
            ],
            resolution: [width as f32, height as f32],
            padding: [0.0, 0.0],
        }
    }
}

/// A reusable headless wgpu scene renderer.
pub struct SceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buffer: wgpu::Buffer,
}

impl SceneRenderer {
    /// Create a headless GPU renderer.
    pub fn new() -> Result<Self, RenderError> {
        pollster::block_on(Self::new_async())
    }

    async fn new_async() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|error| RenderError::Adapter(error.to_string()))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("visual-assets-gpu device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                ..Default::default()
            })
            .await
            .map_err(|error| RenderError::Device(error.to_string()))?;

        let shader_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("visual-assets-gpu shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let compilation = shader.get_compilation_info().await;
        if let Some(error) = shader_scope.pop().await {
            let messages = compilation
                .messages
                .iter()
                .map(|message| format!("{:?}: {}", message.message_type, message.message))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(RenderError::Device(format!("{error}; {messages}")));
        }
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visual-assets-gpu bind group layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("visual-assets-gpu pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("visual-assets-gpu scene pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visual-assets-gpu uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visual-assets-gpu bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            uniform_buffer,
        })
    }

    /// Render one scene to RGBA8 pixels.
    pub fn render_rgba(
        &self,
        scene: SceneId,
        palette: ScenePalette,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        let width = width.max(1);
        let height = height.max(1);
        let uniforms = Uniforms::new(scene, palette, width, height);
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("visual-assets-gpu target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("visual-assets-gpu encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("visual-assets-gpu pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(palette.background[0]),
                            g: f64::from(palette.background[1]),
                            b: f64::from(palette.background[2]),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        let unpadded_bytes_per_row = width * 4;
        let padded_bytes_per_row = unpadded_bytes_per_row
            .div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visual-assets-gpu readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| RenderError::Readback(error.to_string()))?;
        receiver
            .recv()
            .map_err(|error| RenderError::Readback(error.to_string()))?
            .map_err(|error| RenderError::Readback(error.to_string()))?;

        let mapped = buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|error| RenderError::Readback(error.to_string()))?;
        let mut pixels = vec![0_u8; (width * height * 4) as usize];
        for row in 0..height as usize {
            let source = &mapped[row * padded_bytes_per_row as usize
                ..row * padded_bytes_per_row as usize + unpadded_bytes_per_row as usize];
            let target = &mut pixels[row * unpadded_bytes_per_row as usize
                ..(row + 1) * unpadded_bytes_per_row as usize];
            target.copy_from_slice(source);
        }
        drop(mapped);
        buffer.unmap();
        Ok(pixels)
    }

    /// Render one scene as PNG bytes.
    pub fn render_png(
        &self,
        scene: SceneId,
        palette: ScenePalette,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        let pixels = self.render_rgba(scene, palette, width, height)?;
        let mut png = Vec::new();
        PngEncoder::new(&mut png).write_image(
            &pixels,
            width.max(1),
            height.max(1),
            ExtendedColorType::Rgba8,
        )?;
        Ok(png)
    }

    /// Render all six scenes with the default preview resolution.
    pub fn render_all(
        &self,
        palette: ScenePalette,
        width: u32,
        height: u32,
    ) -> Result<Vec<(SceneId, Vec<u8>)>, RenderError> {
        SceneId::ALL
            .into_iter()
            .map(|scene| Ok((scene, self.render_png(scene, palette, width, height)?)))
            .collect()
    }
}

/// Render one scene PNG with a one-shot renderer.
pub fn render_png(
    scene: SceneId,
    palette: ScenePalette,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    SceneRenderer::new()?.render_png(scene, palette, width, height)
}

fn parse_hex(value: &str) -> [f32; 3] {
    let value = value.trim_start_matches('#');
    u32::from_str_radix(value, 16)
        .map(|value| {
            [
                ((value >> 16) & 0xff) as f32 / 255.0,
                ((value >> 8) & 0xff) as f32 / 255.0,
                (value & 0xff) as f32 / 255.0,
            ]
        })
        .unwrap_or([0.35, 0.9, 0.72])
}

#[cfg(test)]
mod tests {
    use super::*;
    use visual_assets::ThemeId;

    #[test]
    fn scene_catalog_has_six_named_scenes() {
        assert_eq!(SceneId::ALL.len(), 6);
        let ids: std::collections::HashSet<_> =
            SceneId::ALL.iter().map(|scene| scene.id()).collect();
        assert_eq!(ids.len(), 6);
        assert!(SceneId::ALL.iter().all(|scene| !scene.label().is_empty()));
    }

    #[test]
    fn theme_palettes_are_populated() {
        let palette = ScenePalette::from_theme(ThemeId::CampusJade.theme());
        assert!(palette.primary.iter().any(|channel| *channel > 0.0));
        assert!(palette.secondary.iter().any(|channel| *channel > 0.0));
        assert!(palette.background.iter().all(|channel| *channel < 0.5));
    }

    #[test]
    #[ignore = "requires a native wgpu adapter"]
    fn renders_all_scenes_on_a_gpu() {
        let renderer = SceneRenderer::new().expect("wgpu renderer");
        let palette = ScenePalette::from_theme(ThemeId::CampusJade.theme());
        for (scene, png) in renderer
            .render_all(palette, 160, 90)
            .expect("render scenes")
        {
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{}", scene.id());
        }
    }
}
