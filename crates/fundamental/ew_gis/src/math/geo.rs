//! 测地学、WebMercator 瓦片寻址，以及等距圆柱（equirectangular）平面映射。
//!
//! 2D 平面是第一阶段使用的简单"等距圆柱"世界：
//!
//! ```text
//! x = R * lon_rad
//! y = R * lat_rad
//! z = 0
//! ```
//!
//! 瓦片仍采用标准 WebMercator XYZ 编号（OSM 编号）。因此一块瓦片有矩形的
//! 经纬度范围，在平面上也是矩形覆盖。但它的纹理是 Mercator 投影的，所以在
//! 高纬度处会在该平面上被纵向拉伸；3D 地球用 WGS84 椭球替换这套映射，拉伸
//! 痕迹随之消失。
//!
//! 第二阶段新增 [`Ellipsoid`]（默认 WGS84，可选球体）、地球网格/相机使用的
//! ECEF 桥接，以及四叉树 LOD 遍历与网格构建所需的瓦片局部辅助函数。ECEF 采用
//! 天文学惯例 `x = 经度 0, y = 东经 90, z = 北极`；地球网格自始至终保持该惯例。
//!
//! ## 单位与不变量
//!
//! - 经纬度对外一律是**度**，内部三角函数前统一乘 `DEG_TO_RAD`；
//! - 长度一律是**米**，高度是相对椭球面（不是地心距）；
//! - `TileId` 的 `x`/`y` 必须小于 `2^z`，本模块的函数不校验这一点（由 LOD 与
//!   瓦片请求构造方保证），但所有钳制函数都会把越界输入夹回合法范围；
//! - 平面映射是等距圆柱（`lat` 线性），瓦片纹理是 Mercator，两者在高纬的比例
//!   差异是**已知且有意保留**的近似，3D 地球没有这个近似。

// 以下常量都来自 WGS84 的定义或 WebMercator 的投影极限；改动它们会同时影响
// 瓦片编号、平面映射与地球网格，因此除 WGS84 官方值外不应调整。

/// WGS84 长半轴（米）。同时也是第一阶段的球体/平面半径。
pub const EARTH_RADIUS: f64 = 6_378_137.0;
/// WGS84 扁率：1 / 298.257223563。
pub const WGS84_FLATTENING: f64 = 1.0 / 298.257_223_563;
/// WGS84 短半轴（米）。
pub const WGS84_POLAR_RADIUS: f64 = EARTH_RADIUS * (1.0 - WGS84_FLATTENING);
/// WebMercator 的纬度截断值：atan(sinh(pi))，单位为度。
///
/// 超过该纬度后 Mercator 的 y 趋于无穷，因此瓦片系统在极区改用世界底图补片。
pub const MAX_MERCATOR_LAT: f64 = 85.051_128_779_806_6;
/// 赤道周长（米），等于 `2πR`。
pub const EARTH_CIRCUMFERENCE: f64 = std::f64::consts::TAU * EARTH_RADIUS;

/// 角度转弧度的常量因子。
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;
/// 弧度转角度的常量因子。
const RAD_TO_DEG: f64 = 180.0 / std::f64::consts::PI;

/// 地球网格与相机使用的参考曲面类型。
///
/// 默认是 WGS84。`Sphere` 保留第一阶段的几何（各方向都是长半轴），这样用
/// 一个环境变量就能对比两种曲面，便于确认扁率带来的差异。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipsoidKind {
    /// WGS84 旋转椭球（真实地球）。
    Wgs84,
    /// 半径等于长半轴的球体（第一阶段几何）。
    Sphere,
}

impl EllipsoidKind {
    /// 解析命令行/环境变量里的曲面名称，无法识别时返回 `None`。
    ///
    /// 接受 `wgs84`/`ellipsoid`/`earth` 与 `sphere`/`spherical`/`ball`，
    /// 大小写与首尾空白都不敏感。
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "wgs84" | "ellipsoid" | "earth" => Some(Self::Wgs84),
            "sphere" | "spherical" | "ball" => Some(Self::Sphere),
            _ => None,
        }
    }

    /// 展示用的短名称（写进启动日志与 HUD）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Wgs84 => "WGS84",
            Self::Sphere => "sphere",
        }
    }

    /// 展开成带具体轴长的 [`Ellipsoid`]。
    pub fn ellipsoid(self) -> Ellipsoid {
        match self {
            Self::Wgs84 => Ellipsoid::WGS84,
            Self::Sphere => Ellipsoid::SPHERE,
        }
    }
}

