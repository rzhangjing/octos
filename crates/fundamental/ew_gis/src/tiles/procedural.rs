//! 离线、确定性的世界地图生成。
//!
//! 陆地/国界掩膜是提交在仓库里的 PNG，由 `tools/gen_masks.py` 从 Natural Earth
//! 1:110m admin-0 国界多边形生成。把掩膜当素材保存，意味着本模块既没有网络依赖
//! 也没有构建期的数据依赖，同时 2D 回退图与 3D 地球共享**完全相同**的海岸线。
//!
//! 程序化瓦片绘制器负责确定性的地形配色、海岸线与国界。它不画经纬网，也不画瓦片
//! 边框，因此回退图里看不到网格线。它是一张"可读的兜底底图"，而不是正式底图。
//!
//! ## 确定性
//!
//! 所有"随机"都来自坐标哈希（[`hash2`]），没有随机数发生器、没有时间、没有线程
//! 局部状态。因此同一块瓦片在任何机器、任何时刻生成的结果逐字节相同，这才使
//! "世界底图与瓦片互相吻合"成为可验证的性质。

use std::sync::OnceLock;

use image::{ImageBuffer, Rgba, RgbaImage};

use crate::math::geo::{MAX_MERCATOR_LAT, TileId, tile_bounds};

/// 内嵌的陆地掩膜（8 位灰度，255 表示陆地）。
const LAND_MASK_PNG: &[u8] = include_bytes!("../../assets/land_mask.png");
/// 内嵌的国界掩膜（8 位灰度，值越大表示越靠近国界线）。
const BORDERS_MASK_PNG: &[u8] = include_bytes!("../../assets/borders_mask.png");

/// 一张解码后的灰度掩膜，带双线性采样。
///
/// 不变量：`data.len() == width × height`（`decode` 由 `to_luma8` 保证）。
/// 掩膜是全局只读的，因此可以在多线程间共享（`OnceLock` 里存的是 `&'static`）。
struct Mask {
    /// 掩膜宽度（像素）。
    width: u32,
    /// 掩膜高度（像素）。
    height: u32,
    /// 逐行排列的灰度值，长度恰好 `width × height`。
    data: Vec<u8>,
}

impl Mask {
    /// 从内嵌 PNG 字节解码出灰度掩膜。
    ///
    /// 内嵌素材是编译期常量，因此解码失败属于构建错误，这里直接 `expect`：与其
    /// 在运行时静默显示错误的地图，不如尽早暴露。
    fn decode(bytes: &[u8]) -> Self {
        let image = image::load_from_memory(bytes)
            .expect("embedded ew_gis land mask is a valid PNG")
            .to_luma8();
        let (width, height) = image.dimensions();
        Self {
            width,
            height,
            data: image.into_raw(),
        }
    }

    /// 在给定经纬度处做双线性采样，返回 `[0, 1]` 的灰度值。
    ///
    /// 掩膜按等距圆柱布置：横向线性对应经度，纵向线性对应纬度（北在上）。
    /// 索引用 `saturating_sub`/`min` 双重保护，因此极点与 ±180° 边界不会越界。
    /// 复杂度 O(1)。
    fn sample(&self, lon: f64, lat: f64) -> f32 {
        // 等距圆柱布局：经度线性映射到列，纬度从北(90)线性映射到行。
        // 先钳到 [0, width-1] 再取整，因此 ±180°/±90° 的输入不会越界。
        let fx = ((lon + 180.0) / 360.0 * (self.width.saturating_sub(1)) as f64)
            .clamp(0.0, (self.width - 1) as f64);
        let fy = ((90.0 - lat) / 180.0 * (self.height.saturating_sub(1)) as f64)
            .clamp(0.0, (self.height - 1) as f64);
        let x0 = fx.floor() as u32;
        let y0 = fy.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = (fx - x0 as f64) as f32;
        let ty = (fy - y0 as f64) as f32;
        // 闭包按 (x, y) 取灰度并归一化，避免四次重复的下标计算。
        let idx =
            |x: u32, y: u32| -> f32 { self.data[(y * self.width + x) as usize] as f32 / 255.0 };
        let top = idx(x0, y0) + (idx(x1, y0) - idx(x0, y0)) * tx;
        let bottom = idx(x0, y1) + (idx(x1, y1) - idx(x0, y1)) * tx;
        top + (bottom - top) * ty
    }
}

/// 陆地为掩膜的进程级单例：首次使用时解码，之后零成本复用。
static LAND_MASK: OnceLock<Mask> = OnceLock::new();
/// 国界为掩膜的进程级单例。
static BORDERS_MASK: OnceLock<Mask> = OnceLock::new();

/// 取得陆地掩膜（惰性初始化）。
fn land_mask() -> &'static Mask {
    LAND_MASK.get_or_init(|| Mask::decode(LAND_MASK_PNG))
}

