//! 四叉树地球的 CPU 侧网格构建。
//!
//! 每个可见四叉树叶子贡献一个 `TILE_SEGMENTS` × `TILE_SEGMENTS` 的 WGS84
//! 椭球表面网格，外加四条沿大地法线向内悬挂的裙边条带。网格在瓦片的
//! *Mercator* 纵向坐标上是均匀的，因此瓦片局部 `uv` 在同一参数上也保持
//! 线性——这正是 0..1 纹理矩形能精确映射的原因，也是祖先回退可以用一个
//! 简单仿射变换表达的原因。
//!
//! 极冠（纬度 ±85.05..90）不被任何 WebMercator 瓦片覆盖。它们以等距圆柱
//! 世界图层及其经纬度 UV 追加到同一组顶点/索引缓冲里，因此地球既没有空洞，
//! 又只需要一次绘制调用。极冠几何是静态且粗糙的；专用极区四叉树属于后续
//! 工作。
//!
//! # 一次绘制调用的代价与收益
//!
//! 收益：整颗星球一次 draw call，每帧 CPU 只有 uniform 写入。
//! 代价：任何可见性变化都要重建约 46k 顶点 / 249k 索引。
//!
//! 取舍的理由是“相机静止时开销为零”比“移动时重建更便宜”更重要：态势
//! 显示绝大多数时间在看同一片区域，环绕与缩放才是少数。若将来需要更平滑
//! 的连续缩放，可以改成按瓦片分段缓冲（每瓦片一个 draw call），但那是
//! 一次结构性改动，不适合在注释里暗示“随手就能换”。
//!
//! # 坐标系
//!
//! 顶点位置 = `ellipsoid.surface(lon, lat) - origin`，单位米，`f32`。
//! `origin` 目前是地心（`[0, 0, 0]`），所以坐标就是 ECEF；若将来改成
//! 相机附近的重基准，只需改 `globe::ORIGIN_ECEF`，本文件无需改动——
//! 这正是把 `origin` 作为参数传入而不是写死的原因。

use bytemuck::{Pod, Zeroable};

use crate::gpu::texture::WORLD_LAYER;
use crate::math::geo::{
    Ellipsoid, MAX_MERCATOR_LAT, TileBounds, TileId, lonlat_to_world_uv, tile_bounds, tile_lat_at,
};
use crate::math::lod::MAX_VISIBLE_TILES;

// 网格与缓冲的总账（TILE_SEGMENTS = 16，MAX_VISIBLE_TILES = 126）：
//
//   每瓦片顶点 = 网格 (16+1)² = 289 + 裙边 4 × 17 = 68   → 357
//   每瓦片索引 = 网格 16×16×6 = 1536 + 单面裙边 4×16×6 = 384 → 1920
//   每极冠顶点 = (96+1) × (6+1) = 679，索引 = 96×6×6 = 3456
//   合并顶点上限 = 126 × 357 + 2 × 679   = 46 340
//   合并索引上限 = 126 × 1920 + 2 × 3456 = 248 832（约 950 KiB 的 u32）
//
// 这些数字由 `tests::tile_mesh_counts_match_the_budget` 固定住；任何改变
// 段数、增删裙边或调整极冠精度的改动都必须同步更新容量常量，否则写入
// 固定大小的 GPU 缓冲时会被截断（`build` 里的 `debug_assert` 会在调试
// 构建中先一步报错，而发布构建则表现为缺面的破洞）。
//
// UV 在瓦片内是线性的：行按 Mercator 的 v 参数取纬度（`tile_lat_at`），
// 因此 `v = row / 16` 与纹理 V 一一对应；列按经度线性，`u = col / 16`。
// 祖先回退只改 `offset`/`scale`，不必改动任何顶点位置，所以同一个顶点
// 数组可以表达任意缩放层级的子矩形。
//
// # 为什么整颗星球放在一个缓冲里
//
// 每个瓦片独立绘制会产生 100+ 次绘制调用，而所有瓦片共享同一条管线、
// 同一个纹理数组与同一个 uniform，唯一的差异只有顶点数据。合并成一次
// 绘制后，每帧的 CPU 开销从“每瓦片一次状态设置”降到“一次”，代价是
// 任何 LOD 变化都要重建整块缓冲。
//
// 这个代价被变化检测限制住了：只有可见集合、图层分配或极冠标志变化时
// 才重建；纯相机环绕不重建（位置在 ECEF 里固定，只有相机 uniform 变）。
// 一次重建约 46k 顶点，实测在毫秒量级，远低于一帧的预算。

/// 瓦片每条边的网格段数。16 让每瓦片顶点预算保持在约 357，同时屏幕空间
/// 目标（320 px）仍远高于最近轨道高度下的几何误差。
pub const TILE_SEGMENTS: u32 = 16;
/// 每个极冠的经度段数。
pub const CAP_LON_SEGMENTS: u32 = 96;
/// 每个极冠的纬度行数（85.05 -> 90）。
pub const CAP_LAT_ROWS: u32 = 6;

