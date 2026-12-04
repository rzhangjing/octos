//! 地球椭球面的四叉树 LOD 选择。
//!
//! 遍历从 4×4 的 `ROOT_Z` 瓦片网格开始，反复切分"屏幕投影尺寸最大"的可见
//! 叶子，直到每个叶子都不超过 `target_tile_px`（或被深度/数量预算叫停）。
//! "从大到小"的顺序正是瓦片预算能起作用的原因：近处、高细节的瓦片优先拿到
//! 图集层，没被切分的部分由父级瓦片显示，而父级覆盖的是同一片地面。
//!
//! 每个候选节点都要过两道保守剔除：六个视锥平面，以及地球地平线（过视点的
//! 切平面，用极半径以保证可见瓦片永不被剔除）。两者都在 `f64` ECEF 包围球上
//! 计算，与网格构建处于同一坐标空间。
//!
//! ## 为什么是"最大优先"
//!
//! 若按广度优先切分，靠近相机的瓦片会和远处的瓦片争夺同一个预算，结果是近处
//! 细节不足、远处过度细分。按投影尺寸从大到小切分，等价于把预算优先分配给
//! "一个像素覆盖的地面面积最小"的位置，这正是视觉质量最需要的地方。
//!
//! ## 复杂度
//!
//! 每一轮切分都要扫一遍当前节点找最大值，因此总体是 O(切分次数 × 节点数)，而
//! 切分次数受 `max_tiles` 限制（最多 125 次），节点数同样受它限制，所以最坏约
//! 1.5 万次比较——在 60 fps 的预算里可以忽略。
//!
//! ## 与图集的耦合
//!
//! `max_tiles` 默认是 `LAYER_COUNT − 2`：比图集的可用层数少两层，一层留给世界
//! 底图，一层留给"上传但尚未绘制"的新瓦片。这个账必须对上，否则 LRU 会在同一帧
//! 内驱逐刚上传的瓦片，导致它下一帧被重新请求。
//!
//! ## 确定性
//!
//! 输出按 `(z, y, x)` 排序，平局也按字典序打破。这不是洁癖：`GlobeScene` 会缓存
//! 网格，只有当瓦片序列完全一致时才复用缓冲；顺序抖动会让整块网格每帧重建。

use std::collections::HashSet;

use glam::DVec3;

use crate::gpu::texture::LAYER_COUNT;
use crate::math::camera::{Frustum, GlobeCamera, HorizonOccluder};
use crate::math::geo::{Ellipsoid, EllipsoidKind, TileId, tile_bounds};

/// 四叉树根层级：z=2 的 4×4 瓦片。
///
/// z=0/z=1 的瓦片只作为纹理回退使用，从不作为网格节点——否则根节点会只有
/// 4 个大到无法切分的球面四边形。4×4 的起点让首帧就已经有可用的细分粒度。
pub const ROOT_Z: u32 = 2;
/// 网格最深层级。在最近轨道高度（2 km）下，z=16 的瓦片约 430 px 宽，因此这是
/// 一个真实生效的上限，而不是永远够不到的天花板。
pub const MAX_Z: u32 = 16;
/// 当瓦片的投影直径超过该像素数时继续切分。
pub const TARGET_TILE_PX: f64 = 320.0;
/// 上一帧已经切分过的节点，需要缩到 `target × SPLIT_HYSTERESIS` 以下才会被
/// 重新合并；这避免了相机恰好停在阈值上时的 LOD 抖动（反复切分/合并）。
pub const SPLIT_HYSTERESIS: f64 = 0.85;
/// 可见瓦片预算。故意留空一个图集层：上传发生在当帧的层查找之前，空出一层
/// 可以保证新上传的瓦片驱逐的是已经离屏的瓦片，而不是仍在屏幕上的瓦片
/// （后者会立刻被重新请求，使 LRU 来回震荡）。
pub const MAX_VISIBLE_TILES: usize = (LAYER_COUNT - 2) as usize;