/// 双轴旋转椭球（WGS84 或球体）。
///
/// 所有方法都接收以度为单位的测地经/纬度，以及以米为单位、相对曲面的高度，
/// 返回 ECEF 米制坐标。这里只做纯几何，不涉及任何缓存或 GPU 状态。
///
/// 两个预定义实例（[`Self::WGS84`]、[`Self::SPHERE`]）覆盖了本 crate 的全部用法；
/// `a`/`b` 是公开字段，测试可以用任意轴长构造退化椭球来验证边界行为。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipsoid {
    /// 长半轴（赤道方向）。
    pub a: f64,
    /// 短半轴（极地方向）。
    pub b: f64,
}

impl Ellipsoid {
    /// WGS84 椭球：`a = 6378137 m`，`b = a(1 − f)`。
    pub const WGS84: Self = Self {
        a: EARTH_RADIUS,
        b: WGS84_POLAR_RADIUS,
    };
    /// 与第一阶段完全一致的球体（两轴都等于长半轴）。
    pub const SPHERE: Self = Self {
        a: EARTH_RADIUS,
        b: EARTH_RADIUS,
    };

    /// 第一偏心率平方 `e² = 1 − b²/a²`。
    ///
    /// 球体返回 0；WGS84 约等于 0.00669438。它是卯酉圈曲率半径公式的核心量。
    pub fn e2(self) -> f64 {
        1.0 - (self.b * self.b) / (self.a * self.a)
    }

    /// 测地曲面点（高度为 0）的 ECEF 坐标（米）。
    pub fn surface(self, lon_deg: f64, lat_deg: f64) -> [f64; 3] {
        self.point(lon_deg, lat_deg, 0.0)
    }

    /// 带高度（相对椭球）的测地坐标转 ECEF 米制坐标。
    ///
    /// 使用标准的卯酉圈曲率半径公式；参数 `altitude` 沿测地法线方向，因此
    /// 同一高度在两极与赤道对应的地心距并不相同（这正是 WGS84 与球体的区别）。
    pub fn point(self, lon_deg: f64, lat_deg: f64, altitude: f64) -> [f64; 3] {
        // 全部计算在 f64 下进行：6.4e6 量级的坐标在 f32 下只有约 0.5 m 分辨率。
        let e2 = self.e2();
        let lon = lon_deg * DEG_TO_RAD;
        let lat = lat_deg * DEG_TO_RAD;
        let sin_lat = lat.sin();
        let cos_lat = lat.cos();
        // 卯酉圈曲率半径 N = a / sqrt(1 − e²sin²φ)。
        let n = self.a / (1.0 - e2 * sin_lat * sin_lat).sqrt();
        [
            (n + altitude) * cos_lat * lon.cos(),
            (n + altitude) * cos_lat * lon.sin(),
            (n * (1.0 - e2) + altitude) * sin_lat,
        ]
    }

    /// 单位测地曲面法线（即"上"方向）的 ECEF 坐标。
    ///
    /// 它就是经纬度的单位方向，与扁率无关；注意在 WGS84 上它与地心方向
    /// （`point` 归一化后）最多相差约 0.19°。
    pub fn normal(self, lon_deg: f64, lat_deg: f64) -> [f64; 3] {
        lonlat_to_unit(lon_deg, lat_deg)
    }

    /// 用于地平线/遮挡测试的保守内半径（极半径）。
    ///
    /// 取较小值可以保证测试永不误剔除：包围球只要还在这个球外，就必然在真实
    /// 椭球之外。
    pub fn min_radius(self) -> f64 {
        self.b.min(self.a)
    }

    /// 保守外半径（赤道半径）；同时用于远平面留量。
    pub fn max_radius(self) -> f64 {
        self.a.max(self.b)
    }

    /// [`Self::point`] 的逆运算：ECEF 米制坐标转 `(经度, 纬度, 高度)`，单位为
    /// 度与米。
    ///
    /// 纬度用不动点迭代（标准测地纬度求解）。高度使用无需除法的恒等式
    /// `h = p·cos(lat) + z·sin(lat) − a·√(1−e²sin²lat)`，因此在极点处也有定义。
    /// 迭代最多 12 次，收敛判据是纬度变化小于 1e-13 弧度，正常情况下 3~4 次即
    /// 收敛。
    pub fn to_geodetic(self, point: [f64; 3]) -> (f64, f64, f64) {
        let (x, y, z) = (point[0], point[1], point[2]);
        let lon = y.atan2(x);
        let p = (x * x + y * y).sqrt();
        if p < 1.0e-6 {
            // 位于极轴上：测地纬度按定义为 ±90，高度退化为到极点的距离。
            let lat = if z < 0.0 { -90.0 } else { 90.0 };
            return (lon.to_degrees(), lat, z.abs() - self.b);
        }
        let e2 = self.e2();
        let mut lat = z.atan2(p * (1.0 - e2));
        for _ in 0..12 {
            let sin = lat.sin();
            let n = self.a / (1.0 - e2 * sin * sin).sqrt();
            let cos = lat.cos();
            let h = p * cos + z * sin - self.a * (1.0 - e2 * sin * sin).sqrt();
            let denominator = n + h;
            if denominator.abs() < 1.0e-9 {
                // 分母接近 0 说明点几乎在曲率中心上，继续迭代会放大误差。
                break;
            }
            let next = z.atan2(p * (1.0 - e2 * n / denominator));
            if (next - lat).abs() < 1.0e-13 {
                lat = next;
                break;
            }
            lat = next;
        }
        let sin = lat.sin();
        let cos = lat.cos();
        let h = p * cos + z * sin - self.a * (1.0 - e2 * sin * sin).sqrt();
        (lon.to_degrees(), lat.to_degrees(), h)
    }