/// 取得国界掩膜（惰性初始化）。
fn borders_mask() -> &'static Mask {
    BORDERS_MASK.get_or_init(|| Mask::decode(BORDERS_MASK_PNG))
}

/// 多倍频值噪声，返回 `[0, 1]`，用于给陆地配色加上确定性的斑驳感。
///
/// 输入是度而不是像素，因此同一地点在任意缩放级别下都得到同样的噪声值——地图不会
/// 因为缩放而"流动"。
///
/// 三个倍频的权重是 0.55/0.30/0.15（和为 1），因此结果保持在 `[0, 1]`；偏移量
/// 让不同倍频的格点不重合，避免出现明显的方格纹。
fn noise(lon: f64, lat: f64) -> f64 {
    let x = lon as f32;
    let y = lat as f32;
    let n = value_noise(x * 0.18, y * 0.18) * 0.55
        + value_noise(x * 0.53 + 11.0, y * 0.53 - 4.0) * 0.30
        + value_noise(x * 1.31 - 7.0, y * 1.31 + 19.0) * 0.15;
    n as f64
}

/// 整数格点的确定性哈希，返回 `[0, 1]`。
///
/// 输出取 16 位（65536 级）而不是 8 位：值噪声要在格点之间插值，8 位量化会在
/// 平滑渐变里留下可见的台阶。
///
/// 用两轮乘法 + 异或移位（类似 Wang hash）：不依赖随机数发生器，因此同一坐标在
/// 任何机器、任何运行次序下都得到同一个值——这是"确定性"地图的基础。
fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65_535.0
}

/// 双线性插值的值噪声：格点值来自 [`hash2`]，插值权重用 smoothstep 平滑。
///
/// 输入坐标的单位是"格"，`x`/`y` 的小数部分决定插值权重，因此噪声的频率完全由
/// 调用方传入的缩放系数决定。
///
/// smoothstep `t²(3−2t)` 让一阶导数在格点处连续，从而消除线性插值特有的菱形
/// 接缝。复杂度 O(1)。
fn value_noise(x: f32, y: f32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let xf = x - xi;
    let yf = y - yi;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let x0 = xi as i32;
    let y0 = yi as i32;
    let a = hash2(x0, y0);
    let b = hash2(x0 + 1, y0);
    let c = hash2(x0, y0 + 1);
    let d = hash2(x0 + 1, y0 + 1);
    let top = a + (b - a) * u;
    let bottom = c + (d - c) * u;
    top + (bottom - top) * v
}

/// 两个 RGB 颜色按 `t` 做线性插值（`t` 之外的值照常外推，调用方负责钳制）。
fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// 某地理点的颜色。`pixel_deg` 是一个输出像素的角尺寸，用于与分辨率无关的
/// 海岸线与经纬网绘制。
///
/// 陆地按"寒带 / 热带 / 地形高度"分档，再按噪声微调；随后用围绕像素的小环采样
/// 判定海岸线（任一点是海即视为海岸），最后叠加很淡的国界与极地冰盖。海洋用
/// 纬度正弦与经度带状噪声做深浅变化。整个函数是纯函数，无状态。
fn color_at(lon: f64, lat: f64, pixel_deg: f64) -> [u8; 4] {
    let land = land_mask();
    let is_land = land.sample(lon, lat) > 0.5;
    let n = noise(lon, lat);
    let mut rgb = if is_land {
        // 高纬偏灰白（寒带），低纬偏绿（热带），中间按第二层噪声区分林地/裸地。
        let cold = lat.abs() > 64.0;
        let terrain = noise(lon * 1.35 + 17.0, lat * 1.35 - 9.0);
        // 分档顺序即优先级：寒带优先于热带，热带优先于地形高度。
        let mut c = if cold {
            [0.80, 0.82, 0.83]
        } else if lat.abs() < 13.0 {
            [0.14, 0.37, 0.16]
        } else if terrain > 0.62 {
            [0.55, 0.47, 0.30]
        } else if terrain > 0.54 {
            [0.38, 0.44, 0.25]
        } else {
            [0.22, 0.40, 0.19]
        };
        c = blend(c, [0.35, 0.43, 0.24], (n * 0.30) as f32);

        // 海岸线：围绕当前像素采样一个小环。环半径至少 0.025°，保证在低缩放
        // 级别下海岸线仍然可见（否则整条海岸会落在同一个像素里而消失）。
        let eps = pixel_deg.max(0.025);
        let mut coast = false;
        for (dx, dy) in [
            (-eps, 0.0),
            (eps, 0.0),
            (0.0, -eps),
            (0.0, eps),
            (eps * 0.7, eps * 0.7),
            (-eps * 0.7, -eps * 0.7),
        ] {
            if land.sample(lon + dx, lat + dy) <= 0.5 {
                coast = true;
                break;
            }
        }
        if coast {
            c = blend(c, [0.72, 0.65, 0.43], 0.82);
        }

        // 国界是刻意做淡的：它们提供"上下文"，而不是主体几何。
        let border = borders_mask().sample(lon, lat);
        if border > 0.28 {
            c = blend(c, [0.63, 0.58, 0.40], (border * 0.50).min(0.42));
        }
        c
    } else {
        // 海洋：纬度方向的正弦让赤道附近略深，再叠一层斜向带状噪声制造洋流感。
        let depth = ((lat.abs() * 0.065).sin() * 0.5 + 0.5) as f32;
        let mut c = blend([0.026, 0.105, 0.205], [0.016, 0.060, 0.145], depth);
        let band = ((lon * 0.07 + lat * 0.11).sin() * 0.5 + 0.5) as f32;
        c = blend(c, [0.040, 0.185, 0.300], band * 0.28);
        c
    };

    // 不画经纬网：程序化回退图是一张干净的"地形/海岸/国界"底图。（旧的 15° 网格
    // 已移除，以保证截图与默认离线视图里都没有网格线。）

    // 极地冰盖染色。
    if lat.abs() > 76.0 {
        rgb = blend(rgb, [0.90, 0.94, 0.98], 0.50);
    }

    [
        (rgb[0].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0) as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0) as u8,
        // 底图不透明：第 0 层必须完全覆盖，否则透出的清屏色会污染配色。
        255,
    ]
}