/// 遍历参数（可通过环境变量覆盖，便于验收时无需重新编译即可比较不同设置）。
///
/// 不变量：`root_z < max_z`，且 `max_tiles` 不超过 `MAX_VISIBLE_TILES`；
/// `from_env` 负责维持这两条约束。
#[derive(Clone, Copy, Debug)]
pub struct LodConfig {
    /// 四叉树根层级，通常是 [`ROOT_Z`]。
    pub root_z: u32,
    /// 允许切分到的最深层级。
    pub max_z: u32,
    /// 触发切分的屏幕投影直径阈值（像素）。
    pub target_tile_px: f64,
    /// 可见瓦片数量上限。
    pub max_tiles: usize,
    /// 网格与剔除使用的参考椭球。
    pub ellipsoid: Ellipsoid,
    /// 椭球类型标签，仅用于日志与配置展示。
    pub ellipsoid_kind: EllipsoidKind,
}

impl Default for LodConfig {
    /// 用各常量的默认值构造配置。
    fn default() -> Self {
        Self {
            root_z: ROOT_Z,
            max_z: MAX_Z,
            target_tile_px: TARGET_TILE_PX,
            max_tiles: MAX_VISIBLE_TILES,
            ellipsoid: Ellipsoid::WGS84,
            ellipsoid_kind: EllipsoidKind::Wgs84,
        }
    }
}

impl LodConfig {
    /// 从 `EW_GIS_GLOBE_*` 环境变量读取覆盖值。
    ///
    /// 解析失败或取值越界时只记录告警并保留默认值——验收脚本会传入各种边界
    /// 值，这里必须保证任何输入都不会让渲染器进入非法状态（例如 `max_z <=
    /// root_z` 会让第一轮切分就越界）。
    pub fn from_env() -> Self {
        let mut config = Self::default();
        if let Ok(value) = std::env::var("EW_GIS_GLOBE_TARGET_PX") {
            match value.trim().parse::<f64>() {
                Ok(px) if px.is_finite() => config.target_tile_px = px.clamp(64.0, 1024.0),
                _ => log::warn!("ignoring EW_GIS_GLOBE_TARGET_PX={value:?}"),
            }
        }
        if let Ok(value) = std::env::var("EW_GIS_GLOBE_MAX_Z") {
            match value.trim().parse::<u32>() {
                Ok(z) => config.max_z = z.clamp(config.root_z + 1, 18),
                Err(_) => log::warn!("ignoring EW_GIS_GLOBE_MAX_Z={value:?}"),
            }
        }
        if let Ok(value) = std::env::var("EW_GIS_GLOBE_ELLIPSOID") {
            match EllipsoidKind::parse(&value) {
                Some(kind) => {
                    config.ellipsoid_kind = kind;
                    config.ellipsoid = kind.ellipsoid();
                }
                None => log::warn!("ignoring EW_GIS_GLOBE_ELLIPSOID={value:?}"),
            }
        }
        config.max_tiles = config.max_tiles.clamp(4, MAX_VISIBLE_TILES);
        config
    }

    /// 启动日志用的一行描述：椭球类型、层级范围、目标像素与预算。
    pub fn label(&self) -> String {
        format!(
            "{} root z{}..{} target {} px, {} tiles",
            self.ellipsoid_kind.label(),
            self.root_z,
            self.max_z,
            self.target_tile_px,
            self.max_tiles
        )
    }
}

/// 一个实际渲染的四叉树叶子。
#[derive(Clone, Copy, Debug)]
pub struct VisibleTile {
    /// 瓦片编号。
    pub id: TileId,
    /// 屏幕上的投影直径（像素），网格构建用它决定细节与极冠裁剪。
    pub screen_px: f64,
}

/// 一次 LOD 选择的统计信息，用于 HUD 与验收断言。
#[derive(Clone, Copy, Debug, Default)]
pub struct LodStats {
    /// 最终可见瓦片数。
    pub visible: usize,
    /// 选中瓦片的最大层级。
    pub max_depth: u32,
    /// 本次切分次数。
    pub splits: usize,
    /// 被视锥剔除的候选数。
    pub frustum_culled: usize,
    /// 被地平线剔除的候选数。
    pub horizon_culled: usize,
    /// 为真表示是瓦片预算（而非屏幕像素目标）终止了细分，即视野想要的层数
    /// 超过图集能提供的层数。
    pub budget_limited: bool,
    /// 南北极冠网格是否可见（顺序为 北、南）。
    pub caps: [bool; 2],
}

