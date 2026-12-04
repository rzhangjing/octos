//! Mapbox Vector Tile（MVT）解码：把瓦片解码成 plot 场景既有的作者类型
//! （[`DemoShapes`]），并提供瓦片来源（HTTP 模板或本地目录）。
//!
//! ## 解码
//!
//! 瓦片 protobuf 由 `geozero` 的 `mvt` 模块解码（`prost` 生成的 `Tile`）；
//! 几何命令流（ZigZag 参数、`MoveTo` / `LineTo` / `ClosePath`）由 `geozero`
//! 的 `GeomProcessor` 读取器解析，因此本模块从不重新实现线格式。本模块自己
//! 负责的是“瓦片局部坐标 -> 地理坐标”的映射：
//!
//! ```text
//! lon = lon_min + x/extent * (lon_max - lon_min)
//! lat = lat_max - y/extent * (lat_max - lat_min)
//! ```
//!
//! 其中 `extent` 默认 4096，`y` 按 MVT 规范向南增长。这是对纬度的线性插值；
//! 精确的 WebMercator 逆变换是 [`crate::math::geo::tile_lat_at`]。线性形式
//! 正是图层约定的算法，在本演示渲染的缩放级别下误差不到一度的零头；这是
//! 有文档记录的近似，并非舍入误差。
//!
//! ## 渲染内容
//!
//! * Point / MultiPoint -> 每个位置一个 [`GeoPoint`]。
//! * LineString / MultiLineString -> 每个 part 一条 [`GeoPolyline`]。
//! * Polygon / MultiPolygon -> 每个*外环*一个 [`GeoPolygon`]。内部环（洞）
//!   只计数不渲染，行为与 GeoJSON、Shapefile 导入器一致：plot 的填充不
//!   支持洞。
//! * 命令流损坏、未知几何类型与空几何会被跳过并计数；单个坏要素永远不会
//!   让整块瓦片失败。
//!
//! ## 样式
//!
//! 图层按其在瓦片中首次出现的顺序着色，循环使用 8 种 [`LAYER_COLORS`]；
//! 标记大小 [`POINT_SIZE_PX`]，折线宽 [`LINE_WIDTH_PX`]，面填充半透明
//! （[`POLYGON_FILL_ALPHA`]）并配更清晰的轮廓。调色板刻意比影像更饱和，
//! 使矢量在程序化地图与 OSM 瓦片上都能看清。
//!
//! ## 来源
//!
//! [`MvtSource`] 在 HTTP URL 模板与本地目录（`{z}/{x}/{y}.mvt`）中解析
//! `{z}/{x}/{y}`；本地文件存在时优先使用，因此离线运行与验收服务器可以
//! 共用同一套配置。
//!
//! ## 错误与限额
//!
//! 只有“整块瓦片拿不到”或“protobuf 解不开”才返回 [`MvtError`]；单个要素的
//! 问题降级为计数。HTTP 响应体受 [`MAX_TILE_BYTES`] 限制，每个请求受
//! [`DEFAULT_TIMEOUT`] 约束，避免坏端点拖垮工作线程。
//!
//! ## 并发
//!
//! [`MvtSource`] 持有可复用的 `ureq::Agent`，可在多个线程间共享引用并发
//! `fetch`；解码本身是纯函数（除了日志），不共享可变状态。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use geozero::error::Result as GeoResult;
use geozero::mvt::tile;
use geozero::mvt::{Message, Tile};
use geozero::{GeomProcessor, GeozeroGeometry};

use crate::math::geo::{TileBounds, TileId, tile_bounds};
use crate::scene::plot::{DemoShapes, GeoPoint, GeoPolygon, GeoPolyline};

// ---------------------------------------------------------------------------
// 样式常量：图层着色与要素尺寸，集中在文件顶部便于统一调参。
// ---------------------------------------------------------------------------

/// MVT 默认瓦片范围（每条瓦片边对应的瓦片局部单位数）。
///
/// 图层未显式给出 `extent` 时使用；真实数据几乎都是 4096。`extent` 只影响
/// 坐标换算，不影响命令流本身的长度。
pub const DEFAULT_EXTENT: u32 = 4096;

/// MVT 图层的点标记直径（像素）。
pub const POINT_SIZE_PX: f32 = 4.0;
/// MVT 折线的线宽（像素）。
pub const LINE_WIDTH_PX: f32 = 1.5;
/// MVT 多边形轮廓的线宽（像素）。
pub const POLYGON_STROKE_PX: f32 = 1.0;
/// MVT 多边形填充的透明度；比导入数据更低，避免遮住底图。
pub const POLYGON_FILL_ALPHA: f32 = 0.22;
/// MVT 多边形轮廓的透明度。
pub const POLYGON_STROKE_ALPHA: f32 = 0.85;

/// 图层用的 8 色循环：每个图层按出现顺序取一种颜色。
///
/// 8 是 2 的幂，取模廉价；颜色之间在色相与明度上都拉开了距离，相邻图层
/// 不会混淆。
pub const LAYER_COLORS: [[f32; 4]; 8] = [
    [1.00, 0.36, 0.26, 1.00],
    [0.20, 0.72, 1.00, 1.00],
    [0.45, 1.00, 0.55, 1.00],
    [1.00, 0.86, 0.26, 1.00],
    [0.82, 0.56, 1.00, 1.00],
    [0.20, 1.00, 0.95, 1.00],
    [1.00, 0.55, 0.82, 1.00],
    [0.75, 0.86, 1.00, 1.00],
];

/// 返回瓦片图层列表中第 `index` 个图层的颜色（按 [`LAYER_COLORS`] 循环）。
///
/// 索引可以超出 8：取模后复用颜色，因此图层数量不影响正确性。
pub fn layer_color(index: usize) -> [f32; 4] {
    LAYER_COLORS[index % LAYER_COLORS.len()]
}

/// 单块瓦片的字节上限，防止恶意或损坏的服务端在工作线程上无界分配内存。
///
/// HTTP 响应体用 `take(MAX_TILE_BYTES)` 截断后读取，超出的部分被丢弃。
pub const MAX_TILE_BYTES: usize = 16 * 1024 * 1024;

/// MVT 来源的默认单瓦片超时。
///
/// 同时作用于连接、读取与写入，因此最坏情况的等待时间是三者的组合上限。
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(7);

/// 发出 HTTP 请求时使用的 User-Agent，便于服务端日志区分来源。
const USER_AGENT: &str = "ew_gis/0.1 (EW GIS MVT vector layer)";

// ---------------------------------------------------------------------------
// 错误类型：区分 I/O、HTTP 与解码三类失败，便于调用方决定是否重试。
// ---------------------------------------------------------------------------

