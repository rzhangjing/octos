//! 四叉树 LOD 地球场景。
//!
//! `GlobeScene` 持有整个可见四叉树的合并顶点/索引缓冲。几何存放在“ECEF
//! 减去固定渲染原点”的坐标系里（原点取地心），因此纯粹的相机环绕只需要
//! 重写相机 uniform：只有 LOD 选择、图集图层分配或极冠状态变化时才重建
//! 网格。
//!
//! 图层分配在这里解析，而不在遍历过程中解析：已驻留精确图层的可见瓦片用
//! `uv = 0..1` 绘制；精确图层仍在加载的瓦片退回到最近的已驻留祖先，用
//! 仿射子矩形 UV 绘制；完全没有已驻留祖先的瓦片退回等距圆柱世界图层
//! （图层 0），使用经纬度 UV。这正是第二阶段规范要求的父级回退链，也是
//! 首批帧不会出现空洞的原因。
//!
//! # 帧流程
//!
//! 1. `lod::select` 依据相机与上一帧的 `split` 集合选出可见瓦片（带去抖）；
//! 2. 对每个瓦片解析图层与 UV，并统计精确/回退数量；
//! 3. 回退瓦片同时请求自身与直接父级（`TileSystem` 内部去重）；
//! 4. 仅当瓦片列表或极冠标志变化时重建网格并上传；
//! 5. 更新统计，返回本帧快照。
//!
//! 纯相机环绕不触发第 4 步，因此环绕的每帧成本只有 uniform 更新与一次
//! 绘制调用。
//!
//! # 容量
//!
//! 两块缓冲按 `MAX_VERTICES`/`MAX_INDICES`（含全部可见瓦片与两个极冠）
//! 一次分配，之后不再增长；`globe_mesh` 解释了这些数字的推导。

use std::collections::HashSet;
use std::time::Instant;

use crate::gpu::GpuContext;
use crate::gpu::texture::WORLD_LAYER;
use crate::math::camera::GlobeCamera;
use crate::math::geo::{Ellipsoid, TileId};
use crate::math::lod::{self, LodConfig, LodStats, MAX_VISIBLE_TILES};
use crate::scene::globe_mesh::{GlobeMesh, MAX_INDICES, MAX_VERTICES};
use crate::tiles::TileSystem;

pub use crate::scene::globe_mesh::{GlobeVertex, RenderTile, UvSource};

/// 渲染原点在 ECEF 中的位置，单位米。取地心可以让网格与相机无关（无需
/// 每帧重定基准）；此时 `f32` 顶点精度在地表约为 0.5 m，在允许的最低轨道
/// 高度（2 km）上相当于 0.35 px。
pub const ORIGIN_ECEF: [f64; 3] = [0.0, 0.0, 0.0];

/// 单个地球帧的统计信息，用于 HUD 与性能诊断。
///
/// 字段分三类：可见性（`visible_tiles`/`exact_tiles`/`fallback_tiles`/
/// `max_depth`）、几何（`vertices`/`indices`/`draw_calls`）、重建
/// （`rebuilds`/`rebuild_ms`/`geometry_changed`）。验收脚本用
/// `geometry_changed` 判断“这一帧是否真的重建了网格”，从而区分“相机
/// 移动导致的丢帧”与“重建导致的丢帧”。
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobeStats {
    /// 本帧可见瓦片数（已解析图层，实际进入网格）。
    pub visible_tiles: usize,
    /// 其中绘制精确图层的瓦片数。
    pub exact_tiles: usize,
    /// 其中使用祖先或世界图层回退的瓦片数。
    pub fallback_tiles: usize,
    /// 可见瓦片的最大四叉树层级。
    pub max_depth: u32,
    /// 上传的顶点数。
    pub vertices: usize,
    /// 上传的索引数。
    pub indices: usize,
    /// 本帧的绘制调用数：有索引就是 1，否则 0。
    pub draw_calls: u32,
    /// 自启动以来完成的几何重建次数。
    pub rebuilds: u64,
    /// 最近一次重建的 CPU 耗时（构建网格 + 上传缓冲），单位毫秒。
    pub rebuild_ms: f64,
    /// 本帧是否重建了几何（LOD/图层/极冠发生变化）。
    pub geometry_changed: bool,
    /// 本帧 LOD 选择过程的内部统计。
    pub lod: LodStats,
}

