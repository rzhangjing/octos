//! 2D 可见瓦片选择与实例化。
//!
//! 每个可见目标瓦片生成一个 `TileInstance`。如果精确图集图层缺失，就采样
//! 最近的已驻留祖先（带正确的子级 UV 子矩形）；如果没有祖先驻留，则采样
//! 图层 0（等距圆柱世界底图）。3D 地球在 `scene::globe` 里用同样的方式
//! 解析图层；本路径自第一阶段以来未改变。
//!
//! 列扫描在**展开后**的瓦片空间中进行：跨越日期变更线的视野还会产出邻接
//! 世界的列，每一列带自己的平面偏移，而图集查找使用回绕后的瓦片 id。这才
//! 让内容能从 180°E 跨到 180°W 而不至于让地图无限重复。相机中心始终被限制
//! 在 ±180° 内，因此最多只会在自有世界旁边多出一个世界。
//!
//! Web Mercator 瓦片止于 ±85.051128°，但平面覆盖 ±90°。两条极带用采样
//! 图层 0 的四边形补齐，该图层的等距圆柱 V 轴一直延伸到极点。
//!
//! # 关键不变量
//!
//! * 实例的 `center` 是**相对**相机中心的平面偏移，不是绝对坐标；这样
//!   顶点着色器只做一次加法，且 `f32` 精度不会被绝对坐标吃掉。
//! * `size` 由经纬度跨度乘半径换算成米，与实例位置使用同一套换算，因此
//!   贴图不会在瓦片边缘拉伸。
//! * `uv_rect` 与 `layer` 一一对应：同一个 `layer` 下不同瓦片可以有不同
//!   `uv_rect`（祖先回退），但同一个 `uv_rect` 不会跨图层复用。
//! * `visible_ids` 是去重后的集合，`instances` 则可能包含同一瓦片的两份
//!   拷贝（跨接缝时）；两者的计数不同是正常的。
//!
//! # 复杂度
//!
//! 单次 `update` 为 O(可见瓦片数 + 列数)，最坏被 `MAX_VISIBLE_TILES`
//! 截断；图集查找与祖先查找各为 O(1) 与 O(深度)。
//!
//! # 接缝处理的三种情况
//!
//! 设相机中心在经度 `c`、可见半宽为 `h`：
//!
//! | 情况 | 条件 | 结果 |
//! |------|------|------|
//! | 完全在界内 | `c-h ≥ -180` 且 `c+h ≤ 180` | 列号全在 `[0, n)`，一份世界 |
//! | 跨东接缝 | `c+h > 180` | 列号超过 `n-1`，回绕成拷贝 1 |
//! | 跨西接缝 | `c-h < -180` | 列号为负，回绕成拷贝 -1 |
//!
//! 纬度方向没有环绕：越过极点时由极带四边形接管，行号被钳进金字塔。
//! 这正是 `visible_range` 里 `y0.min(y1)` 与 `tile_row` 的钳制要处理的
//! 情形。

use bytemuck::{Pod, Zeroable};

use crate::gpu::texture::{TileArray, WORLD_LAYER};
use crate::math::camera::PlaneCamera;
use crate::math::geo::{
    EARTH_RADIUS, MAX_MERCATOR_LAT, TileId, lonlat_to_plane, lonlat_to_tile, tile_bounds,
    tile_uv_on_world,
};
use crate::tiles::TileSystem;

/// 角度转弧度的换算系数。
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;
/// 每个瓦片两个三角形，这个上限远高于钳制后缩放范围内的最大可见数量。
const MAX_VISIBLE_TILES: usize = 1024;
/// 单次视野允许产出的世界拷贝数上限。相机钳制把可见经度跨度限制在两个
/// 世界以内，因此只有在钳制逻辑回归时才会出现第三份拷贝。
const MAX_WORLD_COPIES: i64 = 2;

/// 一个瓦片实例的 GPU 数据。
///
/// `repr(C)` + `Pod` 允许按字节整体上传；字段布局必须与 `plane.wgsl` 中的
/// 实例结构一致。`center` 是相对相机中心平面的偏移（`f32` 足够：偏移量
/// 不会超过几个地球周长），而不是绝对 ECEF 坐标。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TileInstance {
    /// 瓦片中心相对相机中心的平面偏移，单位米。
    pub center: [f32; 2],
    /// 瓦片在平面上的宽高，单位米。
    pub size: [f32; 2],
    /// 图集 UV 矩形 `(u0, v0, u1, v1)`。
    pub uv_rect: [f32; 4],
    /// 纹理数组图层下标。
    pub layer: u32,
}

