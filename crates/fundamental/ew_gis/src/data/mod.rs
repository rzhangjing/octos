//! 矢量地图导入：ESRI Shapefile（`.shp`）与 GeoJSON。
//!
//! 两个加载器都产出绘制场景（plot）当前已经在渲染的同一种作者类型
//! （[`DemoShapes`]），因此导入的数据不需要任何新的 GPU 管线：点标记、
//! 折线和多边形填充全部复用既有的三个绘制批次。
//!
//! ## 覆盖范围
//!
//! * Shapefile：Point / PointM / PointZ、MultiPoint（含 M/Z）、Polyline（含
//!   M/Z）、Polygon（含 M/Z）。只读取 `.shp` 的几何；`.dbf` 属性被忽略
//!   （为将来的标签/属性处理预留）。`.prj` 会被检查但**不会**被采纳：
//!   坐标按 WGS84 直接使用，永远不做重投影，因此使用其他 CRS 的 shapefile
//!   会被绘制到错误的位置。加载器改为记录一条警告（见
//!   [`LoadedShapes::warnings`]）。
//! * GeoJSON：FeatureCollection / Feature / 裸 Geometry，以及其中的
//!   Point、MultiPoint、LineString、MultiLineString、Polygon、MultiPolygon
//!   和 GeometryCollection（递归处理）。
//! * 内部环（洞）只计数并跳过，不参与渲染。
//! * 非法、空以及超出上限的几何会被跳过并计数；单个坏记录永远不会中断
//!   整个导入。
//!
//! ## 样式
//!
//! 共用一套调色板（见 [`PALETTE`]）；标记大小为 [`POINT_SIZE_PX`]，折线宽
//! [`LINE_WIDTH_PX`]，多边形描边宽 [`POLYGON_STROKE_PX`]，多边形填充半透明。
//! 颜色按导入要素逐个循环。
//!
//! ## 上限
//!
//! 每个文件最多导入 [`MAX_FEATURES`] 个图形，从而把启动与首帧开销限定在
//! 1 万点 / 1 千线 / 500 多边形这一验收用例的规模内。
//!
//! ## 数据流
//!
//! ```text
//! 文件 / 内存文本
//!   -> GeoJSON 解析 或 Shapefile 记录迭代
//!   -> Builder（坐标校验、可选容量检查、样式着色、计数）
//!   -> LoadedShapes（DemoShapes + 统计信息）
//!   -> plot 场景的三个绘制批次
//! ```
//!
//! ## 错误策略
//!
//! 只有“整个文件无法打开/解析”才通过 [`DataError`] 向上传播；单个几何的
//! 问题一律降级为 [`LoadedShapes::skipped`] 计数加一条警告。这条分界线让
//! 部分损坏的真实数据仍然可用，同时不掩盖文件级错误。
//!
//! ## 性能
//!
//! 导入是单线程、一次性完成的，因此不需要加锁；所有 Vec 都按已知长度
//! `with_capacity` 预分配。合并（[`LoadedShapes::merge`]）只做扩展，不重新
//! 校验坐标。

use std::path::Path;
use std::time::Instant;

use geojson::{GeoJson, Value};
use shapefile::{PolygonRing, Shape};

use crate::scene::plot::{DemoShapes, GeoPoint, GeoPolygon, GeoPolyline};

// MVT（Mapbox Vector Tile）解码器独立成子模块；其入口在 `mvt` 模块内。
pub mod mvt;

// ---------------------------------------------------------------------------
// 样式常量：集中在一处，便于整体调参与视觉验收。
// ---------------------------------------------------------------------------

/// 导入要素的点标记直径（像素）。
pub const POINT_SIZE_PX: f32 = 6.0;
/// 导入折线的线宽（像素）。
pub const LINE_WIDTH_PX: f32 = 2.0;
/// 导入多边形的轮廓线宽（像素）。
pub const POLYGON_STROKE_PX: f32 = 2.0;
/// 导入多边形的填充透明度（0 = 全透明，1 = 不透明）。
pub const POLYGON_FILL_ALPHA: f32 = 0.30;
/// 导入多边形轮廓的透明度，接近不透明以便边界清晰可辨。
pub const POLYGON_STROKE_ALPHA: f32 = 0.95;

/// 单个文件可导入图形数量的硬上限。即使数据集病态地大，也能让启动和首次
/// 几何构建的开销保持有界；超过上限的要素会计入 [`LoadedShapes::capped`]
/// 而不是被静默丢弃。
pub const MAX_FEATURES: usize = 50_000;

/// 导入矢量数据共用的颜色调色板（RGBA，线性分量，取值 `[0, 1]`）。
///
/// 要素按索引取模循环使用这些颜色，因此相邻要素颜色不同、整体观感稳定；
/// 调色板长度 8 为 2 的幂，取模代价低。
pub const PALETTE: [[f32; 4]; 8] = [
    [0.25, 0.78, 1.00, 1.00],
    [1.00, 0.72, 0.28, 1.00],
    [0.45, 0.95, 0.52, 1.00],
    [1.00, 0.45, 0.58, 1.00],
    [0.72, 0.62, 1.00, 1.00],
    [1.00, 0.92, 0.55, 1.00],
    [0.35, 0.92, 0.90, 1.00],
    [0.95, 0.60, 0.30, 1.00],
];

// ---------------------------------------------------------------------------
// 错误类型：文件级失败才走这里，几何级问题走 LoadedShapes 的计数。
// ---------------------------------------------------------------------------

/// 矢量数据导入过程中可能出现的错误。
///
/// 所有变体都携带出错的 `path`（便于日志定位），并且只描述“这个文件无法
/// 导入”，不包含任何几何级细节——几何级问题走 [`LoadedShapes::skipped`]
/// 的计数通道，不会让整个导入失败。
#[derive(Clone, Debug, thiserror::Error)]
pub enum DataError {
    /// 文件读取失败（不存在、无权限、非 UTF-8 等）。
    #[error("cannot read {path}: {message}")]
    Io {
        /// 出错的路径，已转成字符串用于展示。
        path: String,
        /// 底层 I/O 错误的文本描述。
        message: String,
    },
    /// GeoJSON 语法或结构非法。
    #[error("invalid GeoJSON in {path}: {message}")]
    GeoJson {
        /// 出错的路径（或内联来源名）。
        path: String,
        /// 解析器给出的错误描述。
        message: String,
    },
    /// Shapefile 头部或记录非法、不可读。
    #[error("invalid shapefile {path}: {message}")]
    Shapefile {
        /// 出错的路径。
        path: String,
        /// shapefile 解析错误描述。
        message: String,
    },
    /// 扩展名不受支持（只接受 `.shp`、`.geojson`、`.json`）。
    #[error("unsupported vector format {path} (.{extension}); use .shp or .geojson")]
    Unsupported {
        /// 出错的路径。
        path: String,
        /// 归一化为小写的扩展名（可能为空字符串）。
        extension: String,
    },
}