/// 四叉树 LOD 地球场景。
///
/// 顶点与索引缓冲按最大容量预分配一次，之后每帧只做写入与绘制，不再分配
/// GPU 资源；`mesh` 与 `scratch` 复用 CPU 侧容量，因此稳态下重建不产生
/// 堆分配。
///
/// 字段分成四组：
///
/// * **GPU**：`vertex_buffer`/`index_buffer` 及其计数；
/// * **本帧结果**：`tiles`（已解析图层）与 `stats`；
/// * **配置**：`config`（LOD 预算、椭球）与 `origin`；
/// * **内部状态**：`mesh`（CPU 网格）、`scratch`（下一帧的瓦片列表）、
///   `split`（上一帧的分裂集合，用于 LOD 去抖）、`caps`。
///
/// 不变量：`index_count`/`vertex_count` 始终与最近一次成功上传的网格一致；
/// 未发生重建时它们保持上一帧的值，因此 HUD 显示的是“当前缓冲里有什么”
/// 而不是“这一帧想建什么”。
pub struct GlobeScene {
    /// 合并后的顶点缓冲，容量为 [`MAX_VERTICES`]。
    pub vertex_buffer: wgpu::Buffer,
    /// 合并后的索引缓冲（`u32`），容量为 [`MAX_INDICES`]。
    pub index_buffer: wgpu::Buffer,
    /// 本帧有效的索引数量。
    pub index_count: u32,
    /// 本帧表面三角形（瓦片 + 极冠，不含裙边）的索引数量。
    pub grid_index_count: u32,
    /// 本帧有效的顶点数量。
    pub vertex_count: u32,
    /// 最近一次上传的可见瓦片（图层与 UV 映射已解析）。
    pub tiles: Vec<RenderTile>,
    /// 本帧统计信息。
    pub stats: GlobeStats,
    /// LOD 配置（瓦片预算、屏幕误差阈值、椭球）。
    pub config: LodConfig,
    /// 渲染原点，单位米。
    pub origin: [f64; 3],
    /// CPU 侧网格缓冲（顶点、索引、极冠标志）。
    mesh: GlobeMesh,
    /// 本帧构建中的瓦片列表；构建完成后与 `tiles` 交换。
    scratch: Vec<RenderTile>,
    /// 上一帧选择结果中的“已分裂”瓦片集合，传给 LOD 选择以避免抖动。
    split: HashSet<TileId>,
    /// 极冠是否需要绘制（`[北极, 南极]`），与瓦片列表一起参与变化检测。
    caps: [bool; 2],
}