/// MVT 瓦片获取或解码过程中可能出现的错误。
///
/// 所有变体都携带足以定位问题的信息（路径、URL 或瓦片坐标），且不包含
/// 几何级细节——坏要素由 [`MvtTile::skipped`] 计数，而不是错误。
#[derive(Debug, thiserror::Error)]
pub enum MvtError {
    /// 本地瓦片文件读取失败。
    #[error("cannot read {path}: {message}")]
    Io {
        /// 出错的本地路径。
        path: String,
        /// 底层 I/O 错误的文本描述。
        message: String,
    },
    /// HTTP 请求本身失败（连接被拒、超时、TLS 错误等）。
    #[error("MVT request {url} failed: {message}")]
    Http {
        /// 请求的完整 URL。
        url: String,
        /// 传输层错误描述。
        message: String,
    },
    /// HTTP 请求成功但状态码不在 2xx 范围内。
    #[error("MVT request {url} returned HTTP {status}")]
    HttpStatus {
        /// 请求的完整 URL。
        url: String,
        /// 服务端返回的状态码。
        status: u16,
    },
    /// 既没有本地瓦片也没有配置 URL 模板，无从获取。
    #[error("no MVT tile {z}/{x}/{y} (local {path} missing, no URL template configured)")]
    NoSource {
        /// 瓦片缩放级别。
        z: u32,
        /// 瓦片列号。
        x: u32,
        /// 瓦片行号。
        y: u32,
        /// 期望但缺失的本地路径，用于提示用户预下载。
        path: String,
    },
    /// 瓦片字节不是合法的 MVT protobuf。
    #[error("invalid MVT tile {z}/{x}/{y}: {message}")]
    Decode {
        /// 瓦片缩放级别。
        z: u32,
        /// 瓦片列号。
        x: u32,
        /// 瓦片行号。
        y: u32,
        /// protobuf 解码器给出的错误描述。
        message: String,
    },
}

/// 一块瓦片的来源（用于启动/摘要报告）。
///
/// 本地优先策略意味着：只要磁盘上有对应文件，就绝不会产生 `Online`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MvtOrigin {
    /// 从本地目录读取。
    Local,
    /// 通过 HTTP 拉取。
    Online,
}

impl MvtOrigin {
    /// 返回用于日志展示的静态字符串（`"local"` 或 `"online"`）。
    ///
    /// 返回值是 `'static` 的，可直接嵌入日志与摘要，无需分配。
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Online => "online",
        }
    }
}

/// 一个已解码图形的来源图层与属性，与 [`MvtTile`] 中的图形向量一一对应。
///
/// 供 MVT 样式/过滤阶段使用：`point_meta[i]` 描述 `shapes.points[i]` 来自
/// 哪个图层、带哪些 key/value 属性。
///
/// # 不变量
///
/// `MvtTile` 中三个 `*_meta` 向量的长度分别等于对应图形向量的长度；解码
/// 器按图形数量复制元数据来维持这一点。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MvtShapeMeta {
    /// 该图形所属的 MVT 图层名（`layer.name`）。
    pub layer: String,
    /// 要素标签解码出的 key/value 属性；同名 key 后者覆盖前者。
    pub properties: HashMap<String, String>,
}

/// 一块已解码的 MVT 瓦片：plot 图形加上 HUD 与摘要报告所需的计数器。
///
/// `layers` / `features` 表示瓦片里“有什么”，`skipped` / `holes` 表示导入
/// 时“丢了什么”。`*_meta` 与三类图形向量按索引严格平行。
#[derive(Clone, Debug)]
pub struct MvtTile {
    /// 瓦片坐标，解码结果与请求坐标保持一致。
    pub id: TileId,
    /// 解码出的点/线/面图形；扇区恒为空（MVT 没有扇区概念）。
    pub shapes: DemoShapes,
    /// 与 `shapes.points` 平行的元数据。
    pub point_meta: Vec<MvtShapeMeta>,
    /// 与 `shapes.polylines` 平行的元数据。
    pub line_meta: Vec<MvtShapeMeta>,
    /// 与 `shapes.polygons` 平行的元数据。
    pub polygon_meta: Vec<MvtShapeMeta>,
    /// 瓦片中的图层数量。
    pub layers: usize,
    /// 瓦片中的要素数量（成功解析与被跳过的都算）。
    pub features: usize,
    /// 因几何为空、未知类型或命令流损坏而被丢弃的要素数量。
    pub skipped: usize,
    /// 因 plot 场景只渲染外环而被丢弃的内部环数量。
    pub holes: usize,
}

impl MvtTile {
    /// 为 `id` 创建一块空瓦片，供解码器逐层填充。
    ///
    /// 各计数器从 0 开始，`shapes` 为空集合；`*_meta` 与图形同步扩展。
    /// 这里不预分配图形容量：一块瓦片的要素数事先未知，且多数瓦片很小。
    pub fn new(id: TileId) -> Self {
        Self {
            id,
            shapes: DemoShapes::empty(),
            point_meta: Vec::new(),
            line_meta: Vec::new(),
            polygon_meta: Vec::new(),
            layers: 0,
            features: 0,
            skipped: 0,
            holes: 0,
        }
    }

    /// 已解码图形总数（点 + 折线 + 多边形 + 扇区）。
    ///
    /// 用于 HUD 与日志；调用频率很低，因此每次重新求和。
    pub fn shape_count(&self) -> usize {
        self.shapes.counts().iter().sum()
    }
}

/// 把瓦片局部坐标（`0..extent`，`y` 向南增长）转换为 WGS84 度，
/// 使用模块文档中说明的线性瓦片盒映射。
///
/// 这是坐标规则的公开入口：解码器每块瓦片预计算一次边界后复用同一个辅助
/// 函数，而这里提供的是逐点形式。`extent` 为 0 时按 1 处理，避免除零。
#[allow(dead_code)]
pub fn tile_point_to_lonlat(id: TileId, x: f64, y: f64, extent: u32) -> [f64; 2] {
    tile_bounds_point_to_lonlat(tile_bounds(id), x, y, extent.max(1) as f64)
}

/// [`tile_point_to_lonlat`] 的内部形式：直接接收预计算的瓦片边界。
///
/// # 参数
///
/// - `bounds`：该瓦片的经纬度包围盒；
/// - `x` / `y`：瓦片局部坐标；
/// - `extent`：瓦片范围（已保证非零）。
///
/// # 返回
///
/// `[经度, 纬度]`（单位：度）。`x` 向右（东）增长，`y` 向下（南）增长，
/// 因此纬度用 `lat_max - v * 高` 计算。
fn tile_bounds_point_to_lonlat(bounds: TileBounds, x: f64, y: f64, extent: f64) -> [f64; 2] {
    // 归一化到 [0, 1]；不做 clamp，超出范围的坐标会线性外推。
    let u = x / extent;
    let v = y / extent;
    [
        bounds.lon_min + u * (bounds.lon_max - bounds.lon_min),
        bounds.lat_max - v * (bounds.lat_max - bounds.lat_min),
    ]
}