/// 一次 LOD 遍历的完整结果。
pub struct LodSelection {
    /// 选中的叶子，已按 (z, y, x) 排序以保证帧间稳定。
    pub tiles: Vec<VisibleTile>,
    /// 本帧切分过的节点，作为下一帧的迟滞输入。
    pub split: HashSet<TileId>,
    /// 统计信息。
    pub stats: LodStats,
}

/// 遍历中的工作节点：瓦片编号加它的屏幕投影尺寸。
#[derive(Clone, Copy, Debug)]
struct Node {
    /// 瓦片编号。
    id: TileId,
    /// 投影直径（像素）。
    screen_px: f64,
}

/// 剔除原因，用于分别累计两类统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cull {
    /// 完全落在视锥之外。
    Frustum,
    /// 被地球本身遮挡（在地平线切平面之后）。
    Horizon,
}

/// 为单个相机执行一次四叉树细分。纯函数：不碰 GPU，也不做瓦片 I/O。
///
/// 流程：枚举根瓦片并剔除 → 反复切分"投影尺寸最大且未达层级上限"的叶子，直到
/// 没有候选或因预算停下 → 排序、统计、判断极冠可见性。
///
/// 剔除发生在**加入候选之前**：被剔除的节点不占预算，因此预算只花在真正可能被
/// 画出来的瓦片上。
///
/// 参数：
/// - `camera`：地球轨道相机，提供视点、视锥与 FOV；
/// - `aspect`：视口宽高比；
/// - `viewport_height_px`：视口高度（物理像素），用于把世界尺寸换算成像素；
/// - `config`：层级/像素/预算等参数；
/// - `prev_split`：上一帧切分过的节点集合，用于迟滞。
///
/// 返回选中的叶子、本帧切分集合与统计。复杂度为
/// O(切分次数 × 每节点剔除成本)，切分次数上限由 `max_tiles` 决定，因此最坏
/// 情况是 `O(max_tiles)`，与地球总瓦片数无关。
pub fn select(
    camera: &GlobeCamera,
    aspect: f64,
    viewport_height_px: f64,
    config: &LodConfig,
    prev_split: &HashSet<TileId>,
) -> LodSelection {
    let view = camera.view(aspect, config.ellipsoid);
    let frustum = view.frustum();
    let eye = view.eye_vec3();
    let occluder = HorizonOccluder::new(eye, config.ellipsoid);
    let half_fov = (camera.fov_y_deg as f64).to_radians() * 0.5;
    // 焦距（像素）：屏幕半高除以 tan(半 FOV)，把角度换算成像素。
    let focal_px = (viewport_height_px.max(1.0) * 0.5) / half_fov.tan();

    let mut stats = LodStats::default();
    let mut nodes: Vec<Node> = Vec::with_capacity(config.max_tiles + 4);
    let mut split: HashSet<TileId> = HashSet::with_capacity(config.max_tiles);

    // 先枚举全部根瓦片：4×4 = 16 个候选，这一层不做迟滞判断。
    // 根层固定为 2^root_z × 2^root_z 个节点；默认 root_z=2 即 16 个候选。
    let roots = 1u32 << config.root_z;
    for y in 0..roots {
        for x in 0..roots {
            let id = TileId::new(config.root_z, x, y);
            match node_for(id, eye, &frustum, &occluder, config.ellipsoid, focal_px) {
                Ok(node) => nodes.push(node),
                Err(Cull::Frustum) => stats.frustum_culled += 1,
                Err(Cull::Horizon) => stats.horizon_culled += 1,
            }
        }
    }

    loop {
        let Some(index) = best_split_candidate(&nodes, config, prev_split) else {
            break;
        };
        // 一次切分把一个节点变成最多四个；先要求能容纳三个额外节点，才能保证
        // 可见数量始终在预算之内。候选测试放在前面，好让 `budget_limited`
        // 只在真的发生截断时才被置位。
        if nodes.len() + 3 > config.max_tiles {
            stats.budget_limited = true;
            break;
        }
        // `swap_remove` 是 O(1)：节点顺序不重要（最后会统一排序），因此不必
        // 保持相对次序，也就避免了 `remove` 的 O(n) 搬移。
        let node = nodes.swap_remove(index);
        split.insert(node.id);
        stats.splits += 1;
        // 子瓦片编号：(2x+dx, 2y+dy)，dx 为经度方向、dy 为纬度方向。
        for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let child = TileId::new(node.id.z + 1, node.id.x * 2 + dx, node.id.y * 2 + dy);
            match node_for(child, eye, &frustum, &occluder, config.ellipsoid, focal_px) {
                Ok(node) => nodes.push(node),
                Err(Cull::Frustum) => stats.frustum_culled += 1,
                Err(Cull::Horizon) => stats.horizon_culled += 1,
            }
        }
    }

    // 固定排序：同一相机必须产出同一顺序，否则网格顶点顺序会逐帧变化，
    // 破坏"网格未变则复用缓冲"的优化。
    nodes.sort_by_key(|node| (node.id.z, node.id.y, node.id.x));
    stats.visible = nodes.len();
    stats.max_depth = nodes.iter().map(|node| node.id.z).max().unwrap_or(0);
    // 极冠是独立于四叉树的补片（Mercator 覆盖不到极区），因此单独判断可见性。
    stats.caps = [
        sphere_visible(
            cap_center(config.ellipsoid, true),
            CAP_RADIUS,
            &frustum,
            &occluder,
        ),
        sphere_visible(
            cap_center(config.ellipsoid, false),
            CAP_RADIUS,
            &frustum,
            &occluder,
        ),
    ];

    LodSelection {
        tiles: nodes
            .into_iter()
            .map(|node| VisibleTile {
                id: node.id,
                screen_px: node.screen_px,
            })
            .collect(),
        split,
        stats,
    }
}

