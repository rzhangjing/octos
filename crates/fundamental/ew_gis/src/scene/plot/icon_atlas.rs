//! Dedicated PNG icon atlas for the instanced plot-icon pass.

use std::collections::HashMap;

use crate::gpu::GpuContext;
use crate::scene::plot::icon_image::{IconLibrary, load_icon_bytes};
use ew_gis_icons::IconAssetId;

pub const ICON_ATLAS_SIZE: u32 = 4096;
const PADDING: u32 = 2;

#[derive(Clone, Copy, Debug)]
pub struct IconAtlasEntry {
    pub uv: [f32; 4],
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PlotIconInstance {
    pub center_size: [f32; 4],
    pub rotation: f32,
    pub _pad: [f32; 3],
    pub uv_rect: [f32; 4],
    pub tint: [f32; 4],
}

pub struct IconAtlas {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    entries: HashMap<IconAssetId, IconAtlasEntry>,
    shelf_x: u32,
    shelf_y: u32,
    shelf_height: u32,
}

impl IconAtlas {
    pub fn new(gpu: &GpuContext, library: &IconLibrary) -> Result<Self, String> {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis plot icon atlas"),
            size: wgpu::Extent3d {
                width: ICON_ATLAS_SIZE,
                height: ICON_ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ew_gis plot icon sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let mut atlas = Self {
            texture,
            view,
            sampler,
            entries: HashMap::new(),
            shelf_x: 1,
            shelf_y: 1,
            shelf_height: 0,
        };
        for entry in library.entries() {
            atlas.add_bytes(gpu, entry.id, &entry.png_bytes)?;
        }
        Ok(atlas)
    }

    pub fn add_bytes(
        &mut self,
        gpu: &GpuContext,
        id: IconAssetId,
        png_bytes: &[u8],
    ) -> Result<IconAtlasEntry, String> {
        if self.entries.contains_key(&id) {
            return Ok(self.entries[&id]);
        }
        let bitmap = load_icon_bytes(png_bytes)?;
        let width = bitmap.width;
        let height = bitmap.height;
        let (x, y) = self.allocate(width, height)?;
        let aligned_row = ((width * 4 + 255) / 256) * 256;
        let mut padded = vec![0u8; aligned_row as usize * height as usize];
        for row in 0..height {
            for col in 0..width {
                let source = ((row * width + col) * 4) as usize;
                let target = (row * aligned_row + col * 4) as usize;
                let a = bitmap.rgba[source + 3];
                let alpha = a as u16;
                padded[target] = ((bitmap.rgba[source] as u16 * alpha) / 255) as u8;
                padded[target + 1] = ((bitmap.rgba[source + 1] as u16 * alpha) / 255) as u8;
                padded[target + 2] = ((bitmap.rgba[source + 2] as u16 * alpha) / 255) as u8;
                padded[target + 3] = a;
            }
        }
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &padded,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let entry = IconAtlasEntry {
            uv: [
                x as f32 / ICON_ATLAS_SIZE as f32,
                y as f32 / ICON_ATLAS_SIZE as f32,
                (x + width) as f32 / ICON_ATLAS_SIZE as f32,
                (y + height) as f32 / ICON_ATLAS_SIZE as f32,
            ],
            width,
            height,
        };
        self.entries.insert(id, entry);
        Ok(entry)
    }

    fn allocate(&mut self, width: u32, height: u32) -> Result<(u32, u32), String> {
        if width + PADDING * 2 > ICON_ATLAS_SIZE || height + PADDING * 2 > ICON_ATLAS_SIZE {
            return Err("icon is larger than the atlas".to_string());
        }
        if self.shelf_x + width + PADDING > ICON_ATLAS_SIZE {
            self.shelf_x = 0;
            self.shelf_y += self.shelf_height + PADDING;
            self.shelf_height = 0;
        }
        if self.shelf_y + height + PADDING > ICON_ATLAS_SIZE {
            return Err("plot icon atlas is full".to_string());
        }
        let x = self.shelf_x;
        let y = self.shelf_y;
        self.shelf_x += width + PADDING;
        self.shelf_height = self.shelf_height.max(height);
        Ok((x, y))
    }

    pub fn entry(&self, id: IconAssetId) -> Option<IconAtlasEntry> {
        self.entries.get(&id).copied()
    }
}