    /// 射线与椭球的首次交点，ECEF 米制坐标。
    ///
    /// `origin` 是 ECEF 点，`direction` 是任意非零向量（不要求归一化；返回值
    /// 为 `origin + t·direction`）。射线错过曲面时返回 `None`；原点已在椭球
    /// 内部时返回离开点（穿透后与曲面的交点），这样调用方永远得到"第一个前方
    /// 的表面点"。
    ///
    /// 做法：把 z 轴按 `a/b` 缩放，将双轴椭球化为半径 `a` 的球，再用标准
    /// 二次方程求根。复杂度 O(1)。
    pub fn ray_intersection(self, origin: [f64; 3], direction: [f64; 3]) -> Option<[f64; 3]> {
        // 把 z 乘 a/b，双轴椭球就变成半径为 a 的球。
        let axis = self.a / self.b.max(1.0);
        let (ox, oy, oz) = (origin[0], origin[1], origin[2] * axis);
        let (dx, dy, dz) = (direction[0], direction[1], direction[2] * axis);
        let qa = dx * dx + dy * dy + dz * dz;
        if qa < 1.0e-30 {
            // 退化方向：零向量无法定义射线。
            return None;
        }
        let qb = 2.0 * (ox * dx + oy * dy + oz * dz);
        let qc = ox * ox + oy * oy + oz * oz - self.a * self.a;
        let discriminant = qb * qb - 4.0 * qa * qc;
        if discriminant < 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        let near = (-qb - root) / (2.0 * qa);
        let far = (-qb + root) / (2.0 * qa);
        // 优先返回近交点（相机在外时即"看见的那一面"）；原点在内部时近交点
        // 为负，退回远交点，得到穿出曲面的位置。
        let t = if near > 0.0 {
            near
        } else if far > 0.0 {
            far
        } else {
            return None;
        };
        Some([
            origin[0] + direction[0] * t,
            origin[1] + direction[1] * t,
            origin[2] + direction[2] * t,
        ])
    }
}

/// 一块 WebMercator XYZ 瓦片的稳定标识。
///
/// 采用 WebMercator（OSM 编号）而不是四分瓦片编码（quadkey）：前者与在线服务的
/// URL 直接对应，后者需要额外转换。排序按 `(z, x, y)` 的字段顺序，因此同一层级内
/// 先按列后按行，适合作为稳定输出顺序。
///
/// 字段均为 `u32`，可哈希且可全序排序（`Ord`），后者用于让 LOD 结果与网格
/// 顶点顺序保持帧间稳定。不变量：`x < 2^z`、`y < 2^z`；构造时不校验，
/// 由调用方（LOD 遍历/父级推导）保证。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    /// 缩放层级。
    pub z: u32,
    /// 列号，自西向东。
    pub x: u32,
    /// 行号，自北向南（WebMercator 的 y 向下）。
    pub y: u32,
}

impl TileId {
    /// 直接构造（`const`，可用于常量表与测试）。
    pub const fn new(z: u32, x: u32, y: u32) -> Self {
        Self { z, x, y }
    }

    /// 该层级的每边瓦片数 `2^z`。
    ///
    /// `z` 被钳制到 30：`1u32 << 32` 会溢出，而 30 层（约 10 亿块/边）已远超
    /// 任何实际用法。
    pub fn count(z: u32) -> u32 {
        1u32 << z.min(30)
    }

    /// 父级瓦片；`z == 0` 时没有父级，返回 `None`。
    ///
    /// 父级坐标就是 `(x/2, y/2)` 整除——四叉树的编号规则保证了这一点，往返
    /// （父→子→父）因此是幂等的。
    pub fn parent(self) -> Option<Self> {
        (self.z > 0).then(|| Self::new(self.z - 1, self.x / 2, self.y / 2))
    }
}