/// 挑出下一个应当切分的节点索引。
///
/// 这是一个线性扫描（O(节点数)）：节点数最多 125，用堆维护反而因为常数项更大而
/// 更慢，而且线性扫描更容易保证"平局时取编号最小者"的确定性。
///
/// 规则：层级未到 `max_z`，且投影尺寸超过阈值（上一帧切分过的节点用更低的
/// 迟滞阈值）。多个候选同分时按 (z, y, x) 字典序取最小，保证遍历确定性。
/// 返回 `None` 表示没有需要切分的节点，遍历结束。
fn best_split_candidate(
    nodes: &[Node],
    config: &LodConfig,
    prev_split: &HashSet<TileId>,
) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (index, node) in nodes.iter().enumerate() {
        // 到达层级上限就不再切分：再切下去既没有数据也没有意义。
        if node.id.z >= config.max_z {
            continue;
        }
        let threshold = if prev_split.contains(&node.id) {
            config.target_tile_px * SPLIT_HYSTERESIS
        } else {
            config.target_tile_px
        };
        if node.screen_px < threshold {
            continue;
        }
        // 同分时用 (z, y, x) 字典序打破平局：这保证同一相机每帧选出同一节点，
        // 从而使网格可以跨帧复用（顺序不稳定会让缓冲每帧重建）。
        let better = match best {
            None => true,
            Some(current) => {
                let other = &nodes[current];
                if (node.screen_px - other.screen_px).abs() > 1e-9 {
                    node.screen_px > other.screen_px
                } else {
                    (node.id.z, node.id.y, node.id.x) < (other.id.z, other.id.y, other.id.x)
                }
            }
        };
        if better {
            best = Some(index);
        }
    }
    best
}