/// 把一块 MVT 瓦片的字节解码为 plot 图形。
///
/// # 参数
///
/// - `id`：瓦片坐标，用于计算地理包围盒并填充错误信息；
/// - `bytes`：瓦片 protobuf 的原始字节。
///
/// # 返回
///
/// 成功时返回 [`MvtTile`]（可能不含任何图形，但 `layers`/`features` 仍反映
/// 瓦片内容）；字节无法解析为 MVT 时返回 [`MvtError::Decode`]。
///
/// # 不变量
///
/// 解码不会 panic：命令流的合法性在进入 `geozero` 之前已由
/// [`commands_valid`] 校验。
pub fn decode_mvt(id: TileId, bytes: &[u8]) -> Result<MvtTile, MvtError> {
    // 第一步：protobuf 解码。失败说明整块瓦片不可用，直接上抛。
    let tile = Tile::decode(bytes).map_err(|error| MvtError::Decode {
        z: id.z,
        x: id.x,
        y: id.y,
        message: error.to_string(),
    })?;
    // 第二步：几何遍历，单个要素的失败在这里被吸收成计数。
    Ok(collect_tile(id, &tile))
}

/// 遍历瓦片的所有图层与要素，把几何累积进一个 [`MvtTile`]。
///
/// 图层顺序决定颜色（第 `index` 层用 `layer_color(index)`）；每个要素都会
/// 先做命令流预检，再交给 `geozero` 的处理器解析。要素级失败只增加
/// `skipped`，不会中断整块瓦片。
fn collect_tile(id: TileId, tile: &Tile) -> MvtTile {
    let bounds = tile_bounds(id);
    let mut decoded = MvtTile::new(id);
    for (index, layer) in tile.layers.iter().enumerate() {
        decoded.layers += 1;
        // 颜色只取决于图层在瓦片中的出现顺序，与图层名无关。
        let color = layer_color(index);
        // 图层未声明 extent 时回退到 MVT 默认值；0 视为非法，按 1 处理。
        let extent = layer.extent.unwrap_or(DEFAULT_EXTENT).max(1);
        for feature in &layer.features {
            decoded.features += 1;
            // 预检：geozero 的读取器会直接索引命令流，截断的瓦片会 panic，
            // 因此先做一次只读的结构校验。
            if !commands_valid(feature) {
                decoded.skipped += 1;
                continue;
            }
            let mut collector = Collector::new(bounds, extent as f64, color);
            if let Err(error) = feature.process_geom(&mut collector) {
                // 处理器返回错误说明命令流在更深层仍不可用，按跳过处理。
                log::debug!("MVT {}/{}/{}: {error}", id.z, id.x, id.y);
                decoded.skipped += 1;
                continue;
            }
            // 解析成功但没产出任何图形（例如空环）同样算跳过。
            if collector.shapes.counts().iter().sum::<usize>() == 0 {
                decoded.skipped += 1;
                continue;
            }
            decoded.holes += collector.holes;
            decoded.skipped += collector.skipped;
            let meta = MvtShapeMeta {
                layer: layer.name.clone(),
                properties: feature_properties(feature, layer),
            };
            // 元数据按图形数量复制，保证与三个向量按索引对齐。
            decoded.point_meta.extend(std::iter::repeat_n(
                meta.clone(),
                collector.shapes.points.len(),
            ));
            decoded.line_meta.extend(std::iter::repeat_n(
                meta.clone(),
                collector.shapes.polylines.len(),
            ));
            decoded
                .polygon_meta
                .extend(std::iter::repeat_n(meta, collector.shapes.polygons.len()));
            // 最后才把几何搬进结果，避免上面统计时长度已变化。
            decoded.shapes.points.extend(collector.shapes.points);
            decoded.shapes.polylines.extend(collector.shapes.polylines);
            decoded.shapes.polygons.extend(collector.shapes.polygons);
        }
    }
    decoded
}

/// 解码一个要素的标签（`tags` 是 key/value 索引对），返回属性表。
///
/// MVT 把字符串放在图层级的 `keys` / `values` 池里，要素只存索引。索引
/// 越界时跳过该对（`chunks_exact(2)` 保证不会出现半个对）；同名 key 由
/// 后出现的值覆盖。
///
/// # 参数
///
/// - `feature`：待解码的要素，只读取其 `tags`；
/// - `layer`：该要素所属图层，提供 `keys` / `values` 池。
///
/// # 返回
///
/// 属性名 -> 属性值（均已转成字符串）的映射；没有标签时为空表。
fn feature_properties(feature: &tile::Feature, layer: &tile::Layer) -> HashMap<String, String> {
    let mut properties = HashMap::new();
    for pair in feature.tags.chunks_exact(2) {
        let key = layer.keys.get(pair[0] as usize);
        let value = layer.values.get(pair[1] as usize);
        if let (Some(key), Some(value)) = (key, value) {
            properties.insert(key.clone(), tile_value_to_string(value));
        }
    }
    properties
}

/// 把 MVT 的 `Value`（7 种可选类型）转成字符串。
///
/// 按 protobuf 字段的常见顺序依次探测；一个值都没有时返回空字符串。浮点
/// 使用 Rust 默认格式，不保证与原始文本一致，但足以用于过滤与展示。
///
/// 该函数不会 panic，也不会因类型不匹配而报错——属性只是辅助信息。
fn tile_value_to_string(value: &tile::Value) -> String {
    // 字符串优先：绝大多数标签都是字符串。
    if let Some(value) = value.string_value.as_ref() {
        return value.clone();
    }
    if let Some(value) = value.bool_value {
        return value.to_string();
    }
    if let Some(value) = value.int_value {
        return value.to_string();
    }
    if let Some(value) = value.uint_value {
        return value.to_string();
    }
    if let Some(value) = value.sint_value {
        return value.to_string();
    }
    if let Some(value) = value.float_value {
        return value.to_string();
    }
    if let Some(value) = value.double_value {
        return value.to_string();
    }
    String::new()
}