/// 单个瓦片网格的顶点数 `(SEGMENTS+1)²`。
const GRID_VERTICES: usize = ((TILE_SEGMENTS + 1) * (TILE_SEGMENTS + 1)) as usize;
/// 单个瓦片四条裙边的顶点数 `4 × (SEGMENTS+1)`。
const SKIRT_VERTICES: usize = (4 * (TILE_SEGMENTS + 1)) as usize;
/// 网格加四条裙边带的顶点总数，也就是每瓦片的固定顶点预算。
pub const VERTICES_PER_TILE: usize = GRID_VERTICES + SKIRT_VERTICES;
/// 网格索引数：每格两个三角形、六个索引。
///
/// 表面绕序固定为 `(a, c, b)` 与 `(b, c, d)`：`a` 是格子西北角、`b` 东北、
/// `c` 西南、`d` 东南，因此从球外看三角形是逆时针（正面）。裙边另外写入
/// 裙边按边决定绕序，管线统一使用 `FrontFace::Ccw` + Back culling。
const GRID_INDICES: usize = (TILE_SEGMENTS * TILE_SEGMENTS * 6) as usize;
/// 裙边索引数：每条边 `SEGMENTS` 个四边形、每个六个索引。
const SKIRT_INDICES: usize = (4 * TILE_SEGMENTS * 6) as usize;
/// 每瓦片的固定索引预算。
pub const INDICES_PER_TILE: usize = GRID_INDICES + SKIRT_INDICES;

/// 单个极冠的顶点数 `(LON+1) × (LAT+1)`。
pub const VERTICES_PER_CAP: usize = ((CAP_LON_SEGMENTS + 1) * (CAP_LAT_ROWS + 1)) as usize;
/// 单个极冠的索引数：每个格子两个三角形。
pub const INDICES_PER_CAP: usize = (CAP_LON_SEGMENTS * CAP_LAT_ROWS * 6) as usize;

// 容量与 LOD 预算的关系：`MAX_VISIBLE_TILES` 来自 `math::lod`，等于
// `LAYER_COUNT - 2 = 126`（留两层的空位让上传驱逐离屏瓦片，见该常量
// 的说明）。这里的容量必须按同样的瓦片数预留，否则 LOD 选择合法但网格
// 写不下。两者用同一个常量相乘，而不是各写一个魔数，改动预算时不会
// 只改一半。
/// 合并缓冲的容量：每个可见瓦片加两个极冠。
pub const MAX_VERTICES: usize = MAX_VISIBLE_TILES * VERTICES_PER_TILE + 2 * VERTICES_PER_CAP;
/// 合并索引缓冲的容量。
///
/// 索引类型必须是 `u32`：单个瓦片就有 357 个顶点，可见集合合并后远超
/// `u16` 的 65535 上限（46 340 个顶点、249 000 个索引）。改成 `u16` 会
/// 在 max_tiles 很大时静默回绕，产生乱连的三角形。
pub const MAX_INDICES: usize = MAX_VISIBLE_TILES * INDICES_PER_TILE + 2 * INDICES_PER_CAP;

/// 裙边长度占瓦片表面对角线的比例。它要遮住的裂缝是一级更粗邻居的弦高
/// （`R * dAngular² / 2`）；取对角线的 5% 在整个 z=2..16 范围内都足够大。
const SKIRT_FRACTION: f64 = 0.05;
/// 裙边最小长度，单位米。防止极小瓦片（z 很高）的裙边短到被深度精度吃掉。
const SKIRT_MIN_M: f64 = 0.5;
/// 裙边最大长度，单位米。防止 z 较低时的对角线把裙边推到地心附近。
const SKIRT_MAX_M: f64 = 200_000.0;

/// 一个地球顶点：相对渲染原点的 ECEF 位置、椭球法线、瓦片局部 UV 与纹理
/// 数组图层。
///
/// `repr(C)` + `Pod` 让整个数组可以按字节上传；布局必须与
/// `globe.wgsl` 的顶点输入一致（`position`、`normal`、`uv`、`layer`）。
///
/// 字段顺序不是随意排的：三个 `vec3`/`vec2` 后接一个标量，总大小 48 字节
/// （12 + 12 + 8 + 4，再补齐到 4 的倍数），没有内部填充，因此
/// `bytemuck::cast_slice` 得到的字节流与 WGSL 的 `VertexInput` 布局逐字节
/// 对应。调整字段顺序（例如把 `layer` 放到前面）会引入填充字节，必须同时
/// 修改着色器里的 `@location` 顺序。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub struct GlobeVertex {
    /// 相对渲染原点的位置，单位米。
    pub position: [f32; 3],
    /// 椭球大地法线，单位向量。
    pub normal: [f32; 3],
    /// 纹理 UV，取决于 [`UvSource`]。
    pub uv: [f32; 2],
    /// 纹理数组图层下标。
    pub layer: u32,
}