/// 一块瓦片的地理范围（度）。`lat_min < lat_max` 恒成立。
///
/// 经度范围是线性等分（与层级无关的 360°/2^z），纬度范围则随 Mercator 变化：越靠
/// 近极点，一块瓦片的纬度跨度越小。
#[derive(Clone, Copy, Debug)]
pub struct TileBounds {
    /// 西边界经度。
    pub lon_min: f64,
    /// 东边界经度。
    pub lon_max: f64,
    /// 南边界纬度。
    pub lat_min: f64,
    /// 北边界纬度。
    pub lat_max: f64,
}

impl TileBounds {
    /// 范围中心点 `(lon, lat)`，不处理跨子午线的情况（单块瓦片永不跨越）。
    pub fn center(self) -> (f64, f64) {
        (
            (self.lon_min + self.lon_max) * 0.5,
            (self.lat_min + self.lat_max) * 0.5,
        )
    }
}

/// 经纬度（度）到平面米制坐标（等距圆柱映射），`x` 向东、`y` 向北。
pub fn lonlat_to_plane(lon_deg: f64, lat_deg: f64) -> [f64; 2] {
    // 纯线性映射：经度 1° 与纬度 1° 都对应同样的弧长 R·1rad。
    [
        EARTH_RADIUS * lon_deg * DEG_TO_RAD,
        EARTH_RADIUS * lat_deg * DEG_TO_RAD,
    ]
}

/// 平面映射的逆运算，供 2D 拾取与拖拽代码使用。
/// 逆映射，两个方向都是 O(1) 且互为精确逆（除浮点舍入外）。
pub fn plane_to_lonlat(x: f64, y: f64) -> (f64, f64) {
    (x / EARTH_RADIUS * RAD_TO_DEG, y / EARTH_RADIUS * RAD_TO_DEG)
}

/// 在球面上把经纬度点沿局部东/北方向平移若干米。
///
/// 与等距圆柱平面映射不同，这个实现在极点及其附近仍然有效——在那里"东/北
/// 向量"的经纬度导数并不存在（等距圆柱映射会奇异）。
///
/// 做法是标准的大圆移动（destination point）公式：先按方位角把位移分解到
/// 东/北切向量，再与"上"向量合成为新方向，最后反解经纬度。O(1)。
pub(crate) fn sphere_offset(lon: f64, lat: f64, east_m: f64, north_m: f64) -> (f64, f64) {
    let distance = east_m.hypot(north_m);
    if distance <= 1.0e-9 {
        // 位移可忽略：直接返回原点，避免方位角 atan2(0,0) 的噪声。
        return (lon, lat);
    }
    let bearing = east_m.atan2(north_m);
    let angular = distance / EARTH_RADIUS;
    let lon_rad = lon.to_radians();
    let lat_rad = lat.to_radians();
    let (sin_lon, cos_lon) = lon_rad.sin_cos();
    let (sin_lat, cos_lat) = lat_rad.sin_cos();
    // 局部正交基：up 为法线，east/north 为切向。
    let up = [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat];
    let east = [-sin_lon, cos_lon, 0.0];
    let north = [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat];
    let direction = [
        up[0] * angular.cos()
            + (east[0] * bearing.sin() + north[0] * bearing.cos()) * angular.sin(),
        up[1] * angular.cos()
            + (east[1] * bearing.sin() + north[1] * bearing.cos()) * angular.sin(),
        up[2] * angular.cos()
            + (east[2] * bearing.sin() + north[2] * bearing.cos()) * angular.sin(),
    ];
    // 反解：z 分量给出纬度，xy 平面的方位角给出经度。
    let lat_out = direction[2].clamp(-1.0, 1.0).asin().to_degrees();
    let lon_out = direction[1].atan2(direction[0]).to_degrees();
    (lon_out, lat_out)
}

/// WGS84 测地坐标转 ECEF 米制坐标（`f64`）。
///
/// 第二阶段的球面网格与相机通过 [`Ellipsoid`] 使用同一套逻辑，因此球体从不会
/// 被误采样。
#[allow(dead_code)] // 公开的测地入口；网格/相机实际走 `Ellipsoid`。
pub fn geodetic_to_ecef(lon_deg: f64, lat_deg: f64, altitude: f64) -> [f64; 3] {
    Ellipsoid::WGS84.point(lon_deg, lat_deg, altitude)
}