/// 为一个瓦片建立候选节点：剔除测试 + 屏幕投影尺寸。
///
/// 包围球用"面中点 + 四角最大距离"构造：瓦片面片是球面四边形，四个角是它的最远
/// 点，因此这个球一定能包住整块瓦片（再乘 1.02 补偿扁椭球的不对称）。
///
/// 包围球取"四个角点到面中点的最大距离"，再乘 1.02 的余量补偿扁椭球的不对称。
/// 屏幕尺寸用 `2r·f / (d − r)`：当视线几乎擦过球面（`d ≈ r`）时分母被钳到 1，
/// 避免除零把尺寸推到无穷大——这种瓦片本来就会被地平线剔除。
fn node_for(
    id: TileId,
    eye: DVec3,
    frustum: &Frustum,
    occluder: &HorizonOccluder,
    ellipsoid: Ellipsoid,
    focal_px: f64,
) -> Result<Node, Cull> {
    let bounds = tile_bounds(id);
    let (lon_min, lon_max) = (bounds.lon_min, bounds.lon_max);
    let (lat_min, lat_max) = (bounds.lat_min, bounds.lat_max);
    let center =
        DVec3::from_array(ellipsoid.surface((lon_min + lon_max) * 0.5, (lat_min + lat_max) * 0.5));
    // 瓦片面片被包含在以面中点为球心的球内；四个角点是最远点，再留一点余量
    // 补偿扁椭球的不对称。
    let mut radius: f64 = 0.0;
    for (lon, lat) in [
        (lon_min, lat_min),
        (lon_min, lat_max),
        (lon_max, lat_min),
        (lon_max, lat_max),
    ] {
        let corner = DVec3::from_array(ellipsoid.surface(lon, lat));
        radius = radius.max((corner - center).length());
    }
    // 2% 余量：扁椭球的四个角并非严格对称，测地中点也不一定是"最远点"，
    // 留一点余量可以避免边缘瓦片被误剔除（误剔除会露出空洞）。
    radius *= 1.02;
    if !frustum.intersects_sphere(center, radius) {
        return Err(Cull::Frustum);
    }
    if !occluder.sphere_visible(center, radius) {
        return Err(Cull::Horizon);
    }
    let distance = (center - eye).length();
    // 透视投影下，直径 2r 的球在距离 d 处占 2r·f/d 像素；用 d − r 是取球体
    // 近侧表面，宁可高估尺寸（多切一级）也不要低估而露出粗糙面。
    // 分母钳到 1 米：当视线几乎擦过曲面（`distance ≈ radius`）时避免除零把
    // 尺寸推到无穷——这类瓦片本来就会被地平线剔除。
    let screen_px = 2.0 * radius * focal_px / (distance - radius).max(1.0);
    Ok(Node { id, screen_px })
}

/// 极冠网格的近似包围半径。
///
/// 取极冠中心点（纬度约 87.5°）到极点另一侧环点（约 832 km）的弦长，再留余量。
/// 极冠是 WebMercator 无法覆盖的极区补片，用固定半径做保守的可见性判断。
const CAP_RADIUS: f64 = 900_000.0;

/// 极冠包围球的球心：取 `MAX_MERCATOR_LAT` 与极点之间的中纬度。
///
/// `north` 为真取北半球，否则南半球；经度固定 0 只是为了取一个确定的点，
/// 半径覆盖整个极冠。
fn cap_center(ellipsoid: Ellipsoid, north: bool) -> DVec3 {
    let mid_lat = (90.0 + crate::math::geo::MAX_MERCATOR_LAT) * 0.5;
    let lat = if north { mid_lat } else { -mid_lat };
    DVec3::from_array(ellipsoid.surface(0.0, lat))
}