/// 拒绝会让 `geozero` 读取器越界索引的命令流。
///
/// 读取器信任命令流（`geom[0]`、`geom[3]`、必须落在缓冲内的 `LineTo` 计数），
/// 因此截断的瓦片会让工作线程 panic 而不是返回解码错误。本函数按读取器的
/// 切片规则走一遍，但不解码任何几何。
///
/// # 返回
///
/// 仅当要素类型已知、命令流非空且能完整切分为 `MoveTo`/`LineTo`
/// （多边形还要 `ClosePath`）时返回 `true`。
///
/// # 不变量
///
/// 本函数是纯读操作：不修改要素，也不分配随输入规模增长的额外内存（只有
/// 几个标量）。
///
/// # 为什么需要它
///
/// `geozero` 的读取器按索引直接取命令流（例如 `geom[3]`），截断的瓦片会让
/// 索引越界并 panic。工作线程上的 panic 会毒化线程池，因此必须在进入读取器
/// 之前把不合法输入挡下来。
fn commands_valid(feature: &tile::Feature) -> bool {
    let stream = &feature.geometry;
    // 类型缺失或不是已知几何类型：直接拒绝。
    let Some(kind) = feature
        .r#type
        .and_then(|value| tile::GeomType::try_from(value).ok())
    else {
        return false;
    };
    if stream.is_empty() {
        return false;
    }
    // 命令字：低 3 位是命令 id，高位是参数个数。
    let command_id = stream[0] & 0x7;
    let command_count = (stream[0] >> 3) as usize;
    match kind {
        tile::GeomType::Unknown => false,
        tile::GeomType::Point => {
            // MoveTo(count) 后每个位置跟两个参数。
            command_id == 1 && command_count >= 1 && stream.len() > 2 * command_count
        }
        tile::GeomType::Linestring | tile::GeomType::Polygon => {
            let polygon = kind == tile::GeomType::Polygon;
            let mut position = 0usize;
            // 逐个 part（多边形是逐个环）前进，直到消费完整个命令流。
            while position < stream.len() {
                // 一个 part 至少需要 MoveTo + 坐标 + LineTo 命令字。
                if stream.len() - position < 4 {
                    return false;
                }
                // 每个 part / 环都以“恰好一个位置”的 MoveTo 开头。
                if stream[position] & 0x7 != 1 || stream[position] >> 3 != 1 {
                    return false;
                }
                // 下一条命令必须是 LineTo；其计数决定该 part 的大小。
                if stream[position + 3] & 0x7 != 2 {
                    return false;
                }
                let line_count = (stream[position + 3] >> 3) as usize;
                let mut size = 4 + 2 * line_count;
                if polygon {
                    // 环由 ClosePath(1) 收尾，因此还要多一个命令字。
                    if stream.len() - position <= size {
                        return false;
                    }
                    if stream[position + size] & 0x7 != 7 {
                        return false;
                    }
                    size += 1;
                }
                if stream.len() - position < size {
                    return false;
                }
                position += size;
            }
            // 空流在上面的 `position > 0` 处被拒绝（此处 position 至少为 0）。
            position > 0
        }
    }
}

// ---------------------------------------------------------------------------
// 几何收集：GeomProcessor 回调把命令流翻译成 plot 图形。
// ---------------------------------------------------------------------------

/// 把一个要素的几何收集成带图层样式的 plot 图形。
///
/// 同一要素内所有子几何共享 `color`；`path` 在 `linestring_begin` 与对应
/// 的 `*_end` 之间累积顶点，`ring_mode` 区分“折线”与“多边形环”，
/// `ring_index` 用于识别外环/内环。
///
/// # 状态机
///
/// ```text
/// 空闲 --linestring_begin--> 路径中 --linestring_end--> 空闲
/// 空闲 --polygon_begin----> 环模式 --polygon_end-----> 空闲
/// ```
///
/// `xy` 在“路径中”时向 `path` 追加顶点，在“空闲”时直接产出点标记。
struct Collector {
    /// 当前瓦片的地理包围盒，用于坐标映射。
    bounds: TileBounds,
    /// 当前图层的瓦片范围（已转为 `f64` 且非零）。
    extent: f64,
    /// 当前图层的颜色。
    color: [f32; 4],
    /// 累积出的图形。
    shapes: DemoShapes,
    /// 正在构建的当前路径/环的顶点。
    path: Vec<[f64; 2]>,
    /// 是否正处于一条路径内部（决定 `xy` 是加点还是加线顶点）。
    in_path: bool,
    /// 当前是否在多边形模式（环）而非折线模式。
    ring_mode: bool,
    /// 环序号：0 为外环，>0 为内环（洞）。
    ring_index: usize,
    /// 被丢弃的内部环数量。
    holes: usize,
    /// 被丢弃的退化几何数量。
    skipped: usize,
}

impl Collector {
    /// 为一块瓦片的一个要素创建收集器。
    ///
    /// `bounds`/`extent` 用于坐标映射，`color` 是该要素所属图层的颜色。
    fn new(bounds: TileBounds, extent: f64, color: [f32; 4]) -> Self {
        Self {
            bounds,
            extent,
            color,
            shapes: DemoShapes::empty(),
            path: Vec::new(),
            in_path: false,
            ring_mode: false,
            ring_index: 0,
            holes: 0,
            skipped: 0,
        }
    }

    /// 把瓦片局部坐标映射为 WGS84 坐标。
    fn position(&self, x: f64, y: f64) -> [f64; 2] {
        tile_bounds_point_to_lonlat(self.bounds, x, y, self.extent)
    }

    /// 结束当前折线：顶点不足 2 个则计一次跳过，否则追加一条折线。
    ///
    /// 用 `std::mem::take` 取走 `path`，保证缓冲区被清空且容量可复用。
    fn finish_line(&mut self) {
        let points = std::mem::take(&mut self.path);
        if points.len() < 2 {
            self.skipped += 1;
            return;
        }
        self.shapes.polylines.push(GeoPolyline {
            points,
            width_px: LINE_WIDTH_PX,
            color: self.color,
        });
    }

    /// 结束当前环：外环生成多边形，内环只计数。
    ///
    /// 先去掉 MVT 约定的闭合重复点（plot 的轮廓会自行闭合），再判断角色：
    /// `ring_index > 0` 是洞，直接丢弃并计入 `holes`；外环少于 3 个顶点则
    /// 计一次跳过。
    fn finish_ring(&mut self) {
        let mut ring = std::mem::take(&mut self.path);
        if ring.len() >= 2 && ring[0] == ring[ring.len() - 1] {
            // MVT 的环会重复首个位置；plot 轮廓自己闭合环，因此重复顶点
            // 必须去掉，否则描边会出现双重拐角。
            ring.pop();
        }
        if self.ring_index > 0 {
            // 内部环：只计数不填充（plot 不支持洞）。
            self.holes += 1;
            return;
        }
        if ring.len() < 3 {
            self.skipped += 1;
            return;
        }
        self.shapes.polygons.push(GeoPolygon {
            ring,
            fill: [
                self.color[0],
                self.color[1],
                self.color[2],
                POLYGON_FILL_ALPHA,
            ],
            stroke: [
                self.color[0],
                self.color[1],
                self.color[2],
                POLYGON_STROKE_ALPHA,
            ],
            width_px: POLYGON_STROKE_PX,
        });
    }
}