/// 生成 `size × size` 的等距圆柱第 0 层世界地图（RGBA8，逐行排列）。
///
/// 只在实际需要程序化底图时调用一次（`TileSystem::new`），结果直接写入图集第 0
/// 层；`EW_GIS_DUMP_WORLD` 也复用它来导出预览图。
///
/// 像素中心采样（`+0.5`）避免整体偏移半个像素；每像素角尺寸 `360/size` 传给
/// 着色函数用于海岸线判定。耗时约 O(size²)，512² 在毫秒级。
pub fn generate_world_map(size: u32) -> Vec<u8> {
    let img: RgbaImage = ImageBuffer::from_fn(size, size, |x, y| {
        let lon = -180.0 + (x as f64 + 0.5) / size as f64 * 360.0;
        let lat = 90.0 - (y as f64 + 0.5) / size as f64 * 180.0;
        Rgba(color_at(lon, lat, 360.0 / size as f64))
    });
    img.into_raw()
}

/// 按请求尺寸生成一块程序化瓦片（provider 会再把它缩放到图集的 512×512 层格式）。
///
/// 与 [`generate_world_map`] 的区别：经度按瓦片宽度等分（正确），而纬度在瓦片的
/// Mercator 上下界之间**线性**插值（近似）。这在低纬几乎无误差，在高纬会让地形
/// 略微拉伸——与"瓦片纹理本身是 Mercator 投影、平面映射是等距圆柱"的既有偏差
/// 同阶。`lat_top/lat_bottom` 都钳到 `MAX_MERCATOR_LAT`，因为极区没有瓦片。
pub fn generate_tile(id: TileId, size: u32) -> Vec<u8> {
    let bounds = tile_bounds(id);
    // 该层级的瓦片列数；`min(30)` 防止 `1u32 << 32` 溢出（与 `TileId::count` 一致）。
    let n = (1u32 << id.z.min(30)) as f64;
    let lon_span = 360.0 / n;
    let lat_top = bounds.lat_max.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
    let lat_bottom = bounds.lat_min.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
    let pixel_lon = lon_span / size as f64;
    let pixel_lat = (lat_top - lat_bottom).abs() / size as f64;
    // 两个方向取较大者，保证海岸线在纬度被压缩的高纬瓦片上也不会消失。
    let pixel_deg = pixel_lon.max(pixel_lat);

    let img: RgbaImage = ImageBuffer::from_fn(size, size, |x, y| {
        let lon = bounds.lon_min + (x as f64 + 0.5) / size as f64 * lon_span;
        let lat = lat_top + (lat_bottom - lat_top) * (y as f64 + 0.5) / size as f64;
        Rgba(color_at(lon, lat, pixel_deg))
    });
    img.into_raw()
}

/// 预留给第二阶段的昼夜/蓝色弹珠图层；当前阶段只需要上面的静态回退图。
///
/// 之所以保留：调用方（离线素材管线）需要一个"拿到 `RgbaImage` 而不是裸字节"
/// 的入口，删掉会让那些调用点重新手写转换。
#[allow(dead_code)]
pub fn generate_world_map_rgba(size: u32) -> RgbaImage {
    let raw = generate_world_map(size);
    RgbaImage::from_raw(size, size, raw).expect("generated RGBA dimensions")
}