/// 包围球是否同时通过视锥与地平线两道测试。
///
/// 两道测试都是保守的：只有完全不可见时才返回 `false`，因此漏剔除只损失性能，
/// 不会造成画面缺失。
fn sphere_visible(
    center: DVec3,
    radius: f64,
    frustum: &Frustum,
    occluder: &HorizonOccluder,
) -> bool {
    frustum.intersects_sphere(center, radius) && occluder.sphere_visible(center, radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用默认配置、16:9、1080p 视口跑一次选择，供各测试复用。
    fn selection_for(camera: &GlobeCamera) -> LodSelection {
        select(
            camera,
            16.0 / 9.0,
            1080.0,
            &LodConfig::default(),
            &HashSet::new(),
        )
    }

    /// 默认视角的选择结果必须在预算之内、层级合法、无重复、无祖先重叠。
    #[test]
    fn default_view_is_bounded_and_well_formed() {
        let camera = GlobeCamera::default();
        let selection = selection_for(&camera);
        // 默认视角总能看到地球的一部分，因此不可能为空。
        assert!(!selection.tiles.is_empty());
        assert!(selection.tiles.len() <= MAX_VISIBLE_TILES);
        assert!(selection.stats.max_depth >= ROOT_Z);
        assert!(selection.stats.max_depth <= MAX_Z);
        let mut seen = HashSet::new();
        for tile in &selection.tiles {
            assert!(seen.insert(tile.id), "duplicate tile {:?}", tile.id);
            assert!(tile.id.z >= ROOT_Z && tile.id.z <= MAX_Z);
            // 任何选中瓦片都不能是另一个选中瓦片的祖先：那会把同一片地面画两遍。
            let mut parent = tile.id.parent();
            while let Some(candidate) = parent {
                assert!(
                    !seen.contains(&candidate),
                    "ancestor of {:?} drawn",
                    tile.id
                );
                parent = candidate.parent();
            }
        }
        // 相机脚下总会有地球的一部分。
        assert!(selection.tiles.iter().any(|tile| tile.screen_px > 0.0));
    }

    /// 拉近相机应增加最大层级，并产生接近层级上限的细瓦片。
    #[test]
    fn zooming_in_adds_depth_and_a_finer_leaf() {
        let mut camera = GlobeCamera::default();
        let far = selection_for(&camera);
        camera.distance = crate::math::geo::EARTH_RADIUS + 40_000.0;
        let close = selection_for(&camera);
        assert!(
            close.stats.max_depth > far.stats.max_depth,
            "close z{} far z{}",
            close.stats.max_depth,
            far.stats.max_depth
        );
        // 近距离看一小片区域时，由更少但更细的瓦片覆盖。
        assert!(close.tiles.len() <= MAX_VISIBLE_TILES);
        assert!(close.tiles.iter().all(|tile| tile.id.z > ROOT_Z));
        assert!(
            close
                .tiles
                .iter()
                .any(|tile| tile.id.z >= MAX_Z.saturating_sub(4)),
            "expected at least one tile near the depth cap"
        );
    }

    /// 同一相机两次调用必须得到完全相同的瓦片序列与统计。
    #[test]
    fn selection_is_deterministic() {
        let camera = GlobeCamera::default();
        let a = selection_for(&camera);
        let b = selection_for(&camera);
        // 同一相机两次调用必须给出完全相同的瓦片序列（顺序也相同）。
        let ids_a: Vec<_> = a.tiles.iter().map(|tile| tile.id).collect();
        let ids_b: Vec<_> = b.tiles.iter().map(|tile| tile.id).collect();
        assert_eq!(ids_a, ids_b);
        assert_eq!(a.stats.visible, b.stats.visible);
    }

    /// 把上一帧的切分集合喂回去，结果必须是不动点（迟滞带内不再变）。
    #[test]
    fn hysteresis_keeps_previously_split_children() {
        let camera = GlobeCamera::default();
        let config = LodConfig::default();
        let first = select(&camera, 16.0 / 9.0, 1080.0, &config, &HashSet::new());
        let second = select(&camera, 16.0 / 9.0, 1080.0, &config, &first.split);
        // 切分集合在迟滞带内是稳定的。
        assert_eq!(first.split, second.split);
        assert_eq!(first.stats.visible, second.stats.visible);
    }

    /// 默认视角只看得到北极冠，南极冠在地平线之后。
    #[test]
    fn default_view_shows_the_north_cap_only() {
        let camera = GlobeCamera::default();
        let selection = selection_for(&camera);
        // 相机在北半球，因此只有北极冠可见。
        assert!(selection.stats.caps[0], "north cap should be visible");
        assert!(!selection.stats.caps[1], "south cap is past the horizon");
    }
}