impl GeomProcessor for Collector {
    /// 收到一个顶点（瓦片局部坐标，已由 geozero 解完 ZigZag）。
    ///
    /// 处于路径内部时追加到 `path`；否则视为独立点，直接生成点标记。
    fn xy(&mut self, x: f64, y: f64, _idx: usize) -> GeoResult<()> {
        let position = self.position(x, y);
        if self.in_path {
            self.path.push(position);
        } else {
            self.shapes.points.push(GeoPoint {
                lon: position[0],
                lat: position[1],
                size_px: POINT_SIZE_PX,
                color: self.color,
            });
        }
        Ok(())
    }

    /// 一条线（折线的 part 或多边形的环）开始。
    ///
    /// `idx` 是环序号，用于区分外环与洞；同时清空复用缓冲区。
    /// 注意 MVT 中一个 MultiLineString 的多个 part 会连续触发 begin/end，
    /// 每次都应产出一条独立折线。
    fn linestring_begin(&mut self, _tagged: bool, _size: usize, idx: usize) -> GeoResult<()> {
        self.in_path = true;
        self.path.clear();
        self.ring_index = idx;
        Ok(())
    }

    /// 一条线结束：按 `ring_mode` 决定收成折线还是环。
    fn linestring_end(&mut self, _tagged: bool, _idx: usize) -> GeoResult<()> {
        self.in_path = false;
        if self.ring_mode {
            self.finish_ring();
        } else {
            self.finish_line();
        }
        Ok(())
    }

    /// 多边形开始：切换到环模式并把环序号归零。
    fn polygon_begin(&mut self, _tagged: bool, _size: usize, _idx: usize) -> GeoResult<()> {
        self.ring_mode = true;
        self.ring_index = 0;
        Ok(())
    }

    /// 多边形结束：退出环模式并清空残留路径，为下一个要素做准备。
    fn polygon_end(&mut self, _tagged: bool, _idx: usize) -> GeoResult<()> {
        self.ring_mode = false;
        self.in_path = false;
        self.path.clear();
        Ok(())
    }
}
// ---------------------------------------------------------------------------
// 瓦片来源：本地目录优先，其次 HTTP 模板。
// ---------------------------------------------------------------------------

/// MVT 瓦片从哪里来：HTTP 模板、本地目录，或两者兼有。
///
/// 先尝试本地文件（`local_dir` 下的 `{z}/{x}/{y}.mvt`）；不存在时展开 URL
/// 模板（`{z}`、`{x}`、`{y}`）并通过 HTTP 拉取。空模板表示禁用 HTTP，空
/// 目录表示禁用本地查找；两者都为空的来源会返回 [`MvtError::NoSource`]。
///
/// 这套“本地优先”的顺序让同一份配置既能离线跑（预下载瓦片），也能连到
/// 验收服务器。
pub struct MvtSource {
    /// URL 模板；已 trim，空串表示禁用 HTTP。
    url_template: String,
    /// 本地瓦片根目录；空路径表示禁用本地查找。
    local_dir: PathBuf,
    /// 单瓦片超时，同时作用于连接、读取与写入。
    timeout: Duration,
    /// 复用的 ureq Agent，内含超时与 User-Agent 配置。
    agent: ureq::Agent,
}

impl std::fmt::Debug for MvtSource {
    /// 手写 `Debug`：`ureq::Agent` 不实现 `Debug`，因此只打印配置项。
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MvtSource")
            .field("url_template", &self.url_template)
            .field("local_dir", &self.local_dir)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl MvtSource {
    /// 用默认超时（[`DEFAULT_TIMEOUT`]）创建来源。
    ///
    /// `url_template` 会 trim 后保存；`local_dir` 原样保存。
    pub fn new(url_template: impl Into<String>, local_dir: impl Into<PathBuf>) -> Self {
        Self::with_timeout(url_template, local_dir, DEFAULT_TIMEOUT)
    }

    /// 用自定义超时创建来源。
    ///
    /// 超时同时作用于连接、读取与写入；`Agent` 在构造时一次性建好，之后
    /// 每个瓦片请求复用它（复用连接池）。
    pub fn with_timeout(
        url_template: impl Into<String>,
        local_dir: impl Into<PathBuf>,
        timeout: Duration,
    ) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(timeout)
            .timeout_read(timeout)
            .timeout_write(timeout)
            .user_agent(USER_AGENT)
            .build();
        Self {
            url_template: url_template.into().trim().to_string(),
            local_dir: local_dir.into(),
            timeout,
            agent,
        }
    }

    /// 当 URL 模板与本地目录至少配置了一个时返回 `true`。
    ///
    /// 调用方据此决定是否启用矢量图层；两者皆空时任何 `fetch` 都会失败。
    pub fn is_configured(&self) -> bool {
        !self.url_template.is_empty() || !self.local_dir.as_os_str().is_empty()
    }

    /// 供启动日志使用的一行式描述。
    ///
    /// 未配置的部分显示为 `none`，超时以毫秒展示，便于日志一眼看清来源。
    pub fn label(&self) -> String {
        let local = if self.local_dir.as_os_str().is_empty() {
            "none".to_string()
        } else {
            self.local_dir.display().to_string()
        };
        let remote = if self.url_template.is_empty() {
            "none".to_string()
        } else {
            self.url_template.clone()
        };
        format!(
            "local {local} / url {remote} / timeout {} ms",
            self.timeout.as_millis()
        )
    }

    /// 返回单块瓦片的 URL；未配置模板时返回 `None`。
    ///
    /// 模板中的 `{z}`、`{x}`、`{y}` 会被逐一双向替换成十进制坐标。
    pub fn url_for(&self, id: TileId) -> Option<String> {
        if self.url_template.is_empty() {
            return None;
        }
        Some(
            self.url_template
                .replace("{z}", &id.z.to_string())
                .replace("{x}", &id.x.to_string())
                .replace("{y}", &id.y.to_string()),
        )
    }

    /// 返回本地 `{z}/{x}/{y}.mvt` 路径（拼接在配置的目录之下）。
    ///
    /// 即使本地查找未配置也会返回一个路径；是否使用由 [`Self::fetch`] 决定。
    pub fn local_path(&self, id: TileId) -> PathBuf {
        self.local_dir
            .join(id.z.to_string())
            .join(id.x.to_string())
            .join(format!("{}.mvt", id.y))
    }