/// 单帧平面场景统计。
///
/// 这些值都来自最近一次 [`PlaneScene::update`]，用于 HUD 与验收脚本。
/// `visible_tiles` 与 `world_copies` 的关系：跨接缝时同一个瓦片会在两份
/// 拷贝里各计一次实例，因此 `visible_tiles / world_copies` 才是平均每份
/// 世界的瓦片数。
#[derive(Clone, Copy, Debug, Default)]
pub struct PlaneStats {
    /// 本帧选定的缩放层级（可能因容量限制被下调）。
    pub target_z: u32,
    /// 产出的实例总数（含极冠与重复世界拷贝）。
    pub visible_tiles: usize,
    /// 其中绘制精确图层的数量。
    pub exact_tiles: usize,
    /// 其中使用祖先或世界图层回退的数量。
    pub fallback_tiles: usize,
    /// 至少产出一个实例的世界拷贝数，包含自有世界（未跨越接缝时为 1）。
    pub world_copies: usize,
}

/// 2D 平面场景：只保存实例数组与统计，不持有 GPU 资源。
///
/// 实例由渲染层在每帧读取并上传，因此这里的 `update` 可以在无 GPU 的
/// 单元测试中直接运行——这也是把“选择几何”与“上传/绘制”分开的原因。
///
/// 与 `GlobeScene` 的结构差异：地球把顶点直接建成一个合并网格（裁剪由
/// 深度缓冲完成），平面则每个瓦片一个实例四边形、在顶点着色器里展开。
/// 平面之所以用实例化，是因为瓦片在屏幕上是轴对齐矩形，可以用少量参数
/// 完全描述；地球瓦片是曲面，只能逐顶点生成。
pub struct PlaneScene {
    /// 本帧全部瓦片实例。
    pub instances: Vec<TileInstance>,
    /// 本帧统计。
    pub stats: PlaneStats,
    /// 相机中心的平面坐标，单位米（等价于 Web Mercator 但要乘半径）。
    pub center_plane: [f64; 2],
    /// 最近一次 [`Self::update`] 中产生实例的瓦片 id，按行优先顺序。
    ///
    /// MVT 图层把它当作“可见集合”消费；上面的统计只保留计数。
    pub visible_ids: Vec<TileId>,
}

impl Default for PlaneScene {
    /// 预分配实例与 id 向量的容量，使稳态下 `update` 不再扩容。
    fn default() -> Self {
        Self {
            instances: Vec::with_capacity(MAX_VISIBLE_TILES),
            stats: PlaneStats::default(),
            center_plane: [0.0; 2],
            visible_ids: Vec::with_capacity(MAX_VISIBLE_TILES),
        }
    }
}