/// 从一个文件导入的图形集合，外加验收报告与启动日志所需的计数器。
///
/// `Default` 的实现给出“什么都没导入”的空结果；`skipped`/`holes`/`capped`
/// 三者互不重叠，分别对应“坏几何”“被丢弃的洞”“超上限”三种情况。
#[derive(Clone, Debug, Default)]
pub struct LoadedShapes {
    /// 已解析、可直接交给 plot 场景渲染的图形（点/线/面/扇区）。
    pub shapes: DemoShapes,
    /// 因为非法、为空或不受支持而被跳过的几何数量。
    pub skipped: usize,
    /// 因为 plot 场景只渲染外环而被丢弃的内部环数量。
    pub holes: usize,
    /// 因为达到 [`MAX_FEATURES`] 而被丢弃的几何数量。
    pub capped: usize,
    /// 供启动日志展示的警告（最多 32 条，避免日志被刷屏）。
    pub warnings: Vec<String>,
    /// 来源文件路径，或内联数据时的自定义名称；合并时以逗号拼接。
    pub source: String,
    /// 本次（或多次合并后的）导入耗时，单位毫秒。
    pub elapsed_ms: f64,
}

impl LoadedShapes {
    /// 已导入图形总数（点 + 折线 + 多边形 + 扇区）。
    ///
    /// 该值是 `capped` 判断的输入之一，也是验收报告里的 “N shapes”。
    pub fn feature_count(&self) -> usize {
        self.shapes.counts().iter().sum()
    }

    /// 把另一个文件的导入结果并入当前结果。
    ///
    /// 各类计数直接相加，`source` 非空时以 `", "` 连接；用于多文件叠加导入
    /// 的场景。合并不会重新做上限检查，调用方应保证总量仍然可控。
    ///
    /// # 参数
    ///
    /// - `other`：另一个文件的导入结果，按值传入并转移其几何所有权。
    pub fn merge(&mut self, other: LoadedShapes) {
        self.shapes.points.extend(other.shapes.points);
        self.shapes.polylines.extend(other.shapes.polylines);
        self.shapes.polygons.extend(other.shapes.polygons);
        self.shapes.sectors.extend(other.shapes.sectors);
        self.skipped += other.skipped;
        self.holes += other.holes;
        self.capped += other.capped;
        self.warnings.extend(other.warnings);
        self.elapsed_ms += other.elapsed_ms;
        if !other.source.is_empty() {
            // 只有两边都有来源名时才插入分隔符，避免出现前导 ", "。
            if !self.source.is_empty() {
                self.source.push_str(", ");
            }
            self.source.push_str(&other.source);
        }
    }

    /// 启动日志与 README 用的一行式摘要。
    ///
    /// 形如 `12 shapes (10 points / 1 lines / 1 polygons), 0 skipped, ...`；
    /// 其中的计数顺序与 [`DemoShapes::counts`] 的返回顺序一致。扇区数量
    /// 不计入括号内，但计入开头的图形总数。
    pub fn summary(&self) -> String {
        let counts = self.shapes.counts();
        format!(
            "{} shapes ({} points / {} lines / {} polygons), {} skipped, {} holes dropped, {} capped, {:.1} ms",
            self.feature_count(),
            counts[0],
            counts[1],
            counts[2],
            self.skipped,
            self.holes,
            self.capped,
            self.elapsed_ms
        )
    }
}

/// 按扩展名选择加载器导入矢量文件。
///
/// 扩展名匹配不区分大小写；`.shp` 走 Shapefile 加载器，`.geojson`/`.json`
/// 走 GeoJSON 加载器，其余一律返回 [`DataError::Unsupported`]。这里不做文件
/// 是否存在的前置检查（各加载器自行处理）。
///
/// # 参数
///
/// - `path`：待导入文件的路径；只读取其扩展名做分派。
///
/// # 返回
///
/// 成功时返回该文件的 [`LoadedShapes`]；失败时返回文件级 [`DataError`]，
/// 内部几何问题不会在这里冒泡。
///
/// # 不变量
///
/// 无扩展名（或扩展名非 UTF-8）视为空串，因此必定走 `Unsupported` 分支，
/// 不会被误当作 GeoJSON 解析。
pub fn load_file(path: &Path) -> Result<LoadedShapes, DataError> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "shp" => load_shapefile(path),
        "geojson" | "json" => load_geojson(path),
        other => Err(DataError::Unsupported {
            path: path.display().to_string(),
            extension: other.to_string(),
        }),
    }
}

