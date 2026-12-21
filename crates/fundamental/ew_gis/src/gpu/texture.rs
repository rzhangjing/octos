//! 固定的 512×512 RGBA8 纹理数组，共 128 层。
//!
//! 第 0 层预留给等距圆柱世界底图（地球瓦片的父级/根回退）。第 1..128
//! 层是 LRU 瓦片堆。这个堆必须同时容纳"所有可见瓦片"**和**它们在新瓦片流式加载
//! 期间回退到的祖先：按 512×512×4 字节计算，64 层的数组（63 MiB）在缩放过程中
//! 就会驱逐瓦片，于是平面不断丢失父级、把格子翻回世界底图。128 层要占用 128 MiB
//! 显存，但能让整个过渡期常驻。
//!
//! 上传速率由 `TileSystem` 限制，本类型不做过节流——它只负责层的分配与写入。

use lru::LruCache;
use std::num::NonZeroUsize;

use crate::gpu::GpuContext;
use crate::math::geo::TileId;

/// 单块瓦片的边长（像素）。也是世界底图的边长。
///
/// 之所以固定为 512：所有 provider 都会把解码结果缩放到这个尺寸，着色器里的
/// 瓦片 UV 因此可以是常量，图集层也就能按固定偏移寻址。
pub const TILE_SIZE: u32 = 512;
/// 纹理数组的层数：1 层世界底图 + 127 层瓦片。
///
/// 这是一个显存与"过渡期常驻"之间的折中：128 MiB 在桌面显卡上可以接受，而
/// 更小的数组会在缩放时反复驱逐父级瓦片。
pub const LAYER_COUNT: u32 = 128;
/// 世界底图占用的层号。所有瓦片层都从 1 开始，因此着色器看到 layer 0 就知道
/// 该画"根底图"而不是具体瓦片。
pub const WORLD_LAYER: u32 = 0;
/// 可分配给瓦片的层数（总层数减掉世界底图那一层）。
const TILE_LAYERS: usize = (LAYER_COUNT - 1) as usize;

/// 每层瓦片的完整 mip 链级数：512 → 256 → … → 1，共 10 级。
///
/// 512 是 2 的幂，所以 `1 + 1/4 + 1/16 + …` 的链正好是基础层的 4/3，显存
/// 增加 33%（128 MiB → 约 170.7 MiB）。代价一次性，收益是掠射角（地球边缘、
/// 平面远裁剪面附近）不再用 L0 采样，`min_filter` 才有意义。
pub const MIP_LEVELS: u32 = 10;

/// 粗层级永不被驱逐的层级上限（z0..=2）。
///
/// 这些瓦片是每一块更深瓦片回退时的祖先链，而且总共只有 21 块。一旦 LRU 在深度
/// 缩放时把它们驱逐，随后的缩小就找不到祖先可画，只能用程序化世界底图填满屏幕，
/// 直到粗层级被重新取回——用户看到的就是"旧底图又回来了"。
pub const PROTECTED_MAX_Z: u32 = 2;

/// 纹理数组 + 采样器 + 瓦片到层的 LRU 映射。
///
/// 层号是着色器的输入（`Uint32` 属性），因此"哪块瓦片在哪一层"必须与实例数据
/// 严格一致；本类型是这件事的唯一权威，`TileSystem` 只在 `upload` 之后读取返回
/// 的层号。
///
/// GPU 资源生命周期：纹理与采样器在构造时创建一次，之后**永不重建**；瓦片内容
/// 通过 `Queue::write_texture` 原地覆盖某一层。因为写入是排队执行的，旧内容在被
/// GPU 用完之前不需要保留，这也是这里不做双缓冲的原因。
///
/// 不变量：
/// - `resident` 的每个值都落在 `[1, LAYER_COUNT)`；
/// - `resident.len() <= TILE_LAYERS`；
/// - 同一层在一个时刻只被一块瓦片占用（`next_free_layer` 单调增，回绕由 LRU
///   复用保证）。
pub struct TileArray {
    /// 128 层的 RGBA8 纹理数组本体。
    pub texture: wgpu::Texture,
    /// `D2Array` 视图，绑定给瓦片/地球管线。
    pub view: wgpu::TextureView,
    /// 线性过滤 + Clamp 采样器，与视图一起绑定。
    pub sampler: wgpu::Sampler,
    /// 瓦片 → 数组层的映射，按 LRU 顺序维护（`get` 会提升为 MRU）。
    resident: LruCache<TileId, u8>,
    /// 下一个尚未使用过的层号；只在缓存未满时消费。
    next_free_layer: u8,
    /// 累计驱逐次数，用于 HUD 与验收统计。
    pub evictions: u64,
    /// 累计上传次数，用于 HUD 与验收统计。
    pub uploads: u64,
}