impl PlaneScene {
    /// 重建实例数据，并排队请求缺失的精确瓦片。复用实例向量的容量，
    /// 预热之后每帧不再发生堆分配。
    ///
    /// 流程：
    /// 1. 由相机半宽半高反推可见经纬度矩形；
    /// 2. 取目标缩放层级，若可见瓦片数超过 56 就逐级下调（避免刚请求的
    ///    精确瓦片立刻被图集淘汰）；
    /// 3. 在展开的列空间中逐瓦片解析图层、计算平面中心与尺寸、压入实例；
    /// 4. 视野越过 Mercator 极限时补两条极带。
    ///
    /// 复杂度 O(可见瓦片数)，最多 [`MAX_VISIBLE_TILES`] 个实例。
    pub fn update(
        &mut self,
        camera: &PlaneCamera,
        tiles: &mut TileSystem,
        aspect: f64,
        viewport_height: f64,
    ) {
        self.instances.clear();
        self.visible_ids.clear();
        let center = lonlat_to_plane(camera.center_lon, camera.center_lat);
        self.center_plane = center;
        // 相机的半宽/半高是平面米，除以半径再转成度，得到地理可见范围。
        let (half_x, half_y) = camera.half_extent(aspect);
        let half_lon = half_x / EARTH_RADIUS / DEG_TO_RAD;
        let half_lat = half_y / EARTH_RADIUS / DEG_TO_RAD;
        let lon_min = camera.center_lon - half_lon;
        let lon_max = camera.center_lon + half_lon;
        // 纬度必须夹到 ±90°：Mercator 之外没有瓦片，越界只会得到空的列范围。
        let lat_min = (camera.center_lat - half_lat).max(-90.0);
        let lat_max = (camera.center_lat + half_lat).min(90.0);

        let mut z = camera.target_zoom(viewport_height);
        // 让可见集合保持在图集容量之下，这样在极端视口/DPR 组合下刚排队的
        // 精确瓦片不会被立刻淘汰。56 约等于一张图集页能容纳的瓦片数。
        let (mut x0, mut y0, mut x1, mut y1) = visible_range(z, lon_min, lon_max, lat_min, lat_max);
        while (x1 - x0 + 1) * (y1 as i64 - y0 as i64 + 1) > 56 && z > 1 {
            z -= 1;
            let range = visible_range(z, lon_min, lon_max, lat_min, lat_max);
            x0 = range.0;
            y0 = range.1;
            x1 = range.2;
            y1 = range.3;
        }

        let n = TileId::count(z).max(1) as i64;
        let mut exact = 0usize;
        let mut fallback = 0usize;
        let mut visible = 0usize;

        'tiles: for y in y0..=y1 {
            for unwrapped_x in x0..=x1 {
                // 达到实例上限就整体跳出（包括外层循环）。
                if visible >= MAX_VISIBLE_TILES {
                    break 'tiles;
                }
                // 图集查找与瓦片 id 使用回绕后的列，平面位置仍用未回绕的列。
                let wrapped_x = unwrapped_x.rem_euclid(n) as u32;
                let id = TileId::new(z, wrapped_x, y);
                let bounds = tile_bounds(id);

                // 三级回退：精确图层 → 最近祖先 → 世界图层。
                // 每一步的成本：精确查找 O(1)；祖先查找 O(深度)，深度上限
                // 约 16；世界回退是纯计算（经纬度映射），无查表。
                let (layer, uv_rect, is_exact) = if let Some(layer) = tiles.array.lookup(id) {
                    (layer, [0.0, 0.0, 1.0, 1.0], true)
                } else if let Some((layer, uv)) = lookup_parent(&mut tiles.array, id) {
                    (layer, uv, false)
                } else {
                    (WORLD_LAYER as u8, tile_uv_on_world(id), false)
                };

                if is_exact {
                    exact += 1;
                } else {
                    fallback += 1;
                    // 即使祖先已经能画，也要排队请求精确瓦片。
                    tiles.request(id);
                }

                // 平面位置按“未回绕的列”计算，因此跨接缝时邻接世界会被
                // 平移一整个世界宽度，而不是叠在自有世界上。
                //
                // 中心纬度取瓦片包围盒的中心而不是列中心：Mercator 的
                // 行在纬度方向不等高，必须用 `bounds` 里的实际纬度范围，
                // 否则极区瓦片的实例会偏移。
                let column_lon_min = -180.0 + 360.0 * unwrapped_x as f64 / n as f64;
                let column_lon_max = -180.0 + 360.0 * (unwrapped_x + 1) as f64 / n as f64;
                let center_lon = (column_lon_min + column_lon_max) * 0.5;
                let center_lat = bounds.center().1;
                let plane = lonlat_to_plane(center_lon, center_lat);
                let width = EARTH_RADIUS * (column_lon_max - column_lon_min) * DEG_TO_RAD;
                let height = EARTH_RADIUS * (bounds.lat_max - bounds.lat_min) * DEG_TO_RAD;

                self.instances.push(TileInstance {
                    // 相对相机中心：着色器直接加相机平移即可。
                    center: [(plane[0] - center[0]) as f32, (plane[1] - center[1]) as f32],
                    size: [width as f32, height as f32],
                    uv_rect,
                    layer: layer as u32,
                });
                // 同一个回绕后的瓦片可能在两份拷贝里各可见一次；MVT 图层
                // 要的是集合而不是重复项。
                if !self.visible_ids.contains(&id) {
                    self.visible_ids.push(id);
                }
                visible += 1;
            }
        }

        // 极冠：Mercator 影像止于 ±85.051128°，平面不是。
        let first_copy = x0.div_euclid(n);
        let last_copy = x1.div_euclid(n);
        if lat_max > MAX_MERCATOR_LAT {
            visible += self.push_polar_cap(&center, first_copy, last_copy, true);
        }
        if lat_min < -MAX_MERCATOR_LAT {
            visible += self.push_polar_cap(&center, first_copy, last_copy, false);
        }