    /// 从本地目录读取瓦片，或从 URL 模板拉取瓦片。
    ///
    /// # 返回
    ///
    /// 成功时返回瓦片字节与来源标记（[`MvtOrigin`]）。本地文件存在但为空
    /// 视为 [`MvtError::Io`]；两者都不可用时返回 [`MvtError::NoSource`]。
    ///
    /// # 不变量
    ///
    /// 只要本地文件存在，就绝不会发起网络请求。
    pub fn fetch(&self, id: TileId) -> Result<(Vec<u8>, MvtOrigin), MvtError> {
        if !self.local_dir.as_os_str().is_empty() {
            let path = self.local_path(id);
            // 只有“确实是文件”才走本地分支；目录或缺失都继续尝试 HTTP。
            if path.is_file() {
                let bytes = std::fs::read(&path).map_err(|error| MvtError::Io {
                    path: path.display().to_string(),
                    message: error.to_string(),
                })?;
                // 空文件通常是下载中断留下的残骸，明确报错而不是交给解码器。
                if bytes.is_empty() {
                    return Err(MvtError::Io {
                        path: path.display().to_string(),
                        message: "empty tile file".to_string(),
                    });
                }
                return Ok((bytes, MvtOrigin::Local));
            }
        }
        match self.url_for(id) {
            Some(url) => self
                .fetch_url(&url, id)
                .map(|bytes| (bytes, MvtOrigin::Online)),
            None => Err(MvtError::NoSource {
                z: id.z,
                x: id.x,
                y: id.y,
                path: self.local_path(id).display().to_string(),
            }),
        }
    }

    /// 通过 HTTP 拉取一个瓦片，并做状态码与大小检查。
    ///
    /// `Accept` 头同时声明 MVT 与通用二进制类型，兼容只认 octet-stream 的
    /// 服务端。响应体最多读取 [`MAX_TILE_BYTES`] 字节；非 2xx 状态码会映射
    /// 为 [`MvtError::HttpStatus`]，空响应体视为 [`MvtError::Http`]。
    fn fetch_url(&self, url: &str, id: TileId) -> Result<Vec<u8>, MvtError> {
        use std::io::Read;

        let response = self
            .agent
            .get(url)
            .set(
                "Accept",
                "application/vnd.mapbox-vector-tile, application/x-protobuf, \
                 application/octet-stream, */*",
            )
            .call()
            .map_err(|error| MvtError::Http {
                url: url.to_string(),
                message: error.to_string(),
            })?;
        let status = response.status();
        // ureq 会把 4xx/5xx 也作为错误返回，这里仍显式检查一次以保证语义。
        if !(200..300).contains(&status) {
            return Err(MvtError::HttpStatus {
                url: url.to_string(),
                status,
            });
        }
        // 预分配 64 KiB（典型瓦片大小），再用 take 限制最大读取量。
        let mut bytes = Vec::with_capacity(64 * 1024);
        response
            .into_reader()
            .take(MAX_TILE_BYTES as u64)
            .read_to_end(&mut bytes)
            .map_err(|error| MvtError::Http {
                url: url.to_string(),
                message: error.to_string(),
            })?;
        if bytes.is_empty() {
            return Err(MvtError::Http {
                url: url.to_string(),
                message: "empty tile body".to_string(),
            });
        }
        log::debug!(
            "MVT tile {}/{}/{} fetched ({} bytes)",
            id.z,
            id.x,
            id.y,
            bytes.len()
        );
        Ok(bytes)
    }
}

/// 本地 MVT 瓦片路径，供 `--mvt-dir` 帮助文本与日志使用。
///
/// 与 [`MvtSource::local_path`] 的规则相同，但以自由函数形式提供，便于在
/// 尚未构造来源时计算路径。
#[allow(dead_code)]
pub fn local_tile_path(root: &Path, id: TileId) -> PathBuf {
    root.join(id.z.to_string())
        .join(id.x.to_string())
        .join(format!("{}.mvt", id.y))
}