impl TileArray {
    /// 创建纹理数组、`D2Array` 视图与采样器，并把世界底图写入第 0 层。
    ///
    /// `world_rgba` 必须是 512×512×4 字节，否则触发断言——尺寸不符会在上传时
    /// 造成跨层覆盖，属于无法恢复的编程错误，尽早失败比渲出花屏更好。
    ///
    /// 复杂度 O(1)（忽略一次 1 MiB 的纹理上传）。
    pub fn new(gpu: &GpuContext, world_rgba: &[u8]) -> Self {
        assert_eq!(
            world_rgba.len(),
            (TILE_SIZE * TILE_SIZE * 4) as usize,
            "world base map must be a 512x512 RGBA image"
        );

        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis tile array"),
            size: wgpu::Extent3d {
                width: TILE_SIZE,
                height: TILE_SIZE,
                depth_or_array_layers: LAYER_COUNT,
            },
            mip_level_count: MIP_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            // 只需要被采样和被写入：不做渲染附件，也不回读。
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("ew_gis tile array view"),
            format: None,
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            usage: None,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: Some(LAYER_COUNT),
            swizzle: Default::default(),
        });
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ew_gis tile sampler"),
            // Clamp：瓦片 UV 恰好落在 [0,1]，钳制可以避免相邻层被线性采样串色。
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            // 有完整 mip 链之后，级间插值必须用线性，否则层级边界会出现一条
            // 可见的"硬接缝"。
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            // 4× 各向异性：地球边缘是极端掠射角，各向同性过滤会把 512² 的瓦片
            // 压成一条模糊的横带；各向异性只多花采样单元，不增加显存。
            anisotropy_clamp: 4,
            ..Default::default()
        });

        // 世界底图写进第 0 层，同时生成整条 mip 链。`upload_mip_chain` 负责
        // 行对齐（512/256/128/64 的行宽天然是 256 的倍数，更小的级会逐行填充）。
        upload_mip_chain(&gpu.queue, &texture, WORLD_LAYER, world_rgba);

        let mut resident = LruCache::new(NonZeroUsize::new(TILE_LAYERS).unwrap());
        // 让缓存从一开就是"满序"状态；第一次上传之前没有任何瓦片占用层。
        let _ = &mut resident;

        Self {
            texture,
            view,
            sampler,
            resident,
            // 层 0 是底图，瓦片从 1 开始。
            next_free_layer: 1,
            evictions: 0,
            uploads: 0,
        }
    }

    /// 查询某块瓦片并把它标记为 MRU，返回所在的数组层。
    ///
    /// `LruCache::get` 会提升顺序，因此"刚被画过"的瓦片不会在下一帧被驱逐。
    /// 返回 `None` 表示尚未上传。
    pub fn lookup(&mut self, id: TileId) -> Option<u8> {
        self.resident.get(&id).copied()
    }

    /// 找出最久未使用、且允许驱逐的常驻瓦片。
    ///
    /// `LruCache::iter` 从最近使用到最久未使用排列，所以"最后一个通过保护过滤
    /// 的瓦片"就是最冷的可驱逐者；`PROTECTED_MAX_Z` 及更粗的层级被跳过，保证
    /// 祖先链常驻。复杂度 O(常驻数量)，最坏 127 次比较。
    fn coldest_evictable(&self) -> Option<(TileId, u8)> {
        let mut candidate = None;
        for (id, layer) in self.resident.iter() {
            if id.z > PROTECTED_MAX_Z {
                candidate = Some((*id, *layer));
            }
        }
        candidate
    }

    /// 瓦片当前是否常驻（不改变 LRU 顺序）。
    ///
    /// 与 [`Self::lookup`] 的区别是它只 `peek`，因此请求路径上的检查不会把
    /// 瓦片误提升为 MRU，从而不干扰真正的"最近被绘制"顺序。
    pub fn contains(&self, id: TileId) -> bool {
        self.resident.peek(&id).is_some()
    }

    /// 上传一块已解码的 512×512 RGBA 瓦片，返回使用的层号。
    ///
    /// 三种情况：
    /// 1. 瓦片已常驻：复用原层（同时提升为 MRU），不消耗新层；
    /// 2. 缓存已满：优先驱逐"最冷且可驱逐"的瓦片；若全部受保护（理论不可达，
    ///    因为 z>2 的层总能被驱逐），退回 `pop_lru` 兜底；
    /// 3. 缓存未满：消费一个从未用过的层。
    ///
    /// 字节数校验失败时只告警并返回 `None`：一块坏瓦片不应该打断整帧上传。
    /// 复杂度 O(常驻数量)（驱逐路径），上传本身是一次 1 MiB 的 GPU 写。
    pub fn upload(&mut self, gpu: &GpuContext, id: TileId, rgba: &[u8]) -> Option<u8> {
        if rgba.len() != (TILE_SIZE * TILE_SIZE * 4) as usize {
            log::warn!(
                "tile {:?} has {} bytes, expected {}",
                id,
                rgba.len(),
                TILE_SIZE * TILE_SIZE * 4
            );
            return None;
        }

        let layer = if let Some(layer) = self.resident.get(&id).copied() {
            // 已常驻：原地覆盖同一层，避免重复占用（重传同一瓦片时常见）。
            layer
        } else {
            let layer = if self.resident.len() >= TILE_LAYERS {
                match self.coldest_evictable() {
                    Some((evicted, layer)) => {
                        self.resident.pop(&evicted);
                        self.evictions += 1;
                        layer
                    }
                    None => {
                        // 兜底路径：所有常驻瓦片都在保护层级内，只能牺牲最冷的
                        // 那块。计数同样累加，便于在统计里发现异常配置。
                        let (_evicted, layer) = self.resident.pop_lru().expect("LRU is non-empty");
                        self.evictions += 1;
                        layer
                    }
                }
            } else {
                let layer = self.next_free_layer;
                // `saturating_add`：u8 上界 255 大于 127，实际不会饱和，但这样
                // 写可以避免任何溢出路径上的 panic。
                self.next_free_layer = self.next_free_layer.saturating_add(1);
                layer
            };
            self.resident.put(id, layer);
            layer
        };

        // 一次写入 L0 并生成整条 mip 链：CPU 侧多做约 33% 的降采样，换来掠射角
        // 不再出现纹理走样（显存 +33%，帧内采样反而更快）。
        upload_mip_chain(&gpu.queue, &self.texture, layer as u32, rgba);
        self.uploads += 1;
        Some(layer)
    }

    /// 当前被占用的非保留层数量（0..=127）。
    ///
    /// 注意注释历史上写作 0..=63（那是 64 层数组时代的范围）；128 层之后实际上界
    /// 是 127。该值不含第 0 层的世界底图。
    pub fn used_layers(&self) -> usize {
        self.resident.len()
    }

    /// 常驻瓦片数量，与 [`Self::used_layers`] 相同，语义上更强调"块数"。
    pub fn resident_count(&self) -> usize {
        self.resident.len()
    }
}