        self.stats = PlaneStats {
            target_z: z,
            visible_tiles: visible,
            exact_tiles: exact,
            fallback_tiles: fallback,
            // 世界拷贝数至少为 1，并被钳到 MAX_WORLD_COPIES + 1 以内。
            world_copies: (last_copy - first_copy + 1).clamp(1, MAX_WORLD_COPIES + 1) as usize,
        };
    }

    /// 为每个可见世界拷贝生成一个四边形，覆盖 Mercator 极限到极点之间的
    /// 带状区域，采样等距圆柱世界图层。
    ///
    /// `first_copy`/`last_copy` 是展开列所属的世界序号；这里再把序号夹到
    /// `[-1, 1]`，与“相机中心限制在 ±180°”的前提相匹配。
    /// 返回压入的实例数（即参与裁剪的世界拷贝数）。
    ///
    /// 极带的宽度是一整个周长（`2πR`），因此一份拷贝只需要一个四边形；
    /// 高度是从 Mercator 极限到极点的米数。UV 的 V 方向根据南北在
    /// `[0,1]` 内取一段（见下面的 `v0`/`v1`），U 方向覆盖整圈经度。
    ///
    /// 之所以不把极带切成多个瓦片：等距圆柱世界图层在极区的横向分辨率
    /// 本来就极低（每度经线收缩到 0），再细分只会产生退化的窄条。
    fn push_polar_cap(
        &mut self,
        center: &[f64; 2],
        first_copy: i64,
        last_copy: i64,
        north: bool,
    ) -> usize {
        // 极带高度（米）：从 Mercator 极限到极点。
        let cap_height = EARTH_RADIUS * (90.0 - MAX_MERCATOR_LAT) * DEG_TO_RAD;
        let center_lat = if north {
            (90.0 + MAX_MERCATOR_LAT) * 0.5
        } else {
            -((90.0 + MAX_MERCATOR_LAT) * 0.5)
        };
        let plane_y = lonlat_to_plane(0.0, center_lat)[1];
        // V 从极点（0 或 1）走向 Mercator 极限；世界图层是等距圆柱投影，
        // 因此 V 与纬度线性对应。
        let v0 = if north {
            0.0
        } else {
            (90.0 + MAX_MERCATOR_LAT) / 180.0
        };
        let v1 = if north {
            (90.0 - MAX_MERCATOR_LAT) / 180.0
        } else {
            1.0
        };

        // 自有世界是拷贝 0；拷贝 k 表示同一张图平移 k 个整圈。
        let world_width = 2.0 * std::f64::consts::PI * EARTH_RADIUS;
        let mut pushed = 0;
        for copy in first_copy.max(-1)..=last_copy.min(1) {
            self.instances.push(TileInstance {
                center: [
                    (copy as f64 * world_width - center[0]) as f32,
                    (plane_y - center[1]) as f32,
                ],
                size: [world_width as f32, cap_height as f32],
                uv_rect: [0.0, v0 as f32, 1.0, v1 as f32],
                layer: WORLD_LAYER as u32,
            });
            pushed += 1;
        }
        pushed
    }

    /// 实例数组的字节视图，供渲染层直接上传。
    ///
    /// 布局由 `TileInstance` 的 `repr(C)` 决定（40 字节/实例），渲染层按
    /// 顶点缓冲步进读取；这里不做任何重排，因此新增字段必须同步修改
    /// `plane.wgsl` 的 `@location` 索引。
    pub fn instance_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.instances)
    }

    /// 最近一次更新的可见瓦片 id（行优先，无重复）。
    ///
    /// MVT 图层用它决定需要解码哪些瓦片；行优先顺序让同一行的瓦片在
    /// 请求队列里相邻，能更好地利用 HTTP 连接复用。
    pub fn visible_ids(&self) -> &[TileId] {
        &self.visible_ids
    }
}

/// 覆盖可见经度的展开列范围。`[0, n)` 之外的列属于邻接世界拷贝。
///
/// `lon_max` 先减去一个极小量再取列：可见范围恰好落在瓦片边界上时，
/// 不减这一下会多选一整列；减法不会改变实际覆盖（1e-9 度远小于一个
/// 瓦片宽度）。
fn visible_range(
    z: u32,
    lon_min: f64,
    lon_max: f64,
    lat_min: f64,
    lat_max: f64,
) -> (i64, u32, i64, u32) {
    let n = TileId::count(z).max(1) as i64;
    let x0 = tile_column(lon_min, n);
    let x1 = tile_column(lon_max - 1.0e-9, n).max(x0);
    // 行号随纬度减小而增大（世界坐标 y 向下），因此 lat_max 对应 y0。
    let y0 = tile_row(lat_max, z);
    let y1 = tile_row(lat_min, z);
    // 极区可能让 y0 > y1（都被钳到边界行），这里统一成升序区间。
    (x0, y0.min(y1), x1, y1.max(y0))
}