impl GlobeScene {
    /// 创建场景：按最大容量分配两块 GPU 缓冲，并按环境变量确定 LOD 配置。
    ///
    /// 两块缓冲的 `usage` 都带 `COPY_DST`，因为它们在重建时被整块覆盖；
    /// 顶点缓冲额外带 `VERTEX`、索引缓冲额外带 `INDEX`。
    pub fn new(gpu: &GpuContext) -> Self {
        let config = LodConfig::from_env();
        let device = &gpu.device;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis globe tile vertices"),
            size: (MAX_VERTICES * std::mem::size_of::<GlobeVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis globe tile indices"),
            size: (MAX_INDICES * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // 启动时记录一次容量，方便判断显存占用是否符合预期。
        log::info!(
            "globe LOD: {}; buffers {} vertices / {} indices ({:.1} MiB)",
            config.label(),
            MAX_VERTICES,
            MAX_INDICES,
            ((MAX_VERTICES * std::mem::size_of::<GlobeVertex>()
                + MAX_INDICES * std::mem::size_of::<u32>()) as f64)
                / (1024.0 * 1024.0)
        );
        Self {
            vertex_buffer,
            index_buffer,
            index_count: 0,
            grid_index_count: 0,
            vertex_count: 0,
            tiles: Vec::with_capacity(config.max_tiles),
            stats: GlobeStats::default(),
            config,
            origin: ORIGIN_ECEF,
            mesh: GlobeMesh::default(),
            scratch: Vec::with_capacity(config.max_tiles),
            split: HashSet::with_capacity(config.max_tiles),
            caps: [false; 2],
        }
    }

    /// 本场景使用的椭球（来自 LOD 配置）。
    ///
    /// 供渲染层与图标叠层取同一份椭球参数；不要在别处另写 `Ellipsoid::WGS84`，
    /// 否则配置成其它椭球时会出现两层几何不一致。
    pub fn ellipsoid(&self) -> Ellipsoid {
        self.config.ellipsoid
    }

    /// 为当前相机选择 LOD 集合、解析纹理图层，并仅在肉眼可见的内容真正
    /// 变化时重建合并网格。
    ///
    /// 变化检测用“新瓦片列表 != 旧瓦片列表 或 极冠标志变化”：瓦片的
    /// `id/layer/uv/exact` 都参与 `PartialEq`，所以图层分配变化（例如某层
    /// 刚加载完成）也会触发重建。只移动相机而可见集合不变时，这里不做任何
    /// GPU 上传。返回本帧统计信息。
    ///
    /// 复杂度：O(可见瓦片数 + 变化时的网格顶点数)。
    pub fn update(
        &mut self,
        gpu: &GpuContext,
        camera: &GlobeCamera,
        tiles: &mut TileSystem,
        aspect: f64,
        viewport_height: f64,
    ) -> GlobeStats {
        let selection = lod::select(camera, aspect, viewport_height, &self.config, &self.split);
        self.split = selection.split;

        self.scratch.clear();
        let mut exact = 0usize;
        let mut fallback = 0usize;
        for visible in &selection.tiles {
            let (layer, uv, is_exact) = resolve_layer(tiles, visible.id);
            if is_exact {
                exact += 1;
            } else {
                fallback += 1;
                // 目标仍是精确瓦片；同时请求直接父级，让回退链在精确瓦片
                // 就绪前逐步变清晰（两者都已被 TileSystem 去重）。
                tiles.request(visible.id);
                if let Some(parent) = visible.id.parent() {
                    tiles.request(parent);
                }
            }
            self.scratch.push(RenderTile {
                id: visible.id,
                layer,
                uv,
                screen_px: visible.screen_px as f32,
                exact: is_exact,
            });
        }
        // LOD 选择本身按 max_tiles 截断，这里再断言一次以捕获回归。
        debug_assert!(
            self.scratch.len() <= MAX_VISIBLE_TILES,
            "LOD budget exceeded"
        );

        let caps = selection.stats.caps;
        let changed = self.scratch != self.tiles || caps != self.caps;
        if changed {
            let start = Instant::now();
            self.mesh
                .build(&self.scratch, caps, self.config.ellipsoid, self.origin);
            let vertex_bytes = self.mesh.vertex_bytes();
            // 空网格时跳过写入：`write_buffer` 对 0 长度虽然允许，但
            // 跳过可以省一次命令编码。
            if !vertex_bytes.is_empty() {
                gpu.queue.write_buffer(&self.vertex_buffer, 0, vertex_bytes);
            }
            let index_bytes = self.mesh.index_bytes();
            if !index_bytes.is_empty() {
                gpu.queue.write_buffer(&self.index_buffer, 0, index_bytes);
            }
            self.vertex_count = self.mesh.vertices.len() as u32;
            self.index_count = self.mesh.indices.len() as u32;
            self.grid_index_count = self.mesh.grid_index_count as u32;
            self.stats.rebuilds += 1;
            self.stats.rebuild_ms = start.elapsed().as_secs_f64() * 1000.0;
            self.caps = caps;
            // 交换而不是克隆：`tiles` 拿到本帧列表，`scratch` 回收旧列表的
            // 容量供下一帧复用。
            std::mem::swap(&mut self.tiles, &mut self.scratch);
        }

        self.stats.visible_tiles = self.tiles.len();
        self.stats.exact_tiles = exact;
        self.stats.fallback_tiles = fallback;
        self.stats.max_depth = self.tiles.iter().map(|tile| tile.id.z).max().unwrap_or(0);
        self.stats.vertices = self.vertex_count as usize;
        self.stats.indices = self.index_count as usize;
        // 整个地球在一次绘制调用中完成；没有索引时不需要绘制。
        self.stats.draw_calls = u32::from(self.index_count > 0);
        self.stats.geometry_changed = changed;
        self.stats.lod = selection.stats;
        self.stats
    }

    /// 合并缓冲的顶点容量。
    pub fn max_vertices() -> usize {
        MAX_VERTICES
    }

    /// 合并缓冲的索引容量。
    pub fn max_indices() -> usize {
        MAX_INDICES
    }
}

/// 解析某个可见瓦片从哪一层纹理数组绘制，以及该层的 UV 变换。
///
/// 返回 `(图层下标, UV 来源, 是否为精确图层)`。
/// 先查精确图层；没有则沿父链逐级向上，每上升一级缩放系数翻倍，并把
/// 子瓦片的偏移换算成父图层内的归一化子矩形；全部祖先都不驻留时退回
/// 世界图层（经纬度 UV）。
///
/// 复杂度 O(深度)，最大 24 级左右；祖先查找命中即返回，因此首次命中通常
/// 在 1~2 步内。
fn resolve_layer(tiles: &mut TileSystem, id: TileId) -> (u32, UvSource, bool) {
    if let Some(layer) = tiles.array.lookup(id) {
        return (
            layer as u32,
            UvSource::Tile {
                offset: [0.0, 0.0],
                scale: 1.0,
            },
            true,
        );
    }
    // scale 表示“当前祖先覆盖的范围是子瓦片的多少倍”；初始为 1（自身），
    // 每上升一级乘 2。
    let mut child = id;
    let mut scale = 1.0f32;
    while let Some(parent) = child.parent() {
        scale *= 2.0;
        if let Some(layer) = tiles.array.lookup(parent) {
            // 子瓦片在父瓦片内的偏移：先算出父空间的坐标差，再除以 scale
            // 归一化到 0..1。
            let u0 = (id.x as f32 - parent.x as f32 * scale) / scale;
            let v0 = (id.y as f32 - parent.y as f32 * scale) / scale;
            return (
                layer as u32,
                UvSource::Tile {
                    offset: [u0, v0],
                    scale: 1.0 / scale,
                },
                false,
            );
        }
        child = parent;
    }
    // 连世界图层都没有的祖先：用等距圆柱世界图层兜底，保证不出洞。
    (WORLD_LAYER, UvSource::World, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::globe_mesh::{
        INDICES_PER_CAP, INDICES_PER_TILE, VERTICES_PER_CAP, VERTICES_PER_TILE,
    };

    /// 缓冲容量必须覆盖一次完整 LOD 选择，并锁定每瓦片的顶点/索引数。
    #[test]
    fn capacity_covers_a_full_lod_set() {
        // 缓冲布局是“每个可见瓦片的网格 + 裙边”，再加两个极冠。固定
        // 每瓦片的计数，这样网格改动不会悄悄撑爆固定容量的缓冲。
        assert_eq!(VERTICES_PER_TILE, 357);
        assert_eq!(INDICES_PER_TILE, 1920);
        assert_eq!(
            MAX_VERTICES,
            MAX_VISIBLE_TILES * VERTICES_PER_TILE + 2 * VERTICES_PER_CAP
        );
        assert_eq!(
            MAX_INDICES,
            MAX_VISIBLE_TILES * INDICES_PER_TILE + 2 * INDICES_PER_CAP
        );
        let scene_capacity = GlobeScene::max_vertices();
        assert_eq!(scene_capacity, MAX_VERTICES);
    }

    /// 渲染原点就是椭球中心，因此顶点坐标就是原始 ECEF。
    #[test]
    fn origin_is_the_ellipsoid_centre() {
        assert_eq!(ORIGIN_ECEF, [0.0, 0.0, 0.0]);
        // 顶点坐标因此是纯 ECEF；最大坐标是长半轴，远在 f32 整数精度
        // 范围之内（这也是可以放心用 f32 存顶点的前提）。
        assert!(Ellipsoid::WGS84.max_radius() < f32::MAX as f64);
    }
}