// ---------------------------------------------------------------------------
// 单元测试：覆盖坐标映射、几何解码、损坏输入、来源解析与本地优先策略。
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// 创建测试专用临时目录（带进程号与纳秒时间戳，避免并发冲突）。
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ew_gis_mvt_{}_{}_{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.subsec_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    /// 构造一个只含类型与命令流的要素，其余字段取默认值。
    fn feature(kind: tile::GeomType, geometry: Vec<u32>) -> tile::Feature {
        tile::Feature {
            r#type: Some(kind as i32),
            geometry,
            ..Default::default()
        }
    }

    /// 构造一个 v2 图层（指定名称、extent 与要素列表）。
    fn layer(name: &str, extent: u32, features: Vec<tile::Feature>) -> tile::Layer {
        tile::Layer {
            version: 2,
            name: name.to_string(),
            extent: Some(extent),
            features,
            ..Default::default()
        }
    }

    /// 把若干图层编码成一块完整的 MVT 瓦片字节。
    fn encode(layers: Vec<tile::Layer>) -> Vec<u8> {
        let tile = Tile { layers };
        tile.encode_to_vec()
    }

    /// 编码一个闭合环（MoveTo、带增量的 LineTo、ClosePath）。
    ///
    /// 顶点顺序决定环的角色：瓦片空间中的顺时针是外环，逆时针是洞
    /// （MVT 约定）；因此调用方需要按此顺序组织顶点。
    fn ring_stream(points: &[(i32, i32)]) -> Vec<u32> {
        assert!(points.len() >= 3, "a ring needs three vertices");
        let mut stream = Vec::with_capacity(4 + 2 * points.len());
        stream.push(9); // MoveTo(1)
        stream.push(zigzag(points[0].0));
        stream.push(zigzag(points[0].1));
        stream.push((((points.len() - 1) as u32) << 3) | 2); // LineTo(n - 1)
        // LineTo 的参数是相邻顶点的差分，逐对做 ZigZag。
        for pair in points.windows(2) {
            stream.push(zigzag(pair[1].0 - pair[0].0));
            stream.push(zigzag(pair[1].1 - pair[0].1));
        }
        stream.push(15); // ClosePath(1)
        stream
    }

    /// 顺时针（外环）矩形。
    fn rect_stream(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<u32> {
        ring_stream(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    /// MVT 的 ZigZag 编码：把有符号数交错成无符号数。
    fn zigzag(value: i32) -> u32 {
        ((value << 1) ^ (value >> 31)) as u32
    }

    /// 瓦片局部坐标到经纬度的映射：四角、中心与非默认 extent 都正确。
    #[test]
    fn tile_local_coordinates_map_to_lonlat() {
        // z=2/x=1/y=1：经度 -90..0，纬度 0..66.5133。
        let id = TileId::new(2, 1, 1);
        let bounds = tile_bounds(id);
        assert!((bounds.lon_min + 90.0).abs() < 1e-9);
        assert!((bounds.lon_max - 0.0).abs() < 1e-9);
        assert!((bounds.lat_max - 66.513_260_443_111_86).abs() < 1e-6);
        assert!(bounds.lat_min.abs() < 1e-9);

        // (0,0) 是西北角；y 向南增长。
        let nw = tile_point_to_lonlat(id, 0.0, 0.0, 4096);
        assert!((nw[0] - bounds.lon_min).abs() < 1e-12);
        assert!((nw[1] - bounds.lat_max).abs() < 1e-12);

        let se = tile_point_to_lonlat(id, 4096.0, 4096.0, 4096);
        assert!((se[0] - bounds.lon_max).abs() < 1e-12);
        assert!((se[1] - bounds.lat_min).abs() < 1e-12);

        // 瓦片中心对应瓦片盒的中心。
        let middle = tile_point_to_lonlat(id, 2048.0, 2048.0, 4096);
        assert!((middle[0] + 45.0).abs() < 1e-9);
        assert!((middle[1] - 33.256_630_221_555_93).abs() < 1e-6);

        // 非默认 extent（512）按同样比例缩放。
        let quarter = tile_point_to_lonlat(id, 128.0, 384.0, 512);
        assert!((quarter[0] + 67.5).abs() < 1e-9);
        assert!((quarter[1] - 16.628_315_110_777_965).abs() < 1e-6);
    }

    /// 点、线、面三类几何都能解码成对应 plot 图形并套用图层样式。
    ///
    /// 一块瓦片放三个图层，正好验证“颜色按图层顺序分配”这条规则：points
    /// 取第 0 色、roads 取第 1 色、landuse 取第 2 色。
    #[test]
    fn point_line_and_polygon_decode_to_plot_shapes() {
        let id = TileId::new(2, 1, 1);
        let point = feature(tile::GeomType::Point, vec![9, 20, 20]); // (10,10)
        // (2,2) -> (2,10) -> (10,10)
        let line = feature(tile::GeomType::Linestring, vec![9, 4, 4, 18, 0, 16, 16, 0]);
        let polygon = feature(tile::GeomType::Polygon, rect_stream(10, 10, 30, 30));
        let bytes = encode(vec![
            layer("points", 4096, vec![point]),
            layer("roads", 4096, vec![line]),
            layer("landuse", 4096, vec![polygon]),
        ]);

        let tile = decode_mvt(id, &bytes).expect("decode");
        assert_eq!(tile.id, id);
        assert_eq!(tile.layers, 3);
        assert_eq!(tile.features, 3);
        assert_eq!(tile.skipped, 0);
        assert_eq!(tile.holes, 0);
        assert_eq!(tile.shapes.counts(), [1, 1, 1, 0]);
        assert_eq!(tile.shape_count(), 3);

        // 点：坐标、大小与图层颜色（第 0 层）。
        let expected = tile_point_to_lonlat(id, 10.0, 10.0, 4096);
        let marker = tile.shapes.points[0];
        assert!((marker.lon - expected[0]).abs() < 1e-9);
        assert!((marker.lat - expected[1]).abs() < 1e-9);
        assert_eq!(marker.size_px, POINT_SIZE_PX);
        assert_eq!(marker.color, layer_color(0));

        // 线：三个顶点、线宽与第 1 层颜色。
        let line = &tile.shapes.polylines[0];
        assert_eq!(line.points.len(), 3);
        assert_eq!(line.width_px, LINE_WIDTH_PX);
        assert_eq!(line.color, layer_color(1));
        let start = tile_point_to_lonlat(id, 2.0, 2.0, 4096);
        assert!((line.points[0][0] - start[0]).abs() < 1e-9);
        assert!((line.points[0][1] - start[1]).abs() < 1e-9);

        // 闭合顶点被去掉：轮廓会自行闭合环。
        let polygon = &tile.shapes.polygons[0];
        assert_eq!(polygon.ring.len(), 4);
        assert!((polygon.fill[3] - POLYGON_FILL_ALPHA).abs() < 1e-6);
        assert!((polygon.stroke[3] - POLYGON_STROKE_ALPHA).abs() < 1e-6);
        assert_eq!(polygon.width_px, POLYGON_STROKE_PX);
        assert_eq!(polygon.fill[0], layer_color(2)[0]);
    }

    /// 多点与多线按 part 展开：每个位置/部分各自成为独立图形。
    #[test]
    fn multipoint_and_multilinestring_expand_per_part() {
        let id = TileId::new(1, 0, 0);
        // (5,7) 然后 (3,2)，取自 geozero 自带的多点样例。
        let points = feature(tile::GeomType::Point, vec![17, 10, 14, 3, 9]);
        // 两个 part：(2,2)->(2,10)->(10,10) 与 (1,1)->(3,5)。
        let lines = feature(
            tile::GeomType::Linestring,
            vec![9, 4, 4, 18, 0, 16, 16, 0, 9, 17, 17, 10, 4, 8],
        );
        let bytes = encode(vec![layer("mixed", 4096, vec![points, lines])]);
        let tile = decode_mvt(id, &bytes).expect("decode");
        assert_eq!(tile.shapes.counts(), [2, 2, 0, 0]);
        assert_eq!(tile.skipped, 0);
        let first = tile_point_to_lonlat(id, 5.0, 7.0, 4096);
        assert!((tile.shapes.points[0].lon - first[0]).abs() < 1e-9);
        assert!((tile.shapes.points[0].lat - first[1]).abs() < 1e-9);
        assert_eq!(tile.shapes.polylines[1].points.len(), 2);
    }

    /// 逆向（逆时针）内环是洞：只计数，不生成第二个多边形。
    ///
    /// 洞的判定完全依赖环序号（`ring_index > 0`），而不是绕向；MVT 规范
    /// 保证同一要素中首个环是外环，后续环都是洞。
    #[test]
    fn polygon_holes_are_counted_but_not_rendered() {
        let id = TileId::new(2, 1, 1);
        let mut geometry = rect_stream(10, 10, 30, 30);
        // 逆时针内环：是洞，而不是第二个多边形。
        geometry.extend(ring_stream(&[(15, 15), (15, 25), (25, 25), (25, 15)]));
        let bytes = encode(vec![layer(
            "landuse",
            4096,
            vec![feature(tile::GeomType::Polygon, geometry)],
        )]);
        let tile = decode_mvt(id, &bytes).expect("decode");
        assert_eq!(tile.shapes.polygons.len(), 1);
        assert_eq!(tile.holes, 1);
        assert_eq!(tile.skipped, 0);
    }

    /// 损坏与未知类型的几何只计数跳过，绝不让解码 panic。
    ///
    /// 四种坏输入分别覆盖不同的预检分支：参数不足、计数越界、环未闭合、
    /// 类型缺失。
    #[test]
    fn malformed_and_unknown_geometries_are_skipped_not_panicking() {
        let id = TileId::new(0, 0, 0);
        let unknown = tile::Feature {
            r#type: None,
            ..Default::default()
        };
        let bytes = encode(vec![layer(
            "broken",
            4096,
            vec![
                // 截断的点：MoveTo 计数需要两个参数。
                feature(tile::GeomType::Point, vec![9]),
                // 线的 LineTo 计数超出命令流长度。
                feature(tile::GeomType::Linestring, vec![9, 4, 4, 18, 0]),
                // 多边形的环没有 ClosePath 收尾。
                feature(tile::GeomType::Polygon, vec![9, 4, 4, 26, 2, 2, 0, 0]),
                unknown,
            ],
        )]);
        let tile = decode_mvt(id, &bytes).expect("decode");
        assert_eq!(tile.features, 4);
        assert_eq!(tile.skipped, 4);
        assert_eq!(tile.shapes.counts(), [0, 0, 0, 0]);
    }

    /// 垃圾字节返回解码错误；空缓冲区是合法的空 protobuf 消息。
    ///
    /// 空输入不应被当成错误：protobuf 允许零长度消息，它表示“没有图层”。
    #[test]
    fn garbage_bytes_report_a_decode_error() {
        let error = decode_mvt(TileId::new(1, 0, 0), b"not a vector tile")
            .expect_err("garbage must not decode");
        assert!(matches!(error, MvtError::Decode { .. }), "{error}");
        // 空缓冲区是合法的空 protobuf 消息：没有图层，也不算错误。
        let empty = decode_mvt(TileId::new(1, 0, 0), b"").expect("empty protobuf");
        assert_eq!(empty.layers, 0);
    }

    /// 没有图层的瓦片是合法的空瓦片。
    ///
    /// 空瓦片在真实数据中很常见（海洋、荒漠），调用方不应把它当错误。
    #[test]
    fn a_tile_without_layers_is_empty_but_valid() {
        let tile = decode_mvt(TileId::new(3, 1, 2), &encode(Vec::new())).expect("decode");
        assert_eq!(tile.layers, 0);
        assert_eq!(tile.features, 0);
        assert_eq!(tile.shapes.counts(), [0, 0, 0, 0]);
    }

    /// 图层颜色按 8 项循环，且 8 种颜色两两不同。
    ///
    /// “两两不同”保证同一瓦片里相邻图层不会撞色；循环则保证超过 8 个图层
    /// 时仍有稳定、可预期的配色。
    #[test]
    fn layer_colours_cycle_through_eight_entries() {
        assert_eq!(LAYER_COLORS.len(), 8);
        for (index, color) in LAYER_COLORS.iter().enumerate() {
            assert_eq!(layer_color(index), *color);
            // 两两比较，确保调色板没有重复色。
            for other in LAYER_COLORS.iter().skip(index + 1) {
                assert_ne!(color, other);
            }
        }
        assert_eq!(layer_color(8), layer_color(0));
        assert_eq!(layer_color(11), layer_color(3));
    }

    /// URL 模板展开、本地路径拼接与“未配置”判定。
    ///
    /// 三种配置形态（两者都有 / 只有本地 / 都没有）在这里一次覆盖，确保
    /// `is_configured` 与 `url_for` 的语义一致。
    #[test]
    fn source_resolves_url_and_local_paths() {
        let source = MvtSource::new("http://127.0.0.1:8080/tiles/{z}/{x}/{y}.mvt", "assets/mvt");
        let id = TileId::new(3, 4, 5);
        assert!(source.is_configured());
        assert_eq!(
            source.url_for(id).as_deref(),
            Some("http://127.0.0.1:8080/tiles/3/4/5.mvt")
        );
        assert_eq!(
            source.local_path(id),
            Path::new("assets/mvt").join("3").join("4").join("5.mvt")
        );
        assert_eq!(
            local_tile_path(Path::new("root"), id),
            Path::new("root").join("3").join("4").join("5.mvt")
        );

        // 只配置本地目录：仍是“已配置”，但没有 URL。
        let local_only = MvtSource::new("", "assets/mvt");
        assert_eq!(local_only.url_for(id), None);
        assert!(local_only.is_configured());

        // 两者皆空：未配置，fetch 必须给出 NoSource 并带上坐标。
        let empty = MvtSource::new("", "");
        assert!(!empty.is_configured());
        assert_eq!(empty.url_for(id), None);
        assert!(matches!(
            empty.fetch(id),
            Err(MvtError::NoSource {
                z: 3,
                x: 4,
                y: 5,
                ..
            })
        ));
    }

    /// 本地文件存在时必须优先命中，绝不触碰网络。
    ///
    /// 这是离线可用性的关键保证：把 URL 指向关闭端口，若实现偷偷发起请求，
    /// 这个测试会因超时或连接错误而失败。
    #[test]
    fn fetch_reads_the_local_tile_before_the_url() {
        let dir = temp_dir("local_first");
        let id = TileId::new(2, 1, 1);
        let path = dir.join("2").join("1").join("1.mvt");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create tile dir");
        std::fs::write(
            &path,
            encode(vec![layer(
                "points",
                4096,
                vec![feature(tile::GeomType::Point, vec![9, 20, 20])],
            )]),
        )
        .expect("write tile");

        // URL 指向关闭的端口；因为本地文件存在，它绝不应该被访问。
        let source = MvtSource::with_timeout(
            "http://127.0.0.1:9/{z}/{x}/{y}.mvt",
            &dir,
            Duration::from_millis(250),
        );
        let (bytes, origin) = source.fetch(id).expect("local fetch");
        assert_eq!(origin, MvtOrigin::Local);
        let tile = decode_mvt(id, &bytes).expect("decode");
        assert_eq!(tile.shapes.points.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 本地缺失且未配置 URL 时，错误信息应包含瓦片坐标与期望路径。
    ///
    /// 错误文本直接进入用户可见的日志，因此必须能指导用户去预下载哪一块
    /// 瓦片。
    #[test]
    fn missing_local_tile_without_a_url_reports_the_path() {
        let dir = temp_dir("missing");
        let source = MvtSource::new("", &dir);
        let error = source
            .fetch(TileId::new(4, 2, 3))
            .expect_err("nothing to fetch");
        let text = error.to_string();
        assert!(text.contains("4/2/3"), "{text}");
        assert!(text.contains("3.mvt"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 拒绝连接的 HTTP 端点应快速失败（短超时，不访问外网）。
    ///
    /// 只断言 `is_err()`：不同操作系统给出的错误码不同，测试不应绑定具体
    /// 变体。
    #[test]
    fn refused_http_endpoint_reports_an_error() {
        // 回环地址 + 关闭端口：不涉及外部网络，也不会挂住（超时很短）。
        // 具体错误变体取决于操作系统错误，因此只断言失败。
        let source = MvtSource::with_timeout(
            "http://127.0.0.1:9/{z}/{x}/{y}.mvt",
            "",
            Duration::from_millis(250),
        );
        assert!(source.fetch(TileId::new(1, 0, 0)).is_err());
    }
}