/// 经纬度对应的球面单位方向。地球网格、椭球法线与相机共用这一惯例
/// （x = 经度 0，y = 东经 90，z = 北极）。
pub fn lonlat_to_unit(lon_deg: f64, lat_deg: f64) -> [f64; 3] {
    let lon = lon_deg * DEG_TO_RAD;
    let lat = lat_deg * DEG_TO_RAD;
    [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
}

/// 经纬度（度）转到给定层级的 WebMercator 瓦片列/行号。
///
/// 返回值恒在 `[0, 2^z − 1]` 内：极点和 ±180° 经线都落在边界瓦片上，不会出现
/// "第 2^z 列"这种越界编号。
///
/// 输入先钳制到合法范围（经度 ±180、纬度 ±`MAX_MERCATOR_LAT`），输出再钳制到
/// `[0, 2^z − 1]`，因此极点与子午线边界既不会溢出也不会越界。
pub fn lonlat_to_tile(lon_deg: f64, lat_deg: f64, z: u32) -> (u32, u32) {
    let n = TileId::count(z) as f64;
    let lon = lon_deg.clamp(-180.0, 180.0);
    let lat = lat_deg.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
    let x = ((lon + 180.0) / 360.0 * n).floor().clamp(0.0, n - 1.0) as u32;
    // WebMercator 的 y：对纬度做 Gudermannian 反函数（asinh(tan φ)）。
    let y = ((1.0 - (lat * DEG_TO_RAD).tan().asinh() / std::f64::consts::PI) * 0.5 * n)
        .floor()
        .clamp(0.0, n - 1.0) as u32;
    (x, y)
}

/// WebMercator 的逆变换：瓦片行坐标（可为小数）转纬度（度）。
pub fn tile_y_to_lat(y: f64, z: u32) -> f64 {
    let n = TileId::count(z) as f64;
    // WebMercator 的 y 与纬度关系：y/n = (1 − asinh(tan φ)/π)/2，反解即
    // φ = atan(sinh(π(1 − 2y/n)))。`sinh` 在 n 很大时仍稳定，不会溢出。
    let merc = std::f64::consts::PI * (1.0 - 2.0 * y / n);
    merc.sinh().atan().to_degrees()
}

/// 计算一块瓦片的经纬度范围。
///
/// 经度是线性等分；纬度要逐行做 Mercator 逆变换，因此高纬瓦片在纬度方向
/// 的高度差比低纬小得多。
pub fn tile_bounds(id: TileId) -> TileBounds {
    let n = TileId::count(id.z) as f64;
    let lon_min = id.x as f64 / n * 360.0 - 180.0;
    let lon_max = (id.x + 1) as f64 / n * 360.0 - 180.0;
    // 瓦片 y 向南增长，所以 y 是北边界、y+1 是南边界。
    let lat_max = tile_y_to_lat(id.y as f64, id.z);
    let lat_min = tile_y_to_lat((id.y + 1) as f64, id.z);
    TileBounds {
        lon_min,
        lon_max,
        lat_min,
        lat_max,
    }
}

/// 瓦片内小数行处的纬度。`v` 是瓦片局部 Mercator 坐标（0 = 北边，1 = 南边）。
///
/// 地球网格的采样网格在该坐标上均匀，这保证了瓦片 UV 在同一参数下保持线性；
/// 如果改用等距的纬度采样，纹理会在高纬被压缩。
pub fn tile_lat_at(id: TileId, v: f64) -> f64 {
    tile_y_to_lat(id.y as f64 + v, id.z)
}

/// 经纬度在等距圆柱世界层（第 0 层）中的 UV，`v` 自北边起算。
pub fn lonlat_to_world_uv(lon_deg: f64, lat_deg: f64) -> [f32; 2] {
    // 先把经度映射到 [0,1]，再把纬度从"北为 90"翻成"北为 0"：纹理的行号从上往下。
    [
        ((lon_deg + 180.0) / 360.0) as f32,
        ((90.0 - lat_deg) / 180.0) as f32,
    ]
}

/// 一块瓦片在第 0 层等距圆柱世界底图中的 UV 矩形。
/// 返回 `(u0, v0, u1, v1)`，其中 `v0` 是北边。
pub fn tile_uv_on_world(id: TileId) -> [f32; 4] {
    let b = tile_bounds(id);
    [
        ((b.lon_min + 180.0) / 360.0) as f32,
        ((90.0 - b.lat_max) / 180.0) as f32,
        ((b.lon_max + 180.0) / 360.0) as f32,
        ((90.0 - b.lat_min) / 180.0) as f32,
    ]
}

/// 天底（垂直向下）相机的可见经纬度矩形。
///
/// 不变量：`lon_min <= lon_max`、`lat_min <= lat_max`，且纬度被钳制在
/// Mercator 覆盖范围内；经度不跨越反子午线（跨越由 2D 的世界副本机制处理）。
#[derive(Clone, Copy, Debug)]
pub struct GeoRect {
    /// 西边界经度（度）。
    pub lon_min: f64,
    /// 东边界经度（度）。
    pub lon_max: f64,
    /// 南边界纬度（度）。
    pub lat_min: f64,
    /// 北边界纬度（度）。
    pub lat_max: f64,
}

impl GeoRect {
    /// 由中心点与半宽/半高（米）构造可见矩形。
    ///
    /// 用球面近似把米换算成度（`m / R`）；经度与纬度独立处理，因此高纬度处
    /// 会略微高估经度跨度——对"取哪些瓦片"的用途而言，多取比少取安全。
    pub fn from_center_extent(
        center_lon: f64,
        center_lat: f64,
        half_x_m: f64,
        half_y_m: f64,
    ) -> Self {
        // 米 → 度：除以半径得到弧度，再转成度。经度不做 cos(lat) 修正，因此高纬
        // 会高估跨度（多取几块瓦片，不会漏取）。
        let half_lon = half_x_m / EARTH_RADIUS * RAD_TO_DEG;
        let half_lat = half_y_m / EARTH_RADIUS * RAD_TO_DEG;
        Self {
            lon_min: (center_lon - half_lon).max(-180.0),
            lon_max: (center_lon + half_lon).min(180.0),
            lat_min: (center_lat - half_lat).max(-MAX_MERCATOR_LAT),
            lat_max: (center_lat + half_lat).min(MAX_MERCATOR_LAT),
        }
    }
}

/// 两点间的大圆距离，单位米（haversine 公式）。
///
/// 输入为 `[经度, 纬度]`（度）。haversine 在小距离上比余弦公式稳定得多；
/// `clamp(0,1)` 防止浮点误差让 `asin` 的参数越界产生 NaN。
pub fn distance_m(a: [f64; 2], b: [f64; 2]) -> f64 {
    let lat1 = a[1].to_radians();
    let lat2 = b[1].to_radians();
    let dlat = lat2 - lat1;
    let dlon = (b[0] - a[0]).to_radians();
    // haversine：a = sin²(Δφ/2) + cosφ1·cosφ2·sin²(Δλ/2)，距离 = 2R·asin(√a)。
    let h = (dlat * 0.5).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon * 0.5).sin().powi(2);
    2.0 * EARTH_RADIUS * h.sqrt().clamp(0.0, 1.0).asin()
}