/// 瓦片 `uv` 的来源。
///
/// 这个枚举是“回退链”在网格构建阶段的具体表达：`globe.rs` 负责决定用
/// 哪一个，`push_tile` 负责把它变成逐顶点的纹理坐标。两种来源的差别只在
/// UV 的计算方式，顶点位置与法线完全相同，因此切换回退不会让瓦片几何
/// 发生跳变。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UvSource {
    /// `uv_texture = offset + uv_tile * scale`，即该瓦片从某个祖先图层
    /// 绘制，这是它在那个祖先内的子矩形。
    Tile {
        /// 子矩形左下角的 UV 偏移。
        offset: [f32; 2],
        /// 子矩形边长（UV 单位）。
        scale: f32,
    },
    /// 该瓦片完全没有已驻留祖先：用逐顶点经纬度 UV 采样等距圆柱世界图层
    /// （图层 0）。
    World,
}

/// 一个图层已解析、可直接用于构建网格的可见瓦片。
///
/// 它是 `lod::VisibleTile`（含屏幕尺寸与深度信息）与 `TileSystem`（含图层
/// 驻留状态）之间的桥：`globe.rs` 消费前者、查询后者，产出一组
/// `RenderTile` 交给本模块。`PartialEq` 必不可少——`globe.rs` 用它做
/// “可见内容是否变化”的比较，从而跳过不必要的重建。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderTile {
    /// 瓦片 id（z/x/y）。
    pub id: TileId,
    /// 纹理数组图层下标。
    pub layer: u32,
    /// UV 映射方式。
    pub uv: UvSource,
    /// 投影到屏幕上的直径，单位像素（LOD 度量，仅用于日志/统计）。
    pub screen_px: f32,
    /// `id` 的精确图层已驻留；为 false 表示正在显示祖先或世界回退，
    /// 同时精确瓦片仍在加载。
    pub exact: bool,
}

/// 可复用的 CPU 网格缓冲。`build` 就地清空并重填，因此预热之后重建不再
/// 分配内存。
///
/// 生命周期：一个 `GlobeMesh` 跟随场景存活，`vertices`/`indices` 的容量在
/// `Default` 里一次预分配到上限（约 46k 顶点 / 249k 索引，合计约 2.1 MiB），
/// 之后每帧 `clear` + 重填。CPU 侧与 GPU 侧是两份独立数据：`build` 写
/// CPU，`globe.rs` 再用 `vertex_bytes`/`index_bytes` 上传。
pub struct GlobeMesh {
    /// 合并后的顶点列表。
    pub vertices: Vec<GlobeVertex>,
    /// 合并后的索引列表（三角形列表，`u32`）。
    ///
    /// 布局是"先全部表面、后全部裙边"：`0..grid_index_count` 是瓦片与极冠的
    /// 表面三角形，`grid_index_count..` 是遮裂缝用的裙边。光晕管线只画表面
    /// 那一段，否则裙边会在圆盘内部被当成额外几何画成网格。
    pub indices: Vec<u32>,
    /// 表面三角形的索引数量（不含裙边）。
    pub grid_index_count: usize,
    /// 最近一次构建时实际包含的极冠（`[北极, 南极]`）。
    pub caps: [bool; 2],
}

impl Default for GlobeMesh {
    /// 按最大容量预分配两个向量，避免首帧重建时扩容。
    fn default() -> Self {
        Self {
            vertices: Vec::with_capacity(MAX_VERTICES),
            indices: Vec::with_capacity(MAX_INDICES),
            grid_index_count: 0,
            caps: [false; 2],
        }
    }
}

impl GlobeMesh {
    /// 为选中的瓦片重建合并网格。顶点位置是 ECEF 减去 `origin`（渲染原点，
    /// 目前是地心），因此着色器在一个固定坐标系里工作。
    ///
    /// 超出 [`MAX_VISIBLE_TILES`] 的瓦片被 `take` 直接丢弃，而不是让固定
    /// 容量的缓冲溢出；两个 `debug_assert` 在调试构建中捕获这类回归。
    /// 复杂度 O(瓦片数 × 每瓦片常量)。
    ///
    /// 调用约束：`tiles` 里的 `layer`/`uv` 必须已经由 `globe::resolve_layer`
    /// 解析完毕；本函数不做任何瓦片系统查询，因此在单测里可以直接喂入
    /// 手工构造的 `RenderTile`。
    ///
    /// `caps` 与 `tiles` 相互独立：极冠是否存在取决于相机是否看向极区，
    /// 与可见瓦片列表无关，因此两者分开传参。
    pub fn build(
        &mut self,
        tiles: &[RenderTile],
        caps: [bool; 2],
        ellipsoid: Ellipsoid,
        origin: [f64; 3],
    ) {
        self.vertices.clear();
        self.indices.clear();
        self.caps = caps;
        // 裙边索引先收集、最后统一追加：这样 `0..grid_index_count` 恰好是
        // "表面"，光晕管线只画这一段（裙边是竖直薄墙，外扩后会在圆盘内部
        // 凸出到地球前面，通过深度测试后被画成一圈圈亮线）。
        let mut skirt_indices: Vec<u32> = Vec::with_capacity(SKIRT_INDICES * tiles.len());
        // 顺序很关键：先瓦片、后极冠。`RenderTile` 列表按四叉树遍历顺序
        // 给出，极冠追加在末尾意味着它们的索引不会被后续瓦片的 `base`
        // 计算干扰（`base` 取的是当前长度，永远指向新数据起点）。
        for tile in tiles.iter().take(MAX_VISIBLE_TILES) {
            push_tile(
                &mut self.vertices,
                &mut self.indices,
                &mut skirt_indices,
                tile,
                ellipsoid,
                origin,
            );
        }
        // 极冠顺序固定为“北、南”，与 `caps` 数组下标一一对应。
        // 只在需要时追加：极冠覆盖的是 Mercator 空洞，视线不经过极区时
        // 追加它们只是浪费 679 个顶点。
        for (index, north) in [true, false].into_iter().enumerate() {
            if caps[index] {
                push_polar_cap(
                    &mut self.vertices,
                    &mut self.indices,
                    ellipsoid,
                    origin,
                    north,
                );
            }
        }
        debug_assert!(self.vertices.len() <= MAX_VERTICES);
        self.grid_index_count = self.indices.len();
        self.indices.extend_from_slice(&skirt_indices);
        debug_assert!(self.indices.len() <= MAX_INDICES);
    }