/// `lon` 在展开瓦片空间中的列号，0 从 -180° 起算。
///
/// 允许返回负数或 ≥ n：调用方按世界拷贝数解释，图集查找时才回绕。
fn tile_column(lon: f64, n: i64) -> i64 {
    ((lon + 180.0) / 360.0 * n as f64).floor() as i64
}

/// `lat` 所在的瓦片行，钳制到金字塔范围内。
///
/// `lonlat_to_tile` 已经把纬度夹到 Mercator 极限（这正是图集内容的上限），
/// 这里再把行号夹到 `0..n-1`，处理 ±90° 这种没有对应行的输入。
fn tile_row(lat: f64, z: u32) -> u32 {
    lonlat_to_tile(0.0, lat, z)
        .1
        .min(TileId::count(z).max(1) - 1)
}

/// 查找最近的已驻留祖先，返回子瓦片在该祖先 Mercator 瓦片内的 UV 子矩形。
///
/// 逐级向上，每级把缩放系数翻倍；`u0/v0` 是子瓦片左上角在父瓦片内的
/// 归一化坐标，矩形边长为 `1/scale`。全部祖先都不驻留时返回 `None`，
/// 由调用方退回世界图层。
fn lookup_parent(array: &mut TileArray, id: TileId) -> Option<(u8, [f32; 4])> {
    let mut child = id;
    let mut scale = 1.0f32;
    while let Some(parent) = child.parent() {
        scale *= 2.0;
        if let Some(layer) = array.lookup(parent) {
            let u0 = (id.x as f32 - parent.x as f32 * scale) / scale;
            let v0 = (id.y as f32 - parent.y as f32 * scale) / scale;
            let size = 1.0 / scale;
            return Some((layer, [u0, v0, u0 + size, v0 + size]));
        }
        child = parent;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 全球视野时列范围应恰好覆盖整个金字塔的一行，不多选邻接世界。
    #[test]
    fn whole_world_view_stays_on_one_copy() {
        let (x0, y0, x1, y1) = visible_range(3, -180.0, 180.0, -90.0, 90.0);
        assert_eq!(x0, 0);
        assert_eq!(x1, TileId::count(3) as i64 - 1);
        assert_eq!((y0, y1), (0, 7));
    }

    /// 向东跨越接缝时列范围应延伸到下一个世界（列号 ≥ n）。
    #[test]
    fn seam_view_extends_into_the_eastern_neighbour() {
        let (x0, _, x1, _) = visible_range(3, 170.0, 190.0, -10.0, 10.0);
        assert_eq!(x0, 7);
        // 列 8 已在金字塔之外：它属于拷贝 1 的第 0 列。
        assert_eq!(x1, TileId::count(3) as i64);
        assert_eq!((x1 as u32).rem_euclid(TileId::count(3)), 0);
    }

    /// 向西跨越接缝时列号应变为负数，回绕后落到最后一列。
    #[test]
    fn seam_view_extends_into_the_western_neighbour() {
        let (x0, _, x1, _) = visible_range(3, -190.0, -170.0, -10.0, 10.0);
        assert_eq!(x0, -1);
        assert_eq!(x1, 0);
        assert_eq!((x0 as u32).rem_euclid(TileId::count(3)), 7);
    }

    /// 正常视野不会越出金字塔。
    #[test]
    fn centred_view_stays_inside_the_pyramid() {
        let (x0, _, x1, _) = visible_range(3, 110.0, 130.0, -10.0, 10.0);
        assert!(x0 >= 0 && x1 < TileId::count(3) as i64);
    }

    /// 极点视野仍然覆盖第 0 行，且行区间不反转。
    #[test]
    fn pole_view_still_covers_the_top_row() {
        // 90° 没有自己的 Mercator 行，必须钳进第 0 行；瓦片上方的极冠
        // 由单独的路径请求。
        let (_, y0, _, y1) = visible_range(3, -10.0, 10.0, 60.0, 90.0);
        assert_eq!(y0, 0);
        assert!(y1 >= 1);
    }
}