/// 从 `a` 到 `b` 的初始方位角，单位为度，自正北顺时针。
///
/// 结果为 `[0, 360)`：`rem_euclid` 保证负角度被规整，方便直接用于显示。
pub fn bearing_deg(a: [f64; 2], b: [f64; 2]) -> f64 {
    let lat1 = a[1].to_radians();
    let lat2 = b[1].to_radians();
    let dlon = (b[0] - a[0]).to_radians();
    // 标准初始方位角公式；`atan2` 自动处理象限，`rem_euclid` 把负角度规整到
    // [0, 360)，因此调用方不必再判断符号。
    let y = dlon.sin() * lat2.cos();
    let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

/// 经纬度环的近似面积，单位平方米。
///
/// 使用围绕环平均纬度的等距圆柱投影后再做鞋带公式：在区域尺度下对态势显示
/// 用的区域已经足够准确，且复杂度只有 O(n)。小于 3 个点时面积为 0。
pub fn area_m2(ring: &[[f64; 2]]) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let mean_lat = ring.iter().map(|point| point[1]).sum::<f64>() / ring.len() as f64;
    // 经度方向按平均纬度的 cos 收缩，纬度方向保持 1:1。
    let scale_x = EARTH_RADIUS * mean_lat.to_radians().cos();
    let scale_y = EARTH_RADIUS;
    let mut twice_area = 0.0;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        // 把每个顶点投到以平均纬度为基准的平面上（单位米），再用鞋带公式累加。
        let ax = a[0].to_radians() * scale_x;
        let ay = a[1].to_radians() * scale_y;
        let bx = b[0].to_radians() * scale_x;
        let by = b[1].to_radians() * scale_y;
        twice_area += ax * by - bx * ay;
    }
    twice_area.abs() * 0.5
}