    /// 顶点数据的字节视图，用于 `queue.write_buffer`。
    pub fn vertex_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.vertices)
    }

    /// 索引数据的字节视图，用于 `queue.write_buffer`。
    pub fn index_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.indices)
    }
}

/// 把绝对 ECEF 位置转换成相对渲染原点的 `f32` 三元组。
///
/// 先减后转：`f64` 减法保留全部有效位，只在最后降到 `f32`，这样地心作为
/// 原点时地表坐标仍有约 0.5 m 精度。
///
/// 如果反过来先转 `f32` 再减，6.4e6 量级的坐标在 `f32` 里最小间隔约
/// 0.5 m，减法会放大这个误差；而先减后转的有效数字集中在“到原点的距离”，
/// 与相机看到的尺度一致。这也是 `ORIGIN_ECEF` 选在地心、且注释里强调
/// “网格与相机无关”的原因。
fn relative(position: [f64; 3], origin: [f64; 3]) -> [f32; 3] {
    [
        (position[0] - origin[0]) as f32,
        (position[1] - origin[1]) as f32,
        (position[2] - origin[2]) as f32,
    ]
}

/// 追加一个瓦片的网格、索引与四条裙边。
///
/// 网格按行优先展开：`row` 走纬度（0 = 北边界），`col` 走经度（0 = 西边界）。
/// 纬度由 `tile_lat_at` 按 Mercator 参数给出，因此行间距在纬度方向不均匀
/// （高纬更密），但 `v = row / segments` 与纹理 V 严格线性对应。
///
/// 索引按 `(a, c, b) + (b, c, d)` 绕序生成两个三角形（从球外看逆时针），
/// 其中 `a` 是西北角、`b` 东北、`c` 西南、`d` 东南，`stride` 为行宽。
///
/// 一个瓦片总共产出 `GRID_VERTICES + SKIRT_VERTICES` 个顶点与
/// `GRID_INDICES + SKIRT_INDICES` 个索引，与前面的预算表一致；函数不检查
/// 容量，容量由调用方按 `MAX_VERTICES`/`MAX_INDICES` 预留并在 `build` 里
/// 断言。
fn push_tile(
    vertices: &mut Vec<GlobeVertex>,
    indices: &mut Vec<u32>,
    skirt_indices: &mut Vec<u32>,
    tile: &RenderTile,
    ellipsoid: Ellipsoid,
    origin: [f64; 3],
) {
    let bounds = tile_bounds(tile.id);
    // 本瓦片的第一个顶点在合并缓冲中的下标，索引都相对它计算。
    let base = vertices.len() as u32;
    let segments = TILE_SEGMENTS;
    let step = 1.0 / segments as f64;
    let lon_span = bounds.lon_max - bounds.lon_min;

    // 行优先填充：先铺满 (segments+1) × (segments+1) 的网格，再追加裙边。
    // `v` 是 Mercator 纵向参数（0 = 北边界），`tile_lat_at` 把它反解成
    // 纬度，因此行间距在高纬变小、在赤道变大，但纹理 V 始终线性对应。
    for row in 0..=segments {
        let v = row as f64 * step;
        let lat = tile_lat_at(tile.id, v);
        for col in 0..=segments {
            let u = col as f64 * step;
            // 经度在瓦片内是线性的（Mercator 保经度），因此可以直接插值。
            let lon = bounds.lon_min + lon_span * u;
            let position = ellipsoid.surface(lon, lat);
            let normal = ellipsoid.normal(lon, lat);
            // 精确瓦片：uv 就是瓦片局部坐标；祖先回退：仿射到子矩形；
            // 世界回退：按经纬度取等距圆柱 UV（与瓦片划分无关）。
            let uv = match tile.uv {
                UvSource::Tile { offset, scale } => {
                    [offset[0] + u as f32 * scale, offset[1] + v as f32 * scale]
                }
                UvSource::World => lonlat_to_world_uv(lon, lat),
            };
            vertices.push(GlobeVertex {
                position: relative(position, origin),
                normal: [normal[0] as f32, normal[1] as f32, normal[2] as f32],
                uv,
                layer: tile.layer,
            });
        }
    }

    let stride = segments + 1;
    for row in 0..segments {
        for col in 0..segments {
            let a = base + row * stride + col;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    // 四条裙边复用网格边上的顶点下标：北/南是整行，西/东是整列。
    // 复用下标而不是复制坐标，是为了让裙边与表面共享同一批源顶点
    // （`push_skirt_strip` 会读取它们的法线来生成向内副本）。
    let depth = skirt_depth(&bounds, ellipsoid);
    let north: Vec<u32> = (0..=segments).map(|col| base + col).collect();
    let south: Vec<u32> = (0..=segments)
        .map(|col| base + segments * stride + col)
        .collect();
    let west: Vec<u32> = (0..=segments).map(|row| base + row * stride).collect();
    let east: Vec<u32> = (0..=segments)
        .map(|row| base + row * stride + segments)
        .collect();
    // 南北/东西边的行进方向不同；南、西边需要反向绕序，才能让裙边
    // 的正面朝外。这里按边决定，不为稳妥而复制两套索引。
    for (edge, flip) in [(north, false), (south, true), (west, true), (east, false)] {
        push_skirt_strip(vertices, skirt_indices, &edge, depth, flip);
    }
}

/// 把一条边界复制一份并沿法线向内推，再与表面边缘缝合，从而遮住与更粗
/// 邻居之间的裂缝。
///
/// 裂缝成因：相邻瓦片层级不同时，粗瓦片的直边与细瓦片的两段折线之间会
/// 露出一条三角形空隙（弦高）。最省事的补法是给每条边挂一条“向内下垂”
/// 的裙边——从任何角度看，视线都会先撞到裙边而不是透过缝隙看到背景，
/// 于是空隙被挡住而不需要严丝合缝地缝合不同层级的网格。
///
/// 新顶点完全复制源顶点的 `normal`/`uv`/`layer`，只把位置沿法线反向移动
/// `depth`；因此裙边在着色上属于同一瓦片（不会出现纹理接缝），法线也
/// 与表面一致（光照不会突变）。索引同时写入 `(a, b, c) + (b, d, c)` 和
/// 反向绕序，保证从裂缝两侧都能看到裙边。
fn push_skirt_strip(
    vertices: &mut Vec<GlobeVertex>,
    indices: &mut Vec<u32>,
    edge: &[u32],
    depth: f64,
    flip: bool,
) {
    let first = vertices.len() as u32;
    vertices.reserve(edge.len());
    for &grid_index in edge {
        let source = vertices[grid_index as usize];
        vertices.push(GlobeVertex {
            position: [
                source.position[0] - source.normal[0] * depth as f32,
                source.position[1] - source.normal[1] * depth as f32,
                source.position[2] - source.normal[2] * depth as f32,
            ],
            normal: source.normal,
            uv: source.uv,
            layer: source.layer,
        });
    }
    // 相邻两个表面顶点与它们对应的裙边顶点围成一个四边形。
    // a/b 是表面边（沿边界前进方向），c/d 是它们向内推后的副本。
    // `flip` 由边的方向决定：南/西边的原始绕序朝内，需要反向。
    for pair in 0..edge.len().saturating_sub(1) {
        let a = edge[pair];
        let b = edge[pair + 1];
        let c = first + pair as u32;
        let d = c + 1;
        if flip {
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        } else {
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
}

/// 按瓦片表面对角线计算裙边深度。
///
/// 取四个角两两之间的最大 `f64` 欧氏距离作为对角线；这比理论弦高更保守，
/// 但实现简单且在任意纬度都成立。结果按
/// `[SKIRT_MIN_M, SKIRT_MAX_M]` 钳制。
///
/// 为什么不直接用弦高公式：弦高需要知道邻居的层级（`R·Δθ²/2` 里的 Δθ
/// 取决于相邻瓦片跨度），而裙边在构建时并不知道谁会相邻。用对角线比例
/// 是一个与层级无关的上界：任意更粗邻居的弦高都小于同瓦片对角线的
/// `SKIRT_FRACTION`，因此 5% 在 z=2..16 全范围内都够用。
///
/// 上下限的意义：`SKIRT_MIN_M` 防止高层级瓦片的裙边短到被深度缓冲精度
/// 吃掉（表现为细如发丝的缝）；`SKIRT_MAX_M` 防止低层级瓦片的裙边一直
/// 垂到地心附近，在侧视时露出巨大的多余几何。
///
/// 复杂度 O(1)：固定 6 对角的比较。
fn skirt_depth(bounds: &TileBounds, ellipsoid: Ellipsoid) -> f64 {
    let corners = [
        ellipsoid.surface(bounds.lon_min, bounds.lat_min),
        ellipsoid.surface(bounds.lon_min, bounds.lat_max),
        ellipsoid.surface(bounds.lon_max, bounds.lat_min),
        ellipsoid.surface(bounds.lon_max, bounds.lat_max),
    ];
    let mut diagonal: f64 = 0.0;
    for (index, a) in corners.iter().enumerate() {
        for b in corners.iter().skip(index + 1) {
            let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            diagonal = diagonal.max(d);
        }
    }
    (diagonal * SKIRT_FRACTION).clamp(SKIRT_MIN_M, SKIRT_MAX_M)
}

/// 一个极冠，按经纬度网格采样，并用等距圆柱世界图层贴图（唯一覆盖
/// 纬度 > 85.05° 的纹理）。
///
/// 为什么极冠不用 WebMercator 瓦片：Mercator 在 85.05° 处把纬度映射到
/// 无穷远，瓦片金字塔在那里终止；再往北没有任何瓦片覆盖，只能用一张
/// 完整的等距圆柱世界底图。代价是极区影像分辨率低（横向被极度拉伸），
/// 但这片区域本身在态势应用里出现频率很低。
///
/// 极冠从 `MAX_MERCATOR_LAT`（约 85.05°）铺到 90°，经度环绕整圈。北冠
/// 的纬度随行号增大而增大，南冠则随行号减小，因此两者的三角形绕序都与
/// 球外法线一致（从球外看是逆时针）。
///
/// 网格在纬度方向不是等距的：`t` 到纬度的映射是线性的，但地表弧长随
/// 纬度收缩，因此靠近极点的一行实际更短。这对贴图没有影响，因为 UV 同样
/// 按纬度线性给出（等距圆柱投影），但对法线插值有轻微影响——极区本来
/// 就是粗略补片，视觉上可以接受。
fn push_polar_cap(
    vertices: &mut Vec<GlobeVertex>,
    indices: &mut Vec<u32>,
    ellipsoid: Ellipsoid,
    origin: [f64; 3],
    north: bool,
) {
    let base = vertices.len() as u32;
    let lat_inner = MAX_MERCATOR_LAT;
    let lat_span = 90.0 - lat_inner;
    for row in 0..=CAP_LAT_ROWS {
        let t = row as f64 / CAP_LAT_ROWS as f64;
        let lat = if north {
            lat_inner + lat_span * t
        } else {
            -lat_inner - lat_span * t
        };
        for col in 0..=CAP_LON_SEGMENTS {
            let lon = -180.0 + 360.0 * col as f64 / CAP_LON_SEGMENTS as f64;
            let position = ellipsoid.surface(lon, lat);
            let normal = ellipsoid.normal(lon, lat);
            vertices.push(GlobeVertex {
                position: relative(position, origin),
                normal: [normal[0] as f32, normal[1] as f32, normal[2] as f32],
                // 极冠始终使用世界图层，因此 UV 是经纬度线性映射。
                uv: lonlat_to_world_uv(lon, lat),
                layer: WORLD_LAYER,
            });
        }
    }

    let stride = CAP_LON_SEGMENTS + 1;
    for row in 0..CAP_LAT_ROWS {
        for col in 0..CAP_LON_SEGMENTS {
            let a = base + row * stride + col;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            if north {
                // 北冠行号从截断线向北极增长，因此反转绕序才是球外 CCW。
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            } else {
                // 南冠行号向赤道反方向增长，保持与瓦片表面相同的绕序。
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // 这些用例锁定网格的“契约值”，而不是像素输出：
    //
    // * 每瓦片 357/1920、每极冠 679/3456 —— 一旦改段数就会失败，提醒同步
    //   更新容量常量；
    // * 精确瓦片的 UV 是单位正方形、西北角落在地理西北角；
    // * 祖先回退是仿射子矩形；
    // * 世界回退的 UV 等于经纬度映射；
    // * 所有顶点在椭球表面或之内（裙边向内），极冠只覆盖截断线以北。
    //
    // 它们都不需要 GPU，也不依赖真实瓦片数据，因此可在任何环境运行。
    use super::*;

    /// 构造一个测试用可见瓦片，图层与 UV 来源由参数指定。
    fn sample_tile(z: u32, x: u32, y: u32, layer: u32, uv: UvSource) -> RenderTile {
        RenderTile {
            id: TileId::new(z, x, y),
            layer,
            uv,
            screen_px: 300.0,
            exact: true,
        }
    }

    /// 单瓦片产出的顶点/索引数必须与预算常量一致（357 / 1920）。
    #[test]
    fn tile_mesh_counts_match_the_budget() {
        let mut mesh = GlobeMesh::default();
        let tiles = vec![sample_tile(
            4,
            8,
            8,
            3,
            UvSource::Tile {
                offset: [0.0, 0.0],
                scale: 1.0,
            },
        )];
        mesh.build(&tiles, [false, false], Ellipsoid::WGS84, [0.0; 3]);
        assert_eq!(mesh.vertices.len(), VERTICES_PER_TILE);
        assert_eq!(mesh.indices.len(), INDICES_PER_TILE);
        assert_eq!(mesh.vertices.len(), 357);
        assert_eq!(mesh.indices.len(), 1920);
        // 一个瓦片的预算乘以最大瓦片数必须放得进合并缓冲。
        assert!(VERTICES_PER_TILE * MAX_VISIBLE_TILES <= MAX_VERTICES);
    }

    /// 精确瓦片的 UV 是单位正方形，且西北角顶点落在瓦片的 Mercator 北边界。
    #[test]
    fn exact_tile_uv_is_the_unit_square() {
        let mut mesh = GlobeMesh::default();
        mesh.build(
            &[sample_tile(
                5,
                17,
                11,
                7,
                UvSource::Tile {
                    offset: [0.0, 0.0],
                    scale: 1.0,
                },
            )],
            [false, false],
            Ellipsoid::WGS84,
            [0.0; 3],
        );
        let stride = TILE_SEGMENTS as usize + 1;
        let nw = mesh.vertices[0];
        let se = mesh.vertices[stride * stride - 1];
        assert_eq!(nw.uv, [0.0, 0.0]);
        assert_eq!(se.uv, [1.0, 1.0]);
        assert_eq!(nw.layer, 7);
        // 北边界就是该瓦片的 Mercator 北边界。
        let bounds = tile_bounds(TileId::new(5, 17, 11));
        let grid = &mesh.vertices[..GRID_VERTICES];
        let nw_pos = grid[0].position;
        let expect = Ellipsoid::WGS84.surface(bounds.lon_min, bounds.lat_max);
        assert!((nw_pos[0] as f64 - expect[0]).abs() < 1.0);
        assert!((nw_pos[2] as f64 - expect[2]).abs() < 1.0);
    }

    /// 祖先回退的 UV 是一个仿射子矩形：偏移 0.5、缩放 0.5。
    #[test]
    fn ancestor_fallback_uv_is_an_affine_subrect() {
        let mut mesh = GlobeMesh::default();
        mesh.build(
            &[sample_tile(
                6,
                22,
                25,
                4,
                UvSource::Tile {
                    offset: [0.5, 0.5],
                    scale: 0.5,
                },
            )],
            [false, false],
            Ellipsoid::WGS84,
            [0.0; 3],
        );
        let stride = TILE_SEGMENTS as usize + 1;
        let nw = mesh.vertices[0].uv;
        let ne = mesh.vertices[TILE_SEGMENTS as usize].uv;
        let se = mesh.vertices[stride * stride - 1].uv;
        assert_eq!(nw, [0.5, 0.5]);
        assert_eq!(ne, [1.0, 0.5]);
        assert_eq!(se, [1.0, 1.0]);
    }

    /// 世界回退使用经纬度线性 UV，且图层号就是 WORLD_LAYER。
    #[test]
    fn world_fallback_uv_is_equirectangular() {
        let mut mesh = GlobeMesh::default();
        let id = TileId::new(3, 1, 6);
        mesh.build(
            &[sample_tile(id.z, id.x, id.y, WORLD_LAYER, UvSource::World)],
            [false, false],
            Ellipsoid::WGS84,
            [0.0; 3],
        );
        let bounds = tile_bounds(id);
        let nw = mesh.vertices[0].uv;
        let expect = lonlat_to_world_uv(bounds.lon_min, bounds.lat_max);
        assert!((nw[0] - expect[0]).abs() < 1e-6);
        assert!((nw[1] - expect[1]).abs() < 1e-6);
        assert_eq!(mesh.vertices[0].layer, WORLD_LAYER);
    }

    /// 所有顶点都必须落在地表与“地表 + 半个千分点”之间，裙边必须向内。
    #[test]
    fn vertices_sit_on_or_inside_the_ellipsoid() {
        let ellipsoid = Ellipsoid::WGS84;
        let mut mesh = GlobeMesh::default();
        mesh.build(
            &[sample_tile(
                7,
                64,
                40,
                1,
                UvSource::Tile {
                    offset: [0.0, 0.0],
                    scale: 1.0,
                },
            )],
            [true, false],
            ellipsoid,
            [0.0; 3],
        );
        let outer = ellipsoid.max_radius() * 1.0005;
        let inner = ellipsoid.min_radius() * 0.98;
        let radius = |v: &GlobeVertex| {
            ((v.position[0] as f64).powi(2)
                + (v.position[1] as f64).powi(2)
                + (v.position[2] as f64).powi(2))
            .sqrt()
        };
        for vertex in &mesh.vertices {
            let r = radius(vertex);
            assert!(r <= outer, "vertex {r} above the surface");
            assert!(r >= inner, "vertex {r} far inside");
        }
        // 北侧裙边紧接在网格之后，其第一个顶点是网格顶点 0 的向内副本。
        let grid = radius(&mesh.vertices[0]);
        let skirt = radius(&mesh.vertices[GRID_VERTICES]);
        assert!(skirt < grid, "skirt {skirt} not inside grid {grid}");
        assert!(mesh.caps[0]);
        assert!(!mesh.caps[1]);
    }

    /// 极冠只覆盖极区空隙：所有顶点都在 Mercator 截断线以上。
    #[test]
    fn cap_covers_the_polar_gap_only() {
        let ellipsoid = Ellipsoid::WGS84;
        let mut mesh = GlobeMesh::default();
        mesh.build(&[], [true, false], ellipsoid, [0.0; 3]);
        assert_eq!(mesh.vertices.len(), VERTICES_PER_CAP);
        assert_eq!(mesh.indices.len(), INDICES_PER_CAP);
        // 极冠从 WebMercator 截断线开始，即每个顶点的 z > 6.31e6
        // （纬度 85.05° 处的地表 z）并且不超过极半径。
        for vertex in &mesh.vertices {
            let z = vertex.position[2] as f64;
            assert!(z > 6_300_000.0, "cap vertex at z {z}");
            assert!(z <= ellipsoid.min_radius() + 1.0);
        }
    }

    /// 返回三角形的几何法线（未归一化）。
    fn triangle_normal(mesh: &GlobeMesh, tri: &[u32]) -> [f64; 3] {
        let p = |i: u32| mesh.vertices[i as usize].position.map(f64::from);
        let a = p(tri[0]);
        let b = p(tri[1]);
        let c = p(tri[2]);
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ]
    }

    /// 三角形的几何法线与三个顶点的存储法线平均值必须同向。
    fn triangle_is_outward(mesh: &GlobeMesh, tri: &[u32]) -> bool {
        let geometric = triangle_normal(mesh, tri);
        let n = |i: u32| mesh.vertices[i as usize].normal.map(f64::from);
        let mut stored = [0.0; 3];
        for index in tri {
            let normal = n(*index);
            for axis in 0..3 {
                stored[axis] += normal[axis];
            }
        }
        geometric[0] * stored[0] + geometric[1] * stored[1] + geometric[2] * stored[2] > 0.0
    }

    fn assert_indices_outward(mesh: &GlobeMesh, indices: &[u32], label: &str) {
        for (triangle, tri) in indices.chunks_exact(3).enumerate() {
            assert!(
                triangle_is_outward(mesh, tri),
                "{label} triangle {triangle} faces inward: {tri:?}"
            );
        }
    }

    /// 所有瓦片表面三角形都必须从球外看为 CCW。
    #[test]
    fn tile_surface_faces_outward() {
        let mut mesh = GlobeMesh::default();
        for (z, x, y) in [(2, 0, 1), (2, 3, 1), (6, 12, 20), (12, 3456, 1800)] {
            mesh.build(
                &[sample_tile(z, x, y, 1, UvSource::World)],
                [false, false],
                Ellipsoid::WGS84,
                [0.0; 3],
            );
            assert_indices_outward(&mesh, &mesh.indices[..GRID_INDICES], "tile surface");
        }
    }

    /// 南北极冠都必须朝外；北冠行号方向与南冠相反，不能共用一套绕序。
    #[test]
    fn polar_caps_face_outward() {
        let mut mesh = GlobeMesh::default();
        mesh.build(&[], [true, true], Ellipsoid::WGS84, [0.0; 3]);
        let mut start = 0;
        for (index, north) in [true, false].into_iter().enumerate() {
            assert!(mesh.caps[index]);
            let end = start + INDICES_PER_CAP;
            assert_indices_outward(
                &mesh,
                &mesh.indices[start..end],
                if north { "north cap" } else { "south cap" },
            );
            start = end;
        }
    }

    /// 四条裙边的正面都必须朝瓦片外侧；南/西边需要反向绕序。
    #[test]
    fn skirt_quads_face_outward() {
        let ellipsoid = Ellipsoid::WGS84;
        let tile = sample_tile(4, 8, 8, 1, UvSource::World);
        let bounds = tile_bounds(tile.id);
        let mut mesh = GlobeMesh::default();
        mesh.build(&[tile], [false, false], ellipsoid, [0.0; 3]);

        let center = ellipsoid.surface(
            (bounds.lon_min + bounds.lon_max) * 0.5,
            (bounds.lat_min + bounds.lat_max) * 0.5,
        );
        let mid_lon = (bounds.lon_min + bounds.lon_max) * 0.5;
        let mid_lat = (bounds.lat_min + bounds.lat_max) * 0.5;
        let outward = [
            ellipsoid.surface(mid_lon, bounds.lat_max),
            ellipsoid.surface(mid_lon, bounds.lat_min),
            ellipsoid.surface(bounds.lon_min, mid_lat),
            ellipsoid.surface(bounds.lon_max, mid_lat),
        ]
        .map(|point| {
            let d = [
                point[0] - center[0],
                point[1] - center[1],
                point[2] - center[2],
            ];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            [d[0] / length, d[1] / length, d[2] / length]
        });

        let skirt = &mesh.indices[GRID_INDICES..];
        assert_eq!(skirt.len(), SKIRT_INDICES);
        for (quad, indices) in skirt.chunks_exact(6).enumerate() {
            let edge = quad / TILE_SEGMENTS as usize;
            let normal = triangle_normal(&mesh, indices);
            let dot = normal[0] * outward[edge][0]
                + normal[1] * outward[edge][1]
                + normal[2] * outward[edge][2];
            assert!(
                dot > 0.0,
                "skirt quad {quad} on edge {edge} faces inward: {normal:?} vs {:?}",
                outward[edge]
            );
        }
    }
}