/// 把一层 512×512 的 RGBA8 图像连同它的完整 mip 链写进纹理数组。
///
/// 每级都调用一次 `Queue::write_texture`（10 次，而不是 1 次），因为 wgpu 的
/// 队列写不能跨级填充。总字节数从 1 MiB 变成约 1.33 MiB，属于一次性上传成本。
///
/// 降采样用 2×2 盒式平均。纹理是 `Rgba8UnormSrgb`，严格做法应在线性光下平均
/// （sRGB 解码 → 平均 → 编码）；这里直接平均字节，结果略偏暗，但地图瓦片的
/// 视觉差异不可见，而省掉了每像素两次幂运算。
fn upload_mip_chain(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, rgba: &[u8]) {
    let mut size = TILE_SIZE;
    let mut level_data = rgba.to_vec();
    for level in 0..MIP_LEVELS {
        if level > 0 {
            level_data = downsample_half(&level_data, size);
            size /= 2;
        }
        write_level(queue, texture, layer, level, size, &level_data);
    }
}

/// 2×2 盒式降采样：`src` 是 `src_size` 见方的 RGBA8，返回边长减半的新图。
fn downsample_half(src: &[u8], src_size: u32) -> Vec<u8> {
    let dst = src_size / 2;
    let src_stride = src_size as usize * 4;
    let mut out = vec![0u8; (dst * dst * 4) as usize];
    for y in 0..dst as usize {
        for x in 0..dst as usize {
            let top = (2 * y) * src_stride + (2 * x) * 4;
            let bottom = top + src_stride;
            for channel in 0..4 {
                let sum = u16::from(src[top + channel])
                    + u16::from(src[top + 4 + channel])
                    + u16::from(src[bottom + channel])
                    + u16::from(src[bottom + 4 + channel]);
                out[(y * dst as usize + x) * 4 + channel] = ((sum + 2) / 4) as u8;
            }
        }
    }
    out
}

/// 写一级 mip。行宽不足 256 字节的级（32 及以下）逐行填充到
/// [`wgpu::COPY_BYTES_PER_ROW_ALIGNMENT`]，否则 `write_texture` 会拒绝。
#[allow(clippy::manual_is_multiple_of)] // Keep MSRV at Rust 1.85.
fn write_level(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    layer: u32,
    level: u32,
    size: u32,
    data: &[u8],
) {
    let row_bytes = size as usize * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let extent = wgpu::Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    };
    let origin = wgpu::Origin3d {
        x: 0,
        y: 0,
        z: layer,
    };

    if row_bytes % align == 0 {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes as u32),
                rows_per_image: Some(size),
            },
            extent,
        );
        return;
    }

    let mut padded = vec![0u8; align * size as usize];
    for row in 0..size as usize {
        padded[row * align..row * align + row_bytes]
            .copy_from_slice(&data[row * row_bytes..(row + 1) * row_bytes]);
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin,
            aspect: wgpu::TextureAspect::All,
        },
        &padded,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(align as u32),
            rows_per_image: Some(size),
        },
        extent,
    );
}