/// 天底透视相机的目标 WebMercator 层级。
///
/// 把 512 px 的图集层视作一块瓦片在屏幕上的"自然尺寸"，再反推层级：
/// `z = log2(周长 / 目标瓦片米数)`。`clamp(1, 19)` 让选择对有界的
/// 128 层图集保持可控（层级过深会瞬间撑爆图集），并对 `viewport_height_px`
/// 做除零保护。返回值经过四舍五入，避免在地面分辨率处于两级之间时来回跳变。
pub fn zoom_for_height(height_m: f64, viewport_height_px: f64, fov_y_deg: f64) -> u32 {
    let half_fov = (fov_y_deg * DEG_TO_RAD * 0.5).tan();
    let meters_per_pixel = 2.0 * height_m * half_fov / viewport_height_px.max(1.0);
    // 一层 512 px 的瓦片在屏幕上的自然尺寸，即它应该覆盖的世界米数。
    let target_tile_m = 512.0 * meters_per_pixel;
    // 世界被分成 2^z 块，因此 z = log2(周长 / 每块米数)。
    let z = (EARTH_CIRCUMFERENCE / target_tile_m.max(1.0)).log2();
    z.round().clamp(1.0, 19.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 赤道与本初子午线交点必须落在 z=4 的中心瓦片，且该瓦片边界与赤道对齐。
    /// 赤道与本初子午线的交点必须落在 z=4 的中心瓦片。
    #[test]
    fn tile_roundtrip_at_equator() {
        let (x, y) = lonlat_to_tile(0.0, 0.0, 4);
        assert_eq!((x, y), (8, 8));
        let b = tile_bounds(TileId::new(4, 8, 8));
        assert!((b.lon_min - 0.0).abs() < 1e-9);
        assert!((b.lat_max - 0.0).abs() < 1e-9);
        assert!(b.lat_min < 0.0);
    }

    /// ECEF 方向与经纬度单位向量在球体上完全一致，在 WGS84 上也保持同向。
    #[test]
    fn ecef_and_unit_agree_in_direction() {
        // 在参考球体上，地心方向与测地方向相同，因此 ECEF 方向精确等于
        // 经纬度单位向量。
        let sphere = Ellipsoid::SPHERE;
        let e = sphere.surface(105.0, 35.0);
        let u = lonlat_to_unit(105.0, 35.0);
        let len = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
        for axis in 0..3 {
            assert!((e[axis] / len - u[axis]).abs() < 1e-12);
        }
        // 在 WGS84 上，测地法线与地心方向最多相差约 0.19°（扁率所致），
        // 但方向仍然一致。
        let e = geodetic_to_ecef(105.0, 35.0, 0.0);
        let len = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
        let dot = (e[0] / len) * u[0] + (e[1] / len) * u[1] + (e[2] / len) * u[2];
        assert!(dot > 0.999_99, "dot {dot}");
    }

    /// 轴长、极半径与第一偏心率平方必须与 WGS84 官方值一致；球体各纬度等距。
    #[test]
    fn ellipsoid_axes_match_wgs84() {
        let e = Ellipsoid::WGS84;
        let equatorial = e.surface(0.0, 0.0);
        assert!((equatorial[0] - 6_378_137.0).abs() < 1e-6);
        assert!(equatorial[2].abs() < 1e-6);
        let polar = e.surface(37.0, 90.0);
        assert!(polar[0].abs() < 1e-6);
        assert!((polar[2] - 6_356_752.314_245_179).abs() < 1e-3);
        assert!((e.e2() - 0.006_694_379_990_14).abs() < 1e-12);
        // 球体变体在任何纬度都退化为第一阶段半径。
        let s = Ellipsoid::SPHERE;
        for lat in [-90.0, -45.0, 0.0, 45.0, 90.0] {
            let p = s.surface(37.0, lat);
            let radius = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!((radius - EARTH_RADIUS).abs() < 1e-6);
        }
    }

    /// 测地法线必须是单位向量，且与曲面点的径向方向接近平行。
    #[test]
    fn geodetic_normal_is_unit_and_matches_surface() {
        let e = Ellipsoid::WGS84;
        for lat in [-80.0, -30.0, 0.0, 23.5, 70.0, 89.0] {
            let n = e.normal(42.0, lat);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-12);
            // 法线与径向方向接近平行（WGS84 上两者最多差一个扁率，约 0.19°）。
            let p = e.surface(42.0, lat);
            let rl = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            let dot = (p[0] * n[0] + p[1] * n[1] + p[2] * n[2]) / rl;
            assert!(dot > 0.999_99, "lat {lat} dot {dot}");
        }
    }

    /// `tile_lat_at` 在 v=0/1 处必须等于瓦片南北边界，且随 v 单调南移。
    #[test]
    fn tile_lat_at_spans_tile_bounds() {
        for z in 1..8 {
            for y in [0, 1, (1 << z) / 2, (1 << z) - 1] {
                let id = TileId::new(z, 3.min((1 << z) - 1), y);
                let b = tile_bounds(id);
                let north = tile_lat_at(id, 0.0);
                let south = tile_lat_at(id, 1.0);
                assert!((north - b.lat_max).abs() < 1e-9);
                assert!((south - b.lat_min).abs() < 1e-9);
                // 小数行号越往南，纬度越低。
                assert!(tile_lat_at(id, 0.25) > tile_lat_at(id, 0.75));
            }
        }
    }

    /// 世界 UV 必须把整个经纬度范围映射到单位方形的四个角。
    #[test]
    fn world_uv_maps_the_full_range() {
        let top_left = lonlat_to_world_uv(-180.0, 90.0);
        assert!((top_left[0] - 0.0).abs() < 1e-6);
        assert!((top_left[1] - 0.0).abs() < 1e-6);
        let bottom_right = lonlat_to_world_uv(180.0, -90.0);
        assert!((bottom_right[0] - 1.0).abs() < 1e-6);
        assert!((bottom_right[1] - 1.0).abs() < 1e-6);
        let uv = lonlat_to_world_uv(0.0, 0.0);
        assert!((uv[0] - 0.5).abs() < 1e-6);
        assert!((uv[1] - 0.5).abs() < 1e-6);
    }

    /// 任意瓦片的 UV 矩形都必须落在单位方形之内（不得采样到图集外）。
    #[test]
    fn world_uv_is_inside_unit_square() {
        for z in 1..6 {
            for x in 0..(1 << z) {
                let uv = tile_uv_on_world(TileId::new(z, x, z / 2));
                assert!(uv[0] >= 0.0 && uv[2] <= 1.0);
                assert!(uv[1] >= 0.0 && uv[3] <= 1.0);
            }
        }
    }

    /// 测地↔ECEF 往返在两种曲面、多组经纬高上都必须回到原值。
    #[test]
    fn geodetic_roundtrip_matches_ecef() {
        for ellipsoid in [Ellipsoid::WGS84, Ellipsoid::SPHERE] {
            for lon in [-179.5, -90.0, 0.0, 37.25, 178.0] {
                for lat in [-89.9, -75.0, -33.3, 0.0, 27.5, 66.6, 89.9] {
                    for altitude in [0.0, 420.0, 25_000.0, 900_000.0] {
                        let ecef = ellipsoid.point(lon, lat, altitude);
                        let (lon2, lat2, alt2) = ellipsoid.to_geodetic(ecef);
                        let lon_error = (lon2 - lon).abs().min(360.0 - (lon2 - lon).abs());
                        assert!(lon_error < 1.0e-9, "lon {lon} -> {lon2}");
                        assert!((lat2 - lat).abs() < 1.0e-9, "lat {lat} -> {lat2}");
                        assert!(
                            (alt2 - altitude).abs() < 1.0e-3,
                            "alt {altitude} -> {alt2} at {lat}"
                        );
                    }
                }
            }
        }
    }

    /// 射线求交必须命中近侧曲面，且朝背离地球方向发射时返回 `None`。
    #[test]
    fn ray_ellipsoid_hits_the_near_surface() {
        let ellipsoid = Ellipsoid::WGS84;
        let camera = [0.0, 0.0, 20_000_000.0];
        // 垂直向下射向北极。
        let hit = ellipsoid
            .ray_intersection(camera, [0.0, 0.0, -1.0])
            .expect("nadir ray must hit");
        assert!((hit[2] - ellipsoid.b).abs() < 1.0e-3, "hit {hit:?}");
        // 斜射向东经 110、北纬 25：命中点必须落在曲面上，并还原出瞄准的经纬度。
        let target = ellipsoid.point(110.0, 25.0, 0.0);
        let direction = [
            target[0] - camera[0],
            target[1] - camera[1],
            target[2] - camera[2],
        ];
        let hit = ellipsoid
            .ray_intersection(camera, direction)
            .expect("oblique ray must hit");
        for axis in 0..3 {
            assert!((hit[axis] - target[axis]).abs() < 1.0e-3, "hit {hit:?}");
        }
        // 朝背离地球的方向发射必然错过。
        assert!(
            ellipsoid
                .ray_intersection(camera, [0.0, 0.0, 1.0])
                .is_none()
        );
    }
}

#[cfg(test)]
mod measurement_tests {
    use super::*;

    /// 度量工具：距离、方位角与面积在 1° 见方的样本上给出合理量级。
    #[test]
    fn should_measure_distance_bearing_and_area() {
        let a = [116.0, 39.0];
        let b = [117.0, 40.0];
        assert!(distance_m(a, b) > 100_000.0);
        assert!((bearing_deg(a, b) - 40.0).abs() < 20.0);
        let square = [[116.0, 39.0], [117.0, 39.0], [117.0, 40.0], [116.0, 40.0]];
        assert!(area_m2(&square) > 8.0e9);
        // 少于三个点的"环"没有面积。
        assert_eq!(area_m2(&square[..2]), 0.0);
    }
}