/// 读取并解析一个 GeoJSON 文件。
///
/// 文件内容一次性读入内存再交给 [`load_geojson_str`]；读失败映射为
/// [`DataError::Io`]，语法错误映射为 [`DataError::GeoJson`]。
///
/// # 参数
///
/// - `path`：GeoJSON 文件路径，必须存在且为 UTF-8 文本。
///
/// # 返回
///
/// 成功时返回 [`LoadedShapes`]；文件不可读时返回 [`DataError::Io`]，
/// 内容不是合法 GeoJSON 时返回 [`DataError::GeoJson`]。
pub fn load_geojson(path: &Path) -> Result<LoadedShapes, DataError> {
    let text = std::fs::read_to_string(path).map_err(|error| DataError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    load_geojson_str(&text, &path.display().to_string())
}

/// 从内存中的文本解析 GeoJSON（单元测试直接使用该入口）。
///
/// - `text`：完整的 GeoJSON 文档；
/// - `source`：写入 `LoadedShapes::source` 与警告前缀的来源名。
///
/// 顶层可以是 FeatureCollection、单个 Feature 或裸 Geometry。没有几何的
/// Feature 计为一次跳过，不影响其余要素。返回值中的 `elapsed_ms` 只统计
/// 解析与几何构建的时间（不含文件读取）。
///
/// # 返回
///
/// 解析成功即返回 [`LoadedShapes`]（即使所有几何都被跳过）；文本不是合法
/// GeoJSON 时返回 [`DataError::GeoJson`]。
///
/// # 不变量
///
/// 返回值的 `feature_count()` 不会超过 [`MAX_FEATURES`]。
pub fn load_geojson_str(text: &str, source: &str) -> Result<LoadedShapes, DataError> {
    let started = Instant::now();
    let geojson: GeoJson = text
        .parse()
        .map_err(|error: geojson::Error| DataError::GeoJson {
            path: source.to_string(),
            message: error.to_string(),
        })?;
    let mut builder = Builder::new(source);
    // 三种顶层形态最终都归一到 `import_geometry`，保持计数与样式行为一致。
    match geojson {
        GeoJson::FeatureCollection(collection) => {
            for feature in collection.features {
                match feature.geometry {
                    Some(geometry) => builder.import_geometry(&geometry.value),
                    None => builder.skip("feature without a geometry".to_string()),
                }
            }
        }
        GeoJson::Feature(feature) => match feature.geometry {
            Some(geometry) => builder.import_geometry(&geometry.value),
            None => builder.skip("feature without a geometry".to_string()),
        },
        GeoJson::Geometry(geometry) => builder.import_geometry(&geometry.value),
    }
    Ok(builder.finish(started))
}

/// 读取并解析一个 ESRI Shapefile（`.shp`）。
///
/// 文件不存在时立即返回 [`DataError::Io`]；否则先用 [`Builder::check_projection`]
/// 检查同名 `.prj`（只产生警告），再逐记录导入。单条记录读取失败只计一次
/// 跳过，继续读下一条。返回值的 `elapsed_ms` 覆盖读取与几何构建。
///
/// # 参数
///
/// - `path`：`.shp` 文件路径；同目录同名的 `.prj` 会被顺带探测。
///
/// # 返回
///
/// 成功时返回 [`LoadedShapes`]；路径不是文件时返回 [`DataError::Io`]，
/// 头部读取失败时返回 [`DataError::Shapefile`]。
///
/// # 不变量
///
/// 即使中途出现坏记录，迭代也会走完全部记录，因此 `capped` 与 `skipped`
/// 计数是完整的。
pub fn load_shapefile(path: &Path) -> Result<LoadedShapes, DataError> {
    if !path.is_file() {
        return Err(DataError::Io {
            path: path.display().to_string(),
            message: "file does not exist".to_string(),
        });
    }
    let started = Instant::now();
    let mut reader =
        shapefile::ShapeReader::from_path(path).map_err(|error| DataError::Shapefile {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
    let mut builder = Builder::new(path.display().to_string());
    builder.check_projection(path);
    for shape in reader.iter_shapes() {
        // 容量检查放在导入之前：达到上限后仍要消费剩余记录并计数，
        // 这样 `capped` 才是真实被丢弃的条数。
        if builder.at_capacity() {
            builder.capped += 1;
            continue;
        }
        match shape {
            Ok(shape) => builder.import_shape(shape),
            Err(error) => builder.skip(format!("unreadable record: {error}")),
        }
    }
    Ok(builder.finish(started))
}

/// 两个加载器共用的坐标校验与经度归一。
///
/// 纬度必须落在 `[-90, 90]`（地理纬度没有环绕语义，超出即视为非法）；经度
/// 通过 `rem_euclid` 折回 `[-180, 180)`，因此 `190` 会变成 `-170`。
/// 任一坐标不是有限数时返回 `None`，由调用方计入跳过。
///
/// # 参数
///
/// - `lon`：经度，允许超出 ±180（会被环绕）；
/// - `lat`：纬度，必须落在 `[-90, 90]`。
///
/// # 返回
///
/// 合法时返回归一化后的 `[lon, lat]`，否则返回 `None`。
fn valid_lonlat(lon: f64, lat: f64) -> Option<[f64; 2]> {
    if !lon.is_finite() || !lat.is_finite() {
        return None;
    }
    if !(-90.0..=90.0).contains(&lat) {
        return None;
    }
    // `rem_euclid` 保证结果非负，再平移半圈实现以 -180 为起点的环绕。
    let wrapped = (lon + 180.0).rem_euclid(360.0) - 180.0;
    // 浮点误差可能让结果正好等于 180，此时折回 -180 以保持左闭右开区间。
    let lon = if wrapped >= 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    };
    Some([lon, lat])
}

/// 校验一条路径上的所有坐标；只要有一个非法就整体返回 `None`。
///
/// 折线与环都要求“整条有效”，因此这里采用全有或全无的语义，避免绘制出
/// 坐标被截断的残缺几何。
///
/// # 参数
///
/// - `coords`：原始 `[lon, lat]` 序列，可能含非法值。
///
/// # 返回
///
/// 全部合法时返回归一化后的新向量，否则返回 `None`。
fn path_coords(coords: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    let mut path = Vec::with_capacity(coords.len());
    for coord in coords {
        path.push(valid_lonlat(coord[0], coord[1])?);
    }
    Some(path)
}

/// 把 GeoJSON 坐标序列规整成可三角化的环。
///
/// 先做逐点校验，再丢掉 GeoJSON 约定中与首点重复的闭合点（因此轮廓只会
/// 闭合一次）；不足 3 个点、或所有点重合（退化）的环返回 `None`，由调用方
/// 计入跳过。
///
/// # 参数
///
/// - `coords`：环的坐标序列，可能带与首点重复的闭合点。
///
/// # 返回
///
/// 可三角化的环（≥3 个互不相同的顶点），否则 `None`。
fn ring_of(coords: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    let mut ring = path_coords(coords)?;
    if ring.len() >= 2 && ring[0] == ring[ring.len() - 1] {
        ring.pop();
    }
    if ring.len() < 3 {
        return None;
    }
    // 全部点相同意味着面积为 0，无法生成有效轮廓。
    let first = ring[0];
    if ring.iter().all(|point| *point == first) {
        return None;
    }
    Some(ring)
}

/// 按索引取调色板颜色（对调色板长度取模，索引可无限增长）。
fn palette_color(index: usize) -> [f32; 4] {
    PALETTE[index % PALETTE.len()]
}

// ---------------------------------------------------------------------------
// 导入累加器：所有几何都先进入 Builder，最后一次性转成 LoadedShapes。
// ---------------------------------------------------------------------------

/// 导入过程的临时累加器。
///
/// 与 [`LoadedShapes`] 的区别是它额外维护 `next_style`（下一个要素使用的
/// 调色板下标）；`finish` 时才把耗时等运行期信息折算进去。
struct Builder {
    /// 正在累积的图形集合。
    shapes: DemoShapes,
    /// 已跳过的几何计数。
    skipped: usize,
    /// 已丢弃的内部环计数。
    holes: usize,
    /// 因超出 [`MAX_FEATURES`] 而丢弃的几何计数。
    capped: usize,
    /// 已产生的警告（最多保留 32 条）。
    warnings: Vec<String>,
    /// 下一个要素使用的调色板下标，保证同一要素的各子几何颜色一致。
    next_style: usize,
    /// 来源名，用于警告前缀与最终的 `source`。
    source: String,
}

impl Builder {
    /// 创建一个空累加器；`source` 会写进每条警告的前缀。
    ///
    /// # 参数
    ///
    /// - `source`：来源名（文件路径或内联名称），任意可转成 `String` 的类型。
    ///
    /// # 返回
    ///
    /// 计数器全为 0、调色板下标为 0 的空 Builder。
    fn new(source: impl Into<String>) -> Self {
        Self {
            shapes: DemoShapes::empty(),
            skipped: 0,
            holes: 0,
            capped: 0,
            warnings: Vec::new(),
            next_style: 0,
            source: source.into(),
        }
    }

    /// 当前已导入的图形总数，用于上限判断。
    ///
    /// 每次调用都会重新求和，因此不要在热循环里高频调用；这里的数据量级
    /// （≤ [`MAX_FEATURES`]）使得重复求和可以接受。
    fn feature_count(&self) -> usize {
        self.shapes.counts().iter().sum()
    }

    /// 是否已经达到 [`MAX_FEATURES`] 上限。
    ///
    /// 用 `>=` 而不是 `==`：合并且未重新检查时计数可能已越界，这里保守地
    /// 视为“已满”，避免继续追加。
    fn at_capacity(&self) -> bool {
        self.feature_count() >= MAX_FEATURES
    }

    /// 结束导入，把累加器转换为对外的 [`LoadedShapes`]。
    ///
    /// `started` 是调用方在开始读取文件时记录的起点，这里只做一次差值换算，
    /// 因此返回的 `elapsed_ms` 已包含解析之外的 I/O 时间。
    ///
    /// # 参数
    ///
    /// - `started`：导入开始时刻，用于计算总耗时。
    ///
    /// # 返回
    ///
    /// 拥有所有累积数据与计数的 [`LoadedShapes`]。
    fn finish(self, started: Instant) -> LoadedShapes {
        LoadedShapes {
            shapes: self.shapes,
            skipped: self.skipped,
            holes: self.holes,
            capped: self.capped,
            warnings: self.warnings,
            source: self.source,
            elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
        }
    }

    /// 记录一次“几何被跳过”，并最多保留 32 条带来源前缀的警告。
    ///
    /// 计数永远递增，但警告会被截断，避免坏文件把启动日志刷爆。
    ///
    /// # 参数
    ///
    /// - `reason`：跳过原因，会追加在来源名之后。
    ///
    /// # 不变量
    ///
    /// `skipped` 单调递增，`warnings.len()` 永不超过 32。
    fn skip(&mut self, reason: impl Into<String>) {
        self.skipped += 1;
        let reason = reason.into();
        if self.warnings.len() < 32 {
            self.warnings.push(format!("{}: {reason}", self.source));
        }
    }

    /// 取下一个要素颜色并推进调色板下标。
    ///
    /// 同一要素的多个子几何应在同一次 `color()` 调用后共享返回值，这样
    /// MultiPolygon 的各面颜色一致。
    fn color(&mut self) -> [f32; 4] {
        let color = palette_color(self.next_style);
        self.next_style += 1;
        color
    }

    /// 追加一个点标记（大小固定为 [`POINT_SIZE_PX`]）。
    ///
    /// 坐标必须已经过 [`valid_lonlat`] 校验，本函数不再重复检查。
    fn push_point(&mut self, lon: f64, lat: f64, color: [f32; 4]) {
        self.shapes.points.push(GeoPoint {
            lon,
            lat,
            size_px: POINT_SIZE_PX,
            color,
        });
    }

    /// 追加一条折线（线宽固定为 [`LINE_WIDTH_PX`]）。
    ///
    /// 调用方需保证 `points` 至少含两个点，否则该折线不可见。
    fn push_line(&mut self, points: Vec<[f64; 2]>, color: [f32; 4]) {
        self.shapes.polylines.push(GeoPolyline {
            points,
            width_px: LINE_WIDTH_PX,
            color,
        });
    }

    /// 追加一个多边形：填充与描边取同一 RGB，但使用不同的透明度。
    ///
    /// 填充半透明（[`POLYGON_FILL_ALPHA`]）让底图与相邻面仍可见，描边接近
    /// 不透明（[`POLYGON_STROKE_ALPHA`]）以勾勒边界。
    fn push_polygon(&mut self, ring: Vec<[f64; 2]>, color: [f32; 4]) {
        // 填充与描边复用同一 RGB，仅透明度不同。
        self.shapes.polygons.push(GeoPolygon {
            ring,
            fill: [color[0], color[1], color[2], POLYGON_FILL_ALPHA],
            stroke: [color[0], color[1], color[2], POLYGON_STROKE_ALPHA],
            width_px: POLYGON_STROKE_PX,
        });
    }

    /// `.prj` 处理策略：只警告，绝不重投影。
    ///
    /// 读取同名 `.prj` 文本，若其中不含 WGS84/EPSG:4326 的特征串就记录警告；
    /// 读不到 `.prj` 时同样警告“假定 WGS84”。该函数不改变任何坐标。
    ///
    /// # 不变量
    ///
    /// 无论 `.prj` 内容如何，坐标都不会被修改——这里只做诊断。
    fn check_projection(&mut self, path: &Path) {
        let prj = path.with_extension("prj");
        match std::fs::read_to_string(&prj) {
            Ok(text) => {
                // 大小写不敏感地查找常见的 WGS84 标识；命中任意一个即视为
                // 地理坐标，不做警告。
                if !text.to_ascii_uppercase().contains("WGS_1984")
                    && !text.to_ascii_uppercase().contains("WGS84")
                    && !text.contains("EPSG:4326")
                    && !text.contains("4326")
                {
                    self.warnings.push(format!(
                        "{}: projection does not look like WGS84 ({}); \
                         coordinates are used as-is and are NOT reprojected",
                        path.display(),
                        prj.display()
                    ));
                }
            }
            Err(_) => self.warnings.push(format!(
                "{}: no .prj alongside the .shp; assuming WGS84, no reprojection",
                path.display()
            )),
        }
    }

    /// 导入一个 GeoJSON 几何值（含各类 Multi 与递归的 GeometryCollection）。
    ///
    /// 同一个要素的所有子几何共用一种颜色（进入时取一次 `color`）。每次
    /// 追加前都检查容量：达到上限后剩余子几何计入 `capped` 并提前返回，
    /// 不再生成部分几何。
    ///
    /// # 参数
    ///
    /// - `value`：`geojson` crate 的几何值，坐标系假定为 WGS84。
    ///
    /// # 不变量
    ///
    /// 本函数返回后 `feature_count() <= MAX_FEATURES` 仍然成立。
    fn import_geometry(&mut self, value: &Value) {
        if self.at_capacity() {
            self.capped += 1;
            return;
        }
        let color = self.color();
        match value {
            // 单点：直接校验后追加一个标记。
            Value::Point(coord) => self.import_coord(coord, color),
            // 多点：逐个追加，中途达到上限则停止并把剩余部分计为超限。
            Value::MultiPoint(coords) => {
                if coords.is_empty() {
                    self.skip("empty MultiPoint".to_string());
                    return;
                }
                for coord in coords {
                    if self.at_capacity() {
                        self.capped += 1;
                        return;
                    }
                    self.import_coord(coord, color);
                }
            }
            // 单条折线：整条校验通过后才追加。
            Value::LineString(coords) => self.import_path(coords, color),
            Value::MultiLineString(lines) => {
                if lines.is_empty() {
                    self.skip("empty MultiLineString".to_string());
                    return;
                }
                // 每条子线独立成一条折线，但仍共用本要素的颜色。
                for line in lines {
                    if self.at_capacity() {
                        self.capped += 1;
                        return;
                    }
                    self.import_path(line, color);
                }
            }
            // 多边形：首环是外环，其余环只计为洞。
            Value::Polygon(rings) => self.import_rings(rings, color),
            Value::MultiPolygon(polygons) => {
                if polygons.is_empty() {
                    self.skip("empty MultiPolygon".to_string());
                    return;
                }
                for rings in polygons {
                    if self.at_capacity() {
                        self.capped += 1;
                        return;
                    }
                    self.import_rings(rings, color);
                }
            }
            Value::GeometryCollection(geometries) => {
                if geometries.is_empty() {
                    self.skip("empty GeometryCollection".to_string());
                    return;
                }
                // 递归导入，颜色与容量逻辑由内层 `import_geometry` 重新决定。
                for geometry in geometries {
                    self.import_geometry(&geometry.value);
                }
            }
        }
    }

    /// 导入一个 GeoJSON 坐标数组作为点。
    ///
    /// 少于两个分量（连经纬度都不完整）或坐标非法时计一次跳过。
    /// 坐标数组允许带高程等额外分量，多余分量被忽略。
    fn import_coord(&mut self, coord: &[f64], color: [f32; 4]) {
        if coord.len() < 2 {
            self.skip("coordinate with fewer than two ordinates".to_string());
            return;
        }
        match valid_lonlat(coord[0], coord[1]) {
            Some([lon, lat]) => self.push_point(lon, lat, color),
            None => self.skip(format!("invalid coordinate {coord:?}")),
        }
    }

    /// 导入一个 GeoJSON 坐标序列作为折线。
    ///
    /// 要求至少两个位置；任一位置非法则整条线跳过（不做截断），以免出现
    /// 与实际地物不符的残缺线。等高线、边界线等常用几何都走这里。
    fn import_path(&mut self, coords: &[Vec<f64>], color: [f32; 4]) {
        if coords.len() < 2 {
            self.skip("line with fewer than two positions".to_string());
            return;
        }
        let mut path = Vec::with_capacity(coords.len());
        for coord in coords {
            if coord.len() < 2 {
                self.skip("position with fewer than two ordinates".to_string());
                return;
            }
            match valid_lonlat(coord[0], coord[1]) {
                Some(point) => path.push(point),
                None => {
                    self.skip(format!("invalid position {coord:?}"));
                    return;
                }
            }
        }
        self.push_line(path, color);
    }

    /// 导入一个 GeoJSON 多边形（首环为外环，其余为洞）。
    ///
    /// plot 场景只渲染外环，因此洞只累加计数（`holes`）不参与绘制；外环
    /// 非法时整个多边形计一次跳过。
    ///
    /// # 参数
    ///
    /// - `rings`：GeoJSON 的环数组，`rings[0]` 为外环，其余为洞。
    fn import_rings(&mut self, rings: &[Vec<Vec<f64>>], color: [f32; 4]) {
        if rings.is_empty() {
            self.skip("polygon without rings".to_string());
            return;
        }
        let Some(outer) = self.geojson_ring(&rings[0]) else {
            self.skip("polygon with an invalid outer ring".to_string());
            return;
        };
        // 其余环全部视为洞：只计数，不渲染。
        self.holes += rings.len() - 1;
        self.push_polygon(outer, color);
    }

    /// 把 GeoJSON 的 `[[lon, lat], ...]` 转成规整后的环；非法时返回 `None`。
    ///
    /// 逐点校验后交给 [`ring_of`] 处理闭合重复点与退化判定。
    ///
    /// # 返回
    ///
    /// 可参与三角化的顶点序列；任一坐标非法或环退化时为 `None`。
    fn geojson_ring(&mut self, coords: &[Vec<f64>]) -> Option<Vec<[f64; 2]>> {
        let mut ring = Vec::with_capacity(coords.len());
        for coord in coords {
            if coord.len() < 2 {
                return None;
            }
            ring.push(valid_lonlat(coord[0], coord[1])?);
        }
        ring_of(&ring)
    }

    /// 按 Shapefile 几何类型分派导入。
    ///
    /// M/Z 变体只取 `x`/`y`（高程与度量被忽略）；Multipatch 不受支持，按
    /// 跳过处理。
    ///
    /// # 参数
    ///
    /// - `shape`：从 `.shp` 记录解析出的几何，所有权转移给本函数。
    fn import_shape(&mut self, shape: Shape) {
        match shape {
            // 空记录只是占位，不产生图形。
            Shape::NullShape => self.skip("null shape record".to_string()),
            // 三种点变体都只取平面坐标（M/Z 分量忽略）。
            Shape::Point(point) => self.import_xy(point.x, point.y),
            Shape::PointM(point) => self.import_xy(point.x, point.y),
            Shape::PointZ(point) => self.import_xy(point.x, point.y),
            // 多点记录共用一种颜色，逐点追加。
            Shape::Multipoint(multipoint) => self.import_xy_slice(multipoint.points()),
            Shape::MultipointM(multipoint) => self.import_xy_slice(multipoint.points()),
            Shape::MultipointZ(multipoint) => self.import_xy_slice(multipoint.points()),
            // 折线的每个 part 各自成为一条独立折线。
            Shape::Polyline(polyline) => self.import_parts(polyline.parts()),
            Shape::PolylineM(polyline) => self.import_parts(polyline.parts()),
            Shape::PolylineZ(polyline) => self.import_parts(polyline.parts()),
            // 多边形的外环渲染、内环只计数。
            Shape::Polygon(polygon) => self.import_shape_rings(polygon.rings()),
            Shape::PolygonM(polygon) => self.import_shape_rings(polygon.rings()),
            Shape::PolygonZ(polygon) => self.import_shape_rings(polygon.rings()),
            // Multipatch 是三维实体，当前二维渲染管线无法表达。
            Shape::Multipatch(_) => self.skip("Multipatch records are not supported".to_string()),
        }
    }

    /// 导入单个 Shapefile 点；坐标非法时计一次跳过。
    ///
    /// Shapefile 的 X/Y 字段约定就是经度/纬度，因此直接交给
    /// [`valid_lonlat`] 校验。
    fn import_xy(&mut self, x: f64, y: f64) {
        let color = self.color();
        match valid_lonlat(x, y) {
            Some([lon, lat]) => self.push_point(lon, lat, color),
            None => self.skip(format!("invalid coordinate ({x}, {y})")),
        }
    }

    /// 导入 Shapefile 多点记录；同一记录内所有点共用一个颜色。
    ///
    /// 每追加一个点前检查容量，超限即停止并计一次 `capped`。`P` 通过
    /// [`Xy`] 抽象，因此 Point/PointM/PointZ 都能复用这段逻辑。
    fn import_xy_slice<P: Xy>(&mut self, points: &[P]) {
        if points.is_empty() {
            self.skip("empty multipoint record".to_string());
            return;
        }
        let color = self.color();
        for point in points {
            if self.at_capacity() {
                self.capped += 1;
                return;
            }
            let (x, y) = point.xy();
            match valid_lonlat(x, y) {
                Some([lon, lat]) => self.push_point(lon, lat, color),
                None => self.skip(format!("invalid coordinate ({x}, {y})")),
            }
        }
    }

    /// 导入 Shapefile 折线的各个 part，每个 part 生成一条独立折线。
    ///
    /// 单个 part 内只要有一个坐标非法，该 part 整体跳过（继续处理后续
    /// part）；不足两个点的 part 同样跳过。一个记录的所有 part 共用颜色。
    fn import_parts<P: Xy>(&mut self, parts: &[Vec<P>]) {
        if parts.is_empty() {
            self.skip("polyline without parts".to_string());
            return;
        }
        let color = self.color();
        for part in parts {
            if self.at_capacity() {
                self.capped += 1;
                return;
            }
            let mut path = Vec::with_capacity(part.len());
            let mut valid = true;
            for point in part {
                let (x, y) = point.xy();
                match valid_lonlat(x, y) {
                    Some(position) => path.push(position),
                    None => {
                        self.skip(format!("invalid coordinate ({x}, {y})"));
                        valid = false;
                        break;
                    }
                }
            }
            if valid && path.len() >= 2 {
                self.push_line(path, color);
            } else if valid {
                // 全部坐标合法但点数不足以构成线段。
                self.skip("polyline part with fewer than two points".to_string());
            }
        }
    }

    /// 导入 Shapefile 多边形的环集合：外环渲染，内环只计数。
    ///
    /// 一个 Shapefile 多边形可能包含多个外环（每个外环代表一个独立面），
    /// 因此这里逐个外环生成多边形；`holes` 统计所有 `Inner` 环。若既没有
    /// 可用的外环也没有洞，按一次跳过处理。
    ///
    /// # 参数
    ///
    /// - `rings`：上游 crate 解析出的环，区分 `Outer` 与 `Inner`。
    ///
    /// # 不变量
    ///
    /// 每个 `Outer` 至多产生一个多边形；`Inner` 永远不产生几何。
    fn import_shape_rings<P: Xy>(&mut self, rings: &[PolygonRing<P>]) {
        if rings.is_empty() {
            self.skip("polygon without rings".to_string());
            return;
        }
        let color = self.color();
        let mut holes = 0;
        let mut imported = 0;
        for ring in rings {
            match ring {
                PolygonRing::Outer(points) => {
                    if self.at_capacity() {
                        self.capped += 1;
                        break;
                    }
                    let mut coords = Vec::with_capacity(points.len());
                    for point in points {
                        let (x, y) = point.xy();
                        match valid_lonlat(x, y) {
                            Some(position) => coords.push(position),
                            None => {
                                // 任一坐标非法即整环作废，丢弃已累积的分量。
                                coords.clear();
                                break;
                            }
                        }
                    }
                    match ring_of(&coords) {
                        Some(ring) => {
                            self.push_polygon(ring, color);
                            imported += 1;
                        }
                        None => self.skip("polygon part with an invalid outer ring".to_string()),
                    }
                }
                PolygonRing::Inner(_) => holes += 1,
            }
        }
        if imported == 0 && holes == 0 {
            self.skip("polygon without a usable outer ring".to_string());
        }
        self.holes += holes;
    }
}

// ---------------------------------------------------------------------------
// Shapefile 点类型的最小公共抽象。
// ---------------------------------------------------------------------------

/// Shapefile 的三种点类型（`Point`/`PointM`/`PointZ`）只共享 `x`/`y` 字段，
/// 上游 crate 没有为它们提供统一 trait，因此在这里补一个最小抽象。
///
/// 只暴露平面坐标，高程（Z）与度量（M）被有意忽略。
trait Xy {
    /// 返回该点的平面坐标 `(x, y)`，即经纬度顺序的 `(lon, lat)`。
    fn xy(&self) -> (f64, f64);
}

impl Xy for shapefile::Point {
    /// 取二维点的平面坐标。
    fn xy(&self) -> (f64, f64) {
        (self.x, self.y)
    }
}

impl Xy for shapefile::PointM {
    /// 取带度量点的平面坐标，忽略度量值。
    fn xy(&self) -> (f64, f64) {
        (self.x, self.y)
    }
}

impl Xy for shapefile::PointZ {
    /// 取带高程点的平面坐标，忽略高程值。
    fn xy(&self) -> (f64, f64) {
        (self.x, self.y)
    }
}

// ---------------------------------------------------------------------------
// 单元测试：覆盖两种格式的正常、退化与错误路径。
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// 创建一个测试专用的临时目录（带进程号与纳秒时间戳，避免并发冲突）。
    ///
    /// 目录已存在时会先递归删除，保证每个测试从干净状态开始。
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ew_gis_data_{}_{}_{}",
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

    /// 一个 FeatureCollection 覆盖所有 GeoJSON 几何种类，校验分类计数与样式。
    #[test]
    fn geojson_feature_collection_imports_every_geometry_kind() {
        let text = r##"{
          "type": "FeatureCollection",
          "features": [
            {"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[116.4,39.9]}},
            {"type":"Feature","properties":{},"geometry":{"type":"MultiPoint","coordinates":[[121.5,31.2],[113.3,23.1]]}},
            {"type":"Feature","properties":{},"geometry":{"type":"LineString","coordinates":[[116.0,39.0],[117.5,38.0],[119.0,37.5]]}},
            {"type":"Feature","properties":{},"geometry":{"type":"MultiLineString","coordinates":[[[100.0,20.0],[101.0,21.0]],[[102.0,22.0],[103.0,23.0]]]}},
            {"type":"Feature","properties":{},"geometry":{"type":"Polygon","coordinates":[[[110.0,25.0],[111.0,25.0],[111.5,26.0],[110.0,25.0]]]}},
            {"type":"Feature","properties":{},"geometry":{"type":"MultiPolygon","coordinates":[[[[120.0,30.0],[121.0,30.0],[121.0,31.0],[120.0,30.0]]],[[[122.0,32.0],[123.0,32.0],[123.0,33.0],[122.0,32.0]]]]}},
            {"type":"Feature","properties":{},"geometry":{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[108.0,18.0]},{"type":"LineString","coordinates":[[108.0,18.0],[109.0,19.0]]}]}}
          ]
        }"##;
        let loaded = load_geojson_str(text, "inline").expect("valid geojson");
        let counts = loaded.shapes.counts();
        // 点 + MultiPoint(2 个) + GeometryCollection 里的点。
        assert_eq!(counts[0], 4, "points {}", counts[0]);
        // LineString + MultiLineString 的 2 个 part + GeometryCollection 里的线。
        assert_eq!(counts[1], 4, "lines {}", counts[1]);
        // Polygon + MultiPolygon 的 2 个 part。
        assert_eq!(counts[2], 3, "polygons {}", counts[2]);
        assert_eq!(loaded.skipped, 0);
        assert_eq!(loaded.holes, 0);

        // 坐标保持原值，样式取自公共常量。
        assert!((loaded.shapes.points[0].lon - 116.4).abs() < 1e-9);
        assert!((loaded.shapes.points[0].lat - 39.9).abs() < 1e-9);
        assert_eq!(loaded.shapes.points[0].size_px, POINT_SIZE_PX);
        assert_eq!(loaded.shapes.polylines[0].points.len(), 3);
        assert_eq!(loaded.shapes.polylines[0].width_px, LINE_WIDTH_PX);
        // 三角形的闭合重复点被去掉，因此只剩 3 个顶点。
        assert_eq!(loaded.shapes.polygons[0].ring.len(), 3);
        assert_eq!(loaded.shapes.polygons[0].width_px, POLYGON_STROKE_PX);
        assert!(loaded.shapes.polygons[0].fill[3] < 1.0);
        assert!((loaded.shapes.polygons[0].stroke[3] - 0.95).abs() < 1e-6);
        assert_eq!(loaded.shapes.polygons[1].ring.len(), 3);
    }

    /// 裸 Geometry 与裸 Feature 两种顶层形态都应被接受。
    ///
    /// 这两种写法在手工整理的 GeoJSON 中很常见，且无需 FeatureCollection
    /// 包装，因此加载器必须直接支持。
    #[test]
    fn geojson_bare_geometry_and_feature_are_accepted() {
        let point = load_geojson_str(r#"{"type":"Point","coordinates":[10.0,20.0]}"#, "inline")
            .expect("bare geometry");
        assert_eq!(point.shapes.points.len(), 1);

        let feature = load_geojson_str(
            r#"{"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]}}"#,
            "inline",
        )
        .expect("bare feature");
        assert_eq!(feature.shapes.polylines.len(), 1);
        assert_eq!(feature.shapes.polylines[0].points.len(), 2);
    }

    /// 洞只计数不渲染：外环导入，两个内环计入 `holes`。
    #[test]
    fn geojson_holes_are_counted_but_not_rendered() {
        let text = r#"{
          "type":"Feature",
          "geometry":{"type":"Polygon","coordinates":[
            [[0.0,0.0],[4.0,0.0],[4.0,4.0],[0.0,4.0],[0.0,0.0]],
            [[1.0,1.0],[2.0,1.0],[2.0,2.0],[1.0,2.0],[1.0,1.0]],
            [[2.5,2.5],[3.0,2.5],[3.0,3.0],[2.5,2.5]]
          ]}
        }"#;
        let loaded = load_geojson_str(text, "inline").expect("polygon with holes");
        assert_eq!(loaded.shapes.polygons.len(), 1);
        // 闭合重复点被去掉，因此轮廓只闭合一次（4 个顶点）。
        assert_eq!(loaded.shapes.polygons[0].ring.len(), 4);
        assert_eq!(loaded.holes, 2);
        assert_eq!(loaded.skipped, 0);
    }

    /// 非法与空几何共 6 种，应全部计入跳过，剩余合法点仍然导入。
    #[test]
    fn geojson_invalid_and_empty_geometries_are_skipped() {
        let text = r##"{
          "type": "FeatureCollection",
          "features": [
            {"type":"Feature","properties":{},"geometry":null},
            {"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[10.0,999.0]}},
            {"type":"Feature","properties":{},"geometry":{"type":"LineString","coordinates":[[0.0,0.0]]}},
            {"type":"Feature","properties":{},"geometry":{"type":"Polygon","coordinates":[]}},
            {"type":"Feature","properties":{},"geometry":{"type":"MultiPoint","coordinates":[]}},
            {"type":"Feature","properties":{},"geometry":{"type":"GeometryCollection","geometries":[]}},
            {"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[100.0,0.0]}}
          ]
        }"##;
        let loaded = load_geojson_str(text, "inline").expect("valid json");
        assert_eq!(loaded.shapes.counts(), [1, 0, 0, 0]);
        assert_eq!(loaded.skipped, 6);
    }

    /// 超出 ±180 的经度应被折回到标准范围（190 -> -170）。
    ///
    /// 有些数据源用 0..360 表示经度，这里统一归一，避免渲染到地球背面。
    #[test]
    fn geojson_longitudes_are_wrapped() {
        let loaded = load_geojson_str(r#"{"type":"Point","coordinates":[190.0,10.0]}"#, "inline")
            .expect("valid geojson");
        assert!((loaded.shapes.points[0].lon + 170.0).abs() < 1e-9);
    }

    /// 语法错误的 GeoJSON 必须返回 `DataError::GeoJson` 而不是 panic。
    ///
    /// 错误信息应带上来源名，方便在多文件导入时定位是哪个文件坏了。
    #[test]
    fn geojson_broken_json_reports_an_error() {
        let error = load_geojson_str("{not json", "inline").expect_err("must fail");
        assert!(matches!(error, DataError::GeoJson { .. }), "{error:?}");
    }

    /// 缺失文件、空文件与不支持的扩展名都应返回错误且不 panic。
    ///
    /// 这条用例同时覆盖 `load_geojson`、`load_shapefile` 与 `load_file` 三个
    /// 入口，确保它们对坏输入的失败模式一致。
    #[test]
    fn missing_and_empty_paths_do_not_panic() {
        let dir = temp_dir("errors");
        let missing = dir.join("missing.geojson");
        assert!(load_geojson(&missing).is_err());
        assert!(load_shapefile(&missing).is_err());
        assert!(load_file(&missing).is_err());

        // 空内容：GeoJSON 解析失败、Shapefile 头部读取失败。
        let empty = dir.join("empty.geojson");
        std::fs::write(&empty, "").expect("write empty file");
        assert!(load_geojson(&empty).is_err());

        let empty_shp = dir.join("empty.shp");
        std::fs::write(&empty_shp, "").expect("write empty shapefile");
        assert!(load_shapefile(&empty_shp).is_err());

        // 扩展名分派：`.kml` 不在支持列表内。
        let unsupported = dir.join("data.kml");
        std::fs::write(&unsupported, "<kml/>").expect("write kml");
        assert!(matches!(
            load_file(&unsupported),
            Err(DataError::Unsupported { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 用现场写出的 shapefile 夹具验证点与折线的导入，以及缺失 `.prj` 的警告。
    ///
    /// 夹具在测试内写出而不是提交二进制文件，避免仓库里出现不可读的
    /// Shapefile 样本。
    #[test]
    fn shapefile_points_and_polylines_are_read_from_written_fixtures() {
        let dir = temp_dir("shapefile");
        let points_path = dir.join("points.shp");
        {
            // 作用域限定 writer，确保文件在读取前已关闭并刷盘。
            let mut writer = shapefile::ShapeWriter::from_path(&points_path).expect("shape writer");
            writer
                .write_shape(&shapefile::Point::new(116.4, 39.9))
                .expect("write point");
            writer
                .write_shape(&shapefile::Point::new(121.5, 31.2))
                .expect("write point");
        }
        let points = load_shapefile(&points_path).expect("read points");
        assert_eq!(points.shapes.points.len(), 2);
        assert!((points.shapes.points[0].lon - 116.4).abs() < 1e-9);
        assert!((points.shapes.points[0].lat - 39.9).abs() < 1e-9);

        let line_path = dir.join("lines.shp");
        {
            let mut writer = shapefile::ShapeWriter::from_path(&line_path).expect("shape writer");
            let polyline = shapefile::Polyline::with_parts(vec![vec![
                shapefile::Point::new(116.0, 39.0),
                shapefile::Point::new(118.0, 37.0),
                shapefile::Point::new(120.0, 35.5),
            ]]);
            writer.write_shape(&polyline).expect("write polyline");
        }
        let lines = load_shapefile(&line_path).expect("read polylines");
        assert_eq!(lines.shapes.polylines.len(), 1);
        assert_eq!(lines.shapes.polylines[0].points.len(), 3);
        assert_eq!(lines.shapes.polylines[0].width_px, LINE_WIDTH_PX);
        assert!((lines.shapes.polylines[0].points[2][0] - 120.0).abs() < 1e-9);
        // 夹具旁边没有 .prj：加载器应记录“假定 WGS84”的警告。
        assert!(
            lines
                .warnings
                .iter()
                .any(|warning| warning.contains("assuming WGS84")),
            "{:?}",
            lines.warnings
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Shapefile 多边形：外环导入为多边形，内环只计数。
    ///
    /// 同时验证闭合重复点被去掉：写出的外环有 5 个点，导入后只剩 4 个。
    #[test]
    fn shapefile_polygon_outer_ring_is_imported_and_holes_counted() {
        let dir = temp_dir("shapefile_polygon");
        let path = dir.join("polygon.shp");
        {
            let mut writer = shapefile::ShapeWriter::from_path(&path).expect("shape writer");
            let outer = shapefile::PolygonRing::Outer(vec![
                shapefile::Point::new(110.0, 25.0),
                shapefile::Point::new(112.0, 25.0),
                shapefile::Point::new(112.0, 27.0),
                shapefile::Point::new(110.0, 27.0),
                shapefile::Point::new(110.0, 25.0),
            ]);
            let inner = shapefile::PolygonRing::Inner(vec![
                shapefile::Point::new(110.5, 25.5),
                shapefile::Point::new(111.0, 25.5),
                shapefile::Point::new(111.0, 26.0),
                shapefile::Point::new(110.5, 25.5),
            ]);
            writer
                .write_shape(&shapefile::Polygon::with_rings(vec![outer, inner]))
                .expect("write polygon");
        }
        let loaded = load_shapefile(&path).expect("read polygon");
        assert_eq!(loaded.shapes.polygons.len(), 1);
        assert_eq!(loaded.holes, 1);
        assert_eq!(loaded.shapes.polygons[0].ring.len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 非 WGS84 的 `.prj` 只应产生警告，坐标原样保留（不做重投影）。
    ///
    /// 这是有意的设计取舍：重投影需要完整投影库，当前用“警告 + 原样绘制”
    /// 换取零依赖，并把判断权交给使用者。
    #[test]
    fn shapefile_non_wgs84_projection_is_reported_not_applied() {
        let dir = temp_dir("shapefile_prj");
        let path = dir.join("projected.shp");
        {
            let mut writer = shapefile::ShapeWriter::from_path(&path).expect("shape writer");
            writer
                .write_shape(&shapefile::Point::new(40.5, 30.5))
                .expect("write point");
        }
        std::fs::write(
            path.with_extension("prj"),
            "PROJCS[\"NAD83 / UTM zone 10N\",GEOGCS[\"NAD83\",\
             DATUM[\"North_American_Datum_1983\",SPHEROID[\"GRS 1980\",6378137,298.257222101]],\
             PRIMEM[\"Greenwich\",0],UNIT[\"metre\",1]]",
        )
        .expect("write prj");
        let loaded = load_shapefile(&path).expect("read projected shapefile");
        // 坐标原样使用（未做重投影）。
        assert_eq!(loaded.shapes.points.len(), 1);
        assert!((loaded.shapes.points[0].lon - 40.5).abs() < 1e-9);
        assert!((loaded.shapes.points[0].lat - 30.5).abs() < 1e-9);
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| warning.contains("NOT reprojected")),
            "{:?}",
            loaded.warnings
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `merge` 应合并坐标、累加计数并拼接来源名。
    ///
    /// 合并后的摘要仍需反映总和，因此顺带断言 `summary` 的文本内容。
    #[test]
    fn loaded_shapes_merge_counts_and_coordinates() {
        let a = load_geojson_str(
            r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[1.0,2.0]}}]}"#,
            "a",
        )
        .expect("first");
        let b = load_geojson_str(
            r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"LineString","coordinates":[[3.0,4.0],[5.0,6.0]]}}]}"#,
            "b",
        )
        .expect("second");
        let mut merged = a;
        merged.merge(b);
        assert_eq!(merged.feature_count(), 2);
        assert_eq!(merged.shapes.counts(), [1, 1, 0, 0]);
        assert!(merged.source.contains("a") && merged.source.contains("b"));
        assert!(merged.summary().contains("1 points"));
    }

    /// 调色板索引应按长度循环，且各颜色互不相同。
    #[test]
    fn palette_cycles_through_the_shared_colours() {
        assert_eq!(palette_color(0), PALETTE[0]);
        assert_eq!(palette_color(PALETTE.len()), PALETTE[0]);
        assert_ne!(PALETTE[0], PALETTE[1]);
    }

    /// 验收规模（1 万点 / 1 千线 / 500 多边形）应在上限内且足够快。
    #[test]
    fn large_import_stays_under_the_cap_and_is_fast() {
        // 构造 10k 点、1k 线、500 个小多边形的合成数据集。
        let mut text = String::from(r#"{"type":"FeatureCollection","features":["#);
        for index in 0..10_000 {
            if index > 0 {
                text.push(',');
            }
            // 用取模把点铺成 100x100 的网格。
            let lon = 100.0 + (index % 100) as f64 * 0.1;
            let lat = 20.0 + (index / 100) as f64 * 0.1;
            text.push_str(&format!(
                r#"{{"type":"Feature","geometry":{{"type":"Point","coordinates":[{lon},{lat}]}}}}"#
            ));
        }
        for index in 0..1_000 {
            let lat = 20.0 + index as f64 * 0.01;
            text.push_str(&format!(
                r#",{{"type":"Feature","geometry":{{"type":"LineString","coordinates":[[100.0,{lat}],[101.0,{lat}]]}}}}"#
            ));
        }
        for index in 0..500 {
            let lon = 105.0 + index as f64 * 0.01;
            let next = lon + 0.005;
            text.push_str(&format!(
                r#",{{"type":"Feature","geometry":{{"type":"Polygon","coordinates":[[[{lon},22.0],[{next},22.0],[{next},23.0],[{lon},22.0]]]}}}}"#
            ));
        }
        text.push_str("]}");
        let started = std::time::Instant::now();
        let loaded = load_geojson_str(&text, "synthetic").expect("large geojson");
        let elapsed = started.elapsed();
        assert_eq!(loaded.shapes.counts(), [10_000, 1_000, 500, 0]);
        assert!(loaded.feature_count() <= MAX_FEATURES);
        assert_eq!(loaded.capped, 0);
        // 宽松的性能上界，仅用于防止出现数量级退化。
        assert!(
            elapsed.as_secs_f64() < 5.0,
            "10k/1k/500 import took {elapsed:?}"
        );
    }
}
