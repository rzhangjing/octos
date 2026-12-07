//! 影像来源（参考 CesiumJS 的 `ImageryProvider` 建模）与解码逻辑。
//!
//! [`ImageryKind`] 描述"影像协议"；[`TileSource`] 描述"网络策略"，由它决定
//! 回退链：
//!
//! - `Online`（默认）：OpenStreetMap 栅格瓦片 → 本地目录 → 程序化生成。
//! - `Offline` / `Auto`：本地目录 → 程序化生成（绝不因为网络而阻塞；`Auto` 保留
//!   第一阶段的语义"本地有就用本地"）。
//! - `Procedural`：始终使用程序化生成器。
//!
//! `Single` 没有 URL 模板：启动时只读取（或下载）**一张**图片，缩放到 512² 作为
//! 第 0 层世界底图，再按瓦片范围裁剪。加载失败时世界层静默回退到程序化底图。
//!
//! ## URL 规则
//!
//! | 类型 | 规则 |
//! | --- | --- |
//! | `Xyz` | 模板里替换 `{z}{x}{y}{s}`；`{s}` 在 `a`/`b`/`c` 之间轮换 |
//! | `Tms` | 同上，但 `y` 变成 `2^z - 1 - y` |
//! | `Arcgis` | `{base}/tile/{z}/{y}/{x}`（y 在 x 之前） |
//! | `Wms` | `GetMap`，`BBOX` 为米制 WebMercator（`EPSG:3857`）坐标 |
//! | `Single` | 没有逐瓦片 URL；启动图按瓦片 bbox 裁剪 |
//!
//! WMS 的 bbox 用 `x_min = x/2^z·2πR - πR`、`y_max = πR - y/2^z·2πR`；轴参数在
//! WMS 1.3.0 里是 `CRS`，在 1.1.1 里是 `SRS`。
//!
//! 默认使用在线瓦片，因此一台无法访问 `tile.openstreetmap.org` 的机器会退化为
//! 本地目录或程序化底图，而不是启动失败；传 `--offline`（或 `--procedural`）可以
//! 完全跳过网络。`ureq` 自身不读代理设置，因此 `--proxy`/`EW_GIS_PROXY`、常见的
//! 代理环境变量以及 Windows 每用户代理都会被纳入考虑。
//!
//! ## 边界与不变量
//!
//! - 所有出口（[`Provider::load`]/[`Provider::load_optional`]）都保证成功返回的
//!   `rgba` 长度为 `TILE_SIZE² × 4`，因此调用方无需再次校验尺寸；
//! - 下载有硬上限（单瓦片 8 MiB、单图 32 MiB），避免被异常响应拖垮内存；
//! - `Single` 的源图被限制在 4096×2048，防止一张 4K+ 世界图占用数百 MB。
//!
//! ## 失败语义（两条入口的区别）
//!
//! | 入口 | 在线失败时 | 适用场景 |
//! | --- | --- | --- |
//! | [`Provider::load`] | 回退到程序化瓦片 | 截图/导出（必须有像素） |
//! | [`Provider::load_optional`] | 返回 `None` | 每帧的瓦片请求（可等待重试） |
//!
//! 这个区别是瓦片系统能在网络抖动后自愈的关键：若把临时的程序化替代品当成永久
//! 纹理，那一格就再也不会去取真正的瓦片。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::RgbaImage;
use image::imageops::{self, FilterType};

use crate::gpu::texture::TILE_SIZE;
use crate::math::geo::{EARTH_RADIUS, TileId, tile_bounds};
use crate::tiles::procedural;

/// HTTP 请求的 `User-Agent`。
///
/// 公共瓦片服务要求可识别的 UA（匿名默认 UA 常被直接拒绝），这里带上 crate 名与
/// 用途说明，便于对方在日志里区分流量来源。
const USER_AGENT: &str = "ew_gis/0.1 (EW GIS imagery provider; offline fallback)";

/// 默认底图：OpenStreetMap 栅格瓦片。
///
/// 官方 `tile.openstreetmap.org` 会屏蔽应用流量（从共享地址或机房地址访问会返回
/// 403 "not following the tile usage policy" 页面，并要求应用使用自建瓦片），
/// 因此默认演示指向德国 OSM 社区服务器：同样的制图风格，且能接受适度的抓取速率。
/// 任何超出演示用途的部署都应把 `--tile-url` 指向自建瓦片服务或已授权供应商；
/// 详见 `README.md` 的 "Imagery providers" 一节。
pub const DEFAULT_XYZ_URL: &str = "https://tile.openstreetmap.de/{z}/{x}/{y}.png";
/// 默认 TMS 模板。注意 TMS 的行号自南向北，与 XYZ 相反，因此这里用官方 OSM
/// 域名只是为了展示格式，实际使用时必须换成支持 TMS 编号的服务。
pub const DEFAULT_TMS_URL: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
/// 默认 ArcGIS REST 服务基址（Esri 全球影像）。
///
/// 不带 `/tile/{z}/{y}/{x}` 后缀：后缀由 [`arcgis_url`] 统一拼接，避免用户提供的
/// 基址末尾斜杠造成双斜杠。
pub const DEFAULT_ARCGIS_URL: &str =
    "https://services.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer";
/// WMS 默认返回格式。PNG 才能带透明通道（nodata 区域需要 alpha=0）。
pub const DEFAULT_WMS_FORMAT: &str = "image/png";
/// WMS 默认协议版本。1.3.0 的轴参数是 `CRS`，1.1.1 是 `SRS`。
pub const DEFAULT_WMS_VERSION: &str = "1.3.0";
/// WMS 默认坐标系：WebMercator，与瓦片编号同一套米制坐标。
pub const DEFAULT_WMS_CRS: &str = "EPSG:3857";

/// `π·R`：WebMercator 世界的半宽（米）。
///
/// WebMercator 把 360° 经度映射到 `[-πR, πR]`，并把纬度按 Mercator 投影映射到
/// 同一区间（因此纬度的有效范围只有 ±85.05°）。WMS 的 bbox 与瓦片编号都以它为准。
pub const WEB_MERCATOR_HALF: f64 = std::f64::consts::PI * EARTH_RADIUS;

/// `Xyz` 模板里 `{s}` 可轮换的三个子域。
///
/// 选择规则是 `(x + y) % 3`：相邻瓦片会落到不同子域，从而绕过浏览器/服务端对
/// 单一域名的并发限制（这是 OSM 生态的通行做法）。
const SUBDOMAINS: [&str; 3] = ["a", "b", "c"];

/// `Single` 启动图的宽度上限：超大源图只降采样一次，避免一张 4K+ 世界图在整个
/// 会话里占用数百 MB。
///
/// 4096 是"足够清晰但不会撑爆内存"的折中：4096×2048×4 ≈ 32 MiB，且按瓦片裁剪时
/// z≈10 以上的瓦片仍有足够的源像素。
const MAX_SINGLE_WIDTH: u32 = 4096;
/// `Single` 启动图的高度上限。高度取 2048（等距圆柱世界图的自然比例是 2:1）。
const MAX_SINGLE_HEIGHT: u32 = 2048;

/// 网络策略：决定 [`Provider`] 用哪条回退链取瓦片。
///
/// 三个取值与 [`Provider::load_optional`] 的分支一一对应：改这里的行为会同时改变
/// 启动时的请求节奏（`uses_network`）与失败处理方式。
///
/// 这是一个纯策略枚举，不携带参数；所有具体地址都在 [`ProviderConfig`] 里。
/// `Auto` 与 `Offline` 当前行为相同（都是"本地优先，再程序化"），保留两套拼写是
/// 为了兼容第一阶段的命令行语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSource {
    /// 自动：本地有就用本地，否则程序化。永不访问网络。
    ///
    /// 与 `Offline` 的差别只在语义上：`Auto` 表示"没指定，自己挑最省事的"，
    /// `Offline` 表示"明确要求离线"。两者行为一致是有意为之，以免同一份配置在
    /// 不同版本里产生不同回退顺序。
    Auto,
    /// 在线优先：影像服务 → 本地目录 → 程序化。
    ///
    /// 这是唯一会让工作线程插入请求间隔的取值（见 `Provider::uses_network`），
    /// 也是唯一可能因为网络失败而返回"没有瓦片"的取值。
    Online,
    /// 离线：本地目录 → 程序化。
    Offline,
    /// 只用程序化生成器（无 I/O）。
    Procedural,
}

impl TileSource {
    /// 解析命令行/环境变量里的网络策略名称，无法识别时返回 `None`。
    ///
    /// 别名覆盖了用户可能写出的说法（`http`/`osm` 等同于在线，`local` 等同于
    /// 离线，`none` 等同于程序化），大小写与首尾空白都不敏感。
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" => Some(Self::Auto),
            "online" | "http" | "osm" => Some(Self::Online),
            "offline" | "local" => Some(Self::Offline),
            "procedural" | "proc" | "none" => Some(Self::Procedural),
            _ => None,
        }
    }

    /// 启动日志用的一行描述，直接写出回退链，便于排查"为什么没走在线瓦片"。
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "auto(local→procedural)",
            Self::Online => "online(imagery→local→procedural)",
            Self::Offline => "offline(local→procedural)",
            Self::Procedural => "procedural",
        }
    }
}

/// 影像协议（相当于 CesiumJS 的 `ImageryProvider`）。
///
/// 五种协议覆盖了常见底图来源：OSM 风格 XYZ、TMS、OGC WMS、ArcGIS REST、单图。
/// 其中 `Single` 是唯一没有逐瓦片 URL 的协议——它在启动时把一张图读入内存。
///
/// 每个变体自带构造 URL 所需的全部参数，因此 `url_for` 是纯函数；这也是配置可以
/// 整体替换（`ImageryOptions::apply`）而不需要重建网络栈的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageryKind {
    /// 标准 XYZ（OSM 风格）URL 模板：`{z}`、`{x}`、`{y}`、`{s}`。
    Xyz { url_template: String },
    /// XYZ，但行轴翻转：`{z}/{x}/{2^z-1-y}`。
    Tms { url_template: String },
    /// OGC WMS `GetMap` 请求，按 WebMercator 瓦片 bbox 构造。
    Wms {
        base_url: String,
        layers: String,
        styles: String,
        format: String,
        version: String,
        crs: String,
    },
    /// ArcGIS REST 瓦片端点：`{base}/tile/{z}/{y}/{x}`。
    Arcgis { base_url: String },
    /// 单张世界图：作为第 0 层底图，并按瓦片范围裁剪出每一块瓦片。
    Single { path_or_url: String },
}

impl ImageryKind {
    /// 取对应的命令行标签（用于比较"配置是否换了协议"）。
    pub fn tag(&self) -> ImageryTag {
        match self {
            Self::Xyz { .. } => ImageryTag::Xyz,
            Self::Tms { .. } => ImageryTag::Tms,
            Self::Wms { .. } => ImageryTag::Wms,
            Self::Arcgis { .. } => ImageryTag::Arcgis,
            Self::Single { .. } => ImageryTag::Single,
        }
    }

    /// 协议短名（`xyz`/`tms`/...），用于日志与 HUD。
    pub fn label(&self) -> &'static str {
        self.tag().label()
    }

    /// 某块瓦片的 URL；`Single` 返回 `None`（它裁剪启动图，没有逐瓦片 URL）。
    ///
    /// 纯函数：同样的输入永远得到同样的 URL，因此可以安全地在每个 worker 线程里
    /// 并发调用。
    pub fn url_for(&self, id: TileId) -> Option<String> {
        match self {
            Self::Xyz { url_template } => Some(xyz_url(url_template, id)),
            Self::Tms { url_template } => Some(tms_url(url_template, id)),
            Self::Wms {
                base_url,
                layers,
                styles,
                format,
                version,
                crs,
            } => Some(wms_url(base_url, layers, styles, format, version, crs, id)),
            Self::Arcgis { base_url } => Some(arcgis_url(base_url, id)),
            Self::Single { .. } => None,
        }
    }

    /// 给定标签的默认影像配置（地址填默认值，WMS 的 URL/图层留空待用户补）。
    ///
    /// `Local` 被当作 `Xyz` 处理：它其实是一种网络策略，`ImageryOptions::apply`
    /// 会在更早的分支里把它翻译成 [`TileSource::Offline`]。
    fn default_for(tag: ImageryTag) -> Self {
        match tag {
            ImageryTag::Xyz | ImageryTag::Local => Self::Xyz {
                url_template: DEFAULT_XYZ_URL.to_string(),
            },
            ImageryTag::Tms => Self::Tms {
                url_template: DEFAULT_TMS_URL.to_string(),
            },
            ImageryTag::Wms => Self::Wms {
                base_url: String::new(),
                layers: String::new(),
                styles: String::new(),
                format: DEFAULT_WMS_FORMAT.to_string(),
                version: DEFAULT_WMS_VERSION.to_string(),
                crs: DEFAULT_WMS_CRS.to_string(),
            },
            ImageryTag::Arcgis => Self::Arcgis {
                base_url: DEFAULT_ARCGIS_URL.to_string(),
            },
            ImageryTag::Single => Self::Single {
                path_or_url: String::new(),
            },
        }
    }

    /// 拒绝"每一块瓦片都必然失败"的配置。
    ///
    /// 只检查必需项是否为空（URL 模板、WMS 基址与图层、单图路径），不做网络可达性
    /// 探测——后者应当由运行时回退处理，而不是启动时阻塞。
    fn validate(&self) -> Result<(), String> {
        match self {
            Self::Xyz { url_template } | Self::Tms { url_template } => {
                if url_template.trim().is_empty() {
                    Err("empty tile URL template".to_string())
                } else {
                    Ok(())
                }
            }
            Self::Wms {
                base_url, layers, ..
            } => {
                if base_url.trim().is_empty() {
                    Err("empty WMS base URL (--wms-url)".to_string())
                } else if layers.trim().is_empty() {
                    Err("empty WMS layer list (--wms-layers)".to_string())
                } else {
                    Ok(())
                }
            }
            Self::Arcgis { base_url } => {
                if base_url.trim().is_empty() {
                    Err("empty ArcGIS base URL (--arcgis-url)".to_string())
                } else {
                    Ok(())
                }
            }
            Self::Single { path_or_url } => {
                if path_or_url.trim().is_empty() {
                    Err("empty single-image path (--single-image)".to_string())
                } else {
                    Ok(())
                }
            }
        }
    }
}

/// 影像协议的命令行/环境变量拼写（`--imagery`）。
///
/// 与 [`ImageryKind`] 分开：标签是 `Copy` 的纯枚举，可以出现在参数结构与比较里；
/// 携带 `String` 的 `ImageryKind` 不适合。`Local` 是唯一"不是协议"的取值——它表示
/// 只用本地目录瓦片。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageryTag {
    /// 标准 XYZ（OSM 风格）。
    Xyz,
    /// TMS（行号自南向北）。
    Tms,
    /// OGC WMS。
    Wms,
    /// ArcGIS REST 瓦片服务。
    Arcgis,
    /// 单张世界图。
    Single,
    /// 不是影像协议：只用本地目录里的瓦片。
    ///
    /// 它会被翻译成 `TileSource::Offline` 且**不**改变协议，因此 `--imagery local`
    /// 之后仍然保留原有的 XYZ/WMS 设置。
    Local,
}

impl ImageryTag {
    /// 解析标签名，无法识别时返回 `None`（调用方据此保留原配置并告警）。
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "xyz" | "osm" | "http" => Some(Self::Xyz),
            "tms" => Some(Self::Tms),
            "wms" => Some(Self::Wms),
            "arcgis" | "esri" | "arcgis-rest" => Some(Self::Arcgis),
            "single" | "image" | "single-image" => Some(Self::Single),
            "local" | "offline" | "dir" => Some(Self::Local),
            _ => None,
        }
    }

    /// 稳定的小写短名，用于日志、`--imagery` 回显与配置比较。
    pub fn label(self) -> &'static str {
        match self {
            Self::Xyz => "xyz",
            Self::Tms => "tms",
            Self::Wms => "wms",
            Self::Arcgis => "arcgis",
            Self::Single => "single",
            Self::Local => "local",
        }
    }
}

/// 从命令行收集来的 URL/协议覆盖项。
///
/// 环境变量走同一个类型，因此两条路径共享**一条**优先级规则：后写者胜。全部字段
/// 都是 `Option`，`None` 表示"不覆盖"，空字符串也会被 [`pick`] 过滤掉，所以
/// `--wms-url ""` 不会把默认值清空。
#[derive(Clone, Debug, Default)]
pub struct ImageryOptions {
    /// 影像协议标签；`None` 表示保持当前协议。
    pub kind: Option<ImageryTag>,
    /// XYZ 模板覆盖。
    pub tile_url: Option<String>,
    /// TMS 模板覆盖。
    pub tms_url: Option<String>,
    /// WMS 服务地址覆盖。
    pub wms_url: Option<String>,
    /// WMS 图层列表覆盖（逗号分隔，发送前会做查询编码）。
    pub wms_layers: Option<String>,
    /// WMS 样式列表覆盖（可为空，表示服务端默认样式）。
    pub wms_styles: Option<String>,
    /// WMS 返回格式覆盖。
    pub wms_format: Option<String>,
    /// WMS 协议版本覆盖（决定用 `CRS` 还是 `SRS`）。
    pub wms_version: Option<String>,
    /// WMS 坐标系覆盖。
    pub wms_crs: Option<String>,
    /// ArcGIS 服务基址覆盖。
    pub arcgis_url: Option<String>,
    /// 单图路径/URL 覆盖。
    pub single_image: Option<String>,
}

impl ImageryOptions {
    /// 从 `EW_GIS_*` 环境变量读取覆盖项。
    ///
    /// 未知的 `EW_GIS_IMAGERY` 只告警并保留当前协议（返回 `None`），因为启动脚本
    /// 拼错协议名时"用默认底图继续跑"比"直接失败"更有用。
    pub fn from_env() -> Self {
        let read = |name: &str| std::env::var(name).ok();
        let kind = read("EW_GIS_IMAGERY").and_then(|value| match ImageryTag::parse(&value) {
            Some(tag) => Some(tag),
            None => {
                log::warn!("unknown EW_GIS_IMAGERY={value:?}; keeping the current imagery");
                None
            }
        });
        Self {
            kind,
            tile_url: read("EW_GIS_TILE_URL"),
            tms_url: read("EW_GIS_TMS_URL"),
            wms_url: read("EW_GIS_WMS_URL"),
            wms_layers: read("EW_GIS_WMS_LAYERS"),
            wms_styles: read("EW_GIS_WMS_STYLES"),
            wms_format: read("EW_GIS_WMS_FORMAT"),
            wms_version: read("EW_GIS_WMS_VERSION"),
            wms_crs: read("EW_GIS_WMS_CRS"),
            arcgis_url: read("EW_GIS_ARCGIS_URL"),
            single_image: read("EW_GIS_SINGLE_IMAGE"),
        }
    }

    /// 把这些覆盖项就地应用到 provider 配置上。
    ///
    /// 顺序很重要：先处理 `kind`（可能整体替换协议，从而重置该协议的默认地址），
    /// 再按当前协议逐字段套用 URL 覆盖。`ImageryTag::Local` 是特例——它是网络策略
    /// 而非协议，因此只改 `source` 并立即返回，不触碰 `imagery`。
    pub fn apply(&self, config: &mut ProviderConfig) {
        // 先处理协议：换协议会重置该协议的默认地址，之后的 URL 覆盖才有意义。
        if let Some(tag) = self.kind {
            match tag {
                // `local` 是瓦片来源策略，不是影像协议，因此只改 `source` 就返回。
                ImageryTag::Local => {
                    config.source = TileSource::Offline;
                    return;
                }
                other => {
                    // 只在协议**变化**时重置：重复传同一个 `--imagery xyz` 不应该
                    // 把用户已经设置的 `--tile-url` 清掉。
                    if other != config.imagery.tag() {
                        config.imagery = ImageryKind::default_for(other);
                    }
                }
            }
        }

        let imagery = match &config.imagery {
            ImageryKind::Xyz { url_template } => ImageryKind::Xyz {
                url_template: pick(&self.tile_url).unwrap_or_else(|| url_template.clone()),
            },
            ImageryKind::Tms { url_template } => ImageryKind::Tms {
                url_template: pick(&self.tms_url).unwrap_or_else(|| url_template.clone()),
            },
            ImageryKind::Wms {
                base_url,
                layers,
                styles,
                format,
                version,
                crs,
            } => ImageryKind::Wms {
                base_url: pick(&self.wms_url).unwrap_or_else(|| base_url.clone()),
                layers: pick(&self.wms_layers).unwrap_or_else(|| layers.clone()),
                styles: pick(&self.wms_styles).unwrap_or_else(|| styles.clone()),
                format: pick(&self.wms_format).unwrap_or_else(|| format.clone()),
                version: pick(&self.wms_version).unwrap_or_else(|| version.clone()),
                crs: pick(&self.wms_crs).unwrap_or_else(|| crs.clone()),
            },
            ImageryKind::Arcgis { base_url } => ImageryKind::Arcgis {
                base_url: pick(&self.arcgis_url).unwrap_or_else(|| base_url.clone()),
            },
            ImageryKind::Single { path_or_url } => ImageryKind::Single {
                path_or_url: pick(&self.single_image).unwrap_or_else(|| path_or_url.clone()),
            },
        };
        config.imagery = imagery;
    }
}

/// 把覆盖值规整成"有效覆盖"：去空白、丢空串，其余转成 `String`。
///
/// 它的存在让 `--wms-url ""` 之类的空参数等价于"不覆盖"，而不是把默认地址清空
/// 导致后续 `resolve_imagery` 回退到 XYZ。
///
/// 这样 `apply` 里就能统一用 `pick(&x).unwrap_or_else(|| previous.clone())`，
/// 不必在每个分支重复判断空字符串。
fn pick(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// 把代理设置规整成 `ureq::Proxy::new` 能接受的形式。
///
/// 接受三种写法：
/// - 裸 `host:port`（补上 `http://`）；
/// - `http://…` 这样的完整 URL（去掉尾部斜杠）；
/// - Windows 的按协议格式 `http=127.0.0.1:7893;https=127.0.0.1:7893`，其中
///   **优先取 `https` 项**，因为瓦片 URL 全是 HTTPS。
///
/// 空串与仅含引号的串返回 `None`（表示"没有配置代理"），避免构造出非法代理对象。
fn normalize_proxy(value: &str) -> Option<String> {
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return None;
    }
    if value.contains('=') {
        let mut http = None;
        let mut https = None;
        // Windows 的按协议格式：`http=host:port;https=host:port`。
        // 没有 `=` 的片段直接跳过（容忍末尾多余的分号）。
        for part in value.split(';') {
            let Some((scheme, address)) = part.split_once('=') else {
                continue;
            };
            match scheme.trim().to_ascii_lowercase().as_str() {
                "https" => https = Some(address.trim().to_string()),
                "http" => http = Some(address.trim().to_string()),
                _ => {}
            }
        }
        // 优先 https：瓦片 URL 全是 HTTPS，用 http 代理通常会被拒绝。
        return normalize_proxy(&https.or(http)?);
    }
    if value.contains("://") {
        // 去掉尾部斜杠：`ureq::Proxy::new` 不期望它，带着也容易拼出 `//`。
        return Some(value.trim_end_matches('/').to_string());
    }
    // 裸 `host:port` 补上 `http://`，这是系统设置里最常见的写法。
    Some(format!("http://{value}"))
}

/// 探测瓦片抓取用的代理：先看 `HTTPS_PROXY` 一类环境变量，再看 Windows 的
/// 每用户设置。
///
/// 探测失败返回 `None`（直连），不会阻止启动：代理只是"可能让在线底图能用"的
/// 增强项，而不是必需品。
///
/// `ureq` 两者都不读；如果没有这段逻辑，一台只能通过代理上网的机器会静默退化成
/// 程序化底图（用户只会看到"在线底图不加载"，很难联想到代理）。
///
/// 变量顺序经过考虑：`HTTPS_PROXY` 优先于 `HTTP_PROXY`，因为瓦片走 HTTPS；大写
/// 与小写都检查，兼容不同平台的约定。
fn detect_proxy() -> Option<String> {
    for name in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        if let Ok(value) = std::env::var(name) {
            if let Some(proxy) = normalize_proxy(&value) {
                return Some(proxy);
            }
        }
    }
    #[cfg(windows)]
    if let Some(proxy) = windows_proxy() {
        return Some(proxy);
    }
    None
}

/// 读取 Windows 每用户代理设置
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`。
///
/// 先查 `ProxyEnable`（`0x1` 或 `1` 才算启用），再读 `ProxyServer` 并交给
/// [`normalize_proxy`]。用 `reg query` 子进程而不是注册表 API，是为了不引入额外
/// 的 Windows 依赖；代价是每次启动多一次进程创建（只在启动时发生一次）。
#[cfg(windows)]
fn windows_proxy() -> Option<String> {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let enabled = reg_query(KEY, "ProxyEnable")?;
    let enabled = enabled.trim();
    if enabled != "0x1" && enabled != "1" {
        return None;
    }
    let server = reg_query(KEY, "ProxyServer")?;
    normalize_proxy(&server)
}

/// 用 `reg query` 读取一个注册表字符串值，失败时返回 `None`。
///
/// 失败原因（键不存在、权限不足、`reg` 不可用）在这里都被折叠成 `None`：调用方只
/// 关心"有没有可用代理"，不关心具体哪种失败。
///
/// 解析方式是"找到以值名开头的那一行，取最后一个空白分隔的字段"——`reg query`
/// 的输出形如 `    ProxyServer    REG_SZ    127.0.0.1:7893`。这种解析对类型名
/// （`REG_SZ`/`REG_EXPAND_SZ`）不敏感，因此两种类型都能读。
#[cfg(windows)]
fn reg_query(key: &str, name: &str) -> Option<String> {
    let output = std::process::Command::new("reg")
        .args(["query", key, "/v", name])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with(name))?;
    // `    ProxyServer    REG_SZ    127.0.0.1:7893`
    line.split_whitespace().last().map(str::to_string)
}

/// 瓦片来源的完整配置：网络策略 + 影像协议 + 本地目录布局 + 超时与代理。
///
/// 这个结构是 `Clone` 的，因为每个 worker 线程共享同一个 `Arc<Provider>`，而
/// 重建 provider（例如切换 `--single-image`）时需要保留旧配置做差异比较。
///
/// 不变量：`template` 用 `{z}/{x}/{y}` 占位符描述本地目录布局；`imagery` 在
/// [`Self::resolve_imagery`] 之后必定是"至少可能成功"的配置。
#[derive(Clone, Debug)]
pub struct ProviderConfig {
    /// 网络策略（在线/离线/程序化）。
    pub source: TileSource,
    /// 影像协议及其参数。
    pub imagery: ImageryKind,
    /// 本地瓦片树的根目录。
    pub tile_dir: PathBuf,
    /// 本地瓦片树的路径模板（相对于 `tile_dir`）。
    pub template: String,
    /// 单次网络操作的超时（连接/读取/写入共用）。
    pub timeout: Duration,
    /// 瓦片抓取用的 HTTP 代理，来源依次为 `--proxy`、`EW_GIS_PROXY`、常见代理
    /// 环境变量、Windows 每用户代理。
    pub proxy: Option<String>,
}

impl Default for ProviderConfig {
    /// 默认配置：在线 OSM XYZ 瓦片、本地目录 `assets/tiles`、7 秒超时、无代理。
    ///
    /// 默认选在线是刻意的：没有影像的态势显示看起来像调试视图，而本地目录与程序化
    /// 底图都应当由用户显式要求。`CARGO_MANIFEST_DIR` 让默认目录相对 crate 根，
    /// 因此从任意工作目录启动都能找到素材。
    fn default() -> Self {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        Self {
            // OSM 栅格瓦片是默认底图：没有影像的态势显示像调试视图，而其他来源
            // （本地目录、程序化）都必须显式请求。
            source: TileSource::Online,
            imagery: ImageryKind::default_for(ImageryTag::Xyz),
            tile_dir: manifest.join("assets/tiles"),
            template: "{z}/{x}/{y}.png".to_string(),
            timeout: Duration::from_secs(7),
            proxy: None,
        }
    }
}

impl ProviderConfig {
    /// 从环境变量构建配置。
    ///
    /// 覆盖项会合并，但**故意**暂不校验：调用方可能还要套用命令行选项（它们才能
    /// 补上 URL 或图层列表），因此必须最后才调用 [`Self::resolve_imagery`]。
    /// 这个两步顺序保证了"环境变量给出协议、命令行补上端点"的组合能成立。
    ///
    /// 超时会被钳制到 `[250 ms, 60 s]`：过小的值会让每次请求必然超时，过大的值
    /// 会让关闭流程卡在网络等待上。
    pub fn from_env() -> Self {
        let mut config = Self::default();
        if let Ok(value) = std::env::var("EW_GIS_TILE_SOURCE") {
            if let Some(source) = TileSource::parse(&value) {
                config.source = source;
            } else {
                log::warn!("unknown EW_GIS_TILE_SOURCE={value:?}; keeping auto");
            }
        }
        if let Ok(dir) = std::env::var("EW_GIS_TILE_DIR") {
            config.tile_dir = PathBuf::from(dir);
        }
        // 本地目录模板直接覆盖：它是路径而不是 URL，空值会退化成"目录本身"，
        // 因此这里不做 `pick` 过滤（由 `local_path` 的 `join` 语义兜底）。
        if let Ok(template) = std::env::var("EW_GIS_TILE_TEMPLATE") {
            config.template = template;
        }
        if let Ok(timeout) = std::env::var("EW_GIS_TILE_TIMEOUT_MS") {
            if let Ok(ms) = timeout.parse::<u64>() {
                config.timeout = Duration::from_millis(ms.clamp(250, 60_000));
            }
        }
        config.proxy = std::env::var("EW_GIS_PROXY")
            .ok()
            .as_deref()
            .and_then(normalize_proxy)
            .or_else(detect_proxy);
        ImageryOptions::from_env().apply(&mut config);
        config
    }

    /// 链式设置网络策略（命令行 `--offline` 等走这里）。
    pub fn with_source(mut self, source: TileSource) -> Self {
        self.source = source;
        self
    }

    /// 链式设置代理；无法规整的值会被忽略，保留原有代理不变。
    ///
    /// 这样 `--proxy ""` 或拼错的地址不会清掉已经探测到的系统代理。
    pub fn with_proxy(mut self, proxy: Option<String>) -> Self {
        if let Some(proxy) = proxy.as_deref().and_then(normalize_proxy) {
            self.proxy = Some(proxy);
        }
        self
    }

    /// 影像协议的最终校验：对"永远取不到瓦片"的配置（WMS 缺 URL/图层、单图路径
    /// 为空、模板为空）回退到默认 XYZ provider，而不是让每一次请求都失败。
    ///
    /// 必须在**最后一个**覆盖项应用之后调用。之所以选择回退而不是报错：底图缺失
    /// 会让整个视图不可用，而回退至少能画出 OSM。
    pub fn resolve_imagery(&mut self) {
        if let Err(reason) = self.imagery.validate() {
            log::warn!("{reason}; falling back to XYZ ({DEFAULT_XYZ_URL})");
            self.imagery = ImageryKind::Xyz {
                url_template: DEFAULT_XYZ_URL.to_string(),
            };
        }
    }

    /// 启动日志用的一行描述：协议 + 网络策略（例如
    /// `xyz (online(imagery→local→procedural))`）。
    pub fn label(&self) -> String {
        format!("{} ({})", self.imagery.label(), self.source.label())
    }

    /// 本地瓦片树的绝对路径：把 `{z}/{x}/{y}`（以及 `{s}`，固定为 `a`）替换进
    /// `template`，再拼到 `tile_dir` 上。
    ///
    /// `{s}` 在本地没有子域概念，统一取 `a`：这样从网上下载的瓦片树可以直接复用，
    /// 不必为 `a.` 前缀单独建目录。
    fn local_path(&self, id: TileId) -> PathBuf {
        let relative = self
            .template
            .replace("{z}", &id.z.to_string())
            .replace("{x}", &id.x.to_string())
            .replace("{y}", &id.y.to_string())
            .replace("{s}", "a");
        self.tile_dir.join(relative)
    }
}

/// 替换 `{z}`、`{x}`、`{y}` 与 `{s}`（在 `a`/`b`/`c` 之间轮换）。
///
/// 没有任何占位符时原样返回模板：那表示"所有瓦片都取同一个 URL"（单张世界图用
/// 固定 URL 的合法写法）。
pub fn xyz_url(template: &str, id: TileId) -> String {
    expand_template(template, id.z, id.x, id.y)
}

/// TMS 编号：行号自南边缘起算，因此要翻转 XYZ 的行号（`2^z − 1 − y`）。
///
/// 这个变换是对合的：对结果再做一次就回到 `y`，因此同一个函数既能用于"XYZ → TMS"
/// 也能用于反向换算。
///
/// 两处 `saturating_sub` 保证 `z=0` 与越界输入都返回 0 而不是下溢成 `u32::MAX`。
pub fn tms_y(z: u32, y: u32) -> u32 {
    let count = TileId::count(z);
    count.saturating_sub(1).saturating_sub(y)
}

/// TMS 瓦片 URL：与 [`xyz_url`] 相同，但行号经 [`tms_y`] 翻转。
pub fn tms_url(template: &str, id: TileId) -> String {
    expand_template(template, id.z, id.x, tms_y(id.z, id.y))
}

/// 三个模板函数共用的替换实现。
///
/// 子域按 `(x + y) % 3` 选取：相邻瓦片落到不同子域，可以绕过对单个域名的并发限制。
/// 用 `str::replace` 而不是正则：模板里只有固定占位符，替换是 O(n) 且无编译开销。
fn expand_template(template: &str, z: u32, x: u32, y: u32) -> String {
    let subdomain = SUBDOMAINS[(x as usize + y as usize) % SUBDOMAINS.len()];
    template
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string())
        .replace("{s}", subdomain)
}

/// ArcGIS REST 瓦片的地址是 `{z}/{y}/{x}`（行在列之前）。
///
/// 注意与 XYZ 的 `{z}/{x}/{y}` 相反，这是 Esri 的约定；`trim_end_matches('/')`
/// 防止用户基址末尾的斜杠造成 `//tile`。
pub fn arcgis_url(base_url: &str, id: TileId) -> String {
    format!(
        "{}/tile/{}/{}/{}",
        base_url.trim_end_matches('/'),
        id.z,
        id.y,
        id.x
    )
}

/// 一块瓦片的 WebMercator 包围盒（米）：`[minx, miny, maxx, maxy]`。
///
/// 顺序是 WMS `BBOX` 参数要求的标准顺序（x 先、y 后，各自最小在前），因此调用方
/// 可以直接按索引拼进 URL，不必再排序。
///
/// 世界宽 `2πR` 被均分成 `2^z` 段；x 从西向东增长，y 从北向南递减（因而 `max_y`
/// 用 `y`、`min_y` 用 `y+1`）。复杂度 O(1)。
pub fn wms_bbox(id: TileId) -> [f64; 4] {
    let count = TileId::count(id.z) as f64;
    let span = 2.0 * WEB_MERCATOR_HALF / count;
    let min_x = id.x as f64 * span - WEB_MERCATOR_HALF;
    let max_x = (id.x as f64 + 1.0) * span - WEB_MERCATOR_HALF;
    let max_y = WEB_MERCATOR_HALF - id.y as f64 * span;
    let min_y = WEB_MERCATOR_HALF - (id.y as f64 + 1.0) * span;
    [min_x, min_y, max_x, max_y]
}

/// 为一块 WebMercator 瓦片构造 WMS 1.3.0/1.1.1 的 `GetMap` URL。
///
/// 轴参数随版本变化：1.3.0 用 `CRS`，更早的版本用 `SRS`。空字符串的
/// version/crs/format 会回退到文档化的默认值（而不是发出非法请求）。
///
/// `base_url` 已经带 `?` 时用 `&` 续接查询串，否则用 `?`——否则会得到
/// `...?map=global?SERVICE=...` 这种被服务端解析成单个参数的 URL。
#[allow(clippy::too_many_arguments)]
pub fn wms_url(
    base_url: &str,
    layers: &str,
    styles: &str,
    format: &str,
    version: &str,
    crs: &str,
    id: TileId,
) -> String {
    let bbox = wms_bbox(id);
    let version = if version.trim().is_empty() {
        DEFAULT_WMS_VERSION
    } else {
        version.trim()
    };
    let crs = if crs.trim().is_empty() {
        DEFAULT_WMS_CRS
    } else {
        crs.trim()
    };
    let format = if format.trim().is_empty() {
        DEFAULT_WMS_FORMAT
    } else {
        format.trim()
    };
    // WMS 1.3.0 起轴参数改名为 `CRS`（1.1.1 及更早用 `SRS`）。写错会让服务端
    // 忽略坐标系并返回一片空白。
    let axis = if version.starts_with("1.3") {
        "CRS"
    } else {
        "SRS"
    };
    // 基址已带查询串（例如 `?map=global`）时必须用 `&` 续接，否则服务端会把
    // `?SERVICE=...` 当成第一个查询参数值的一部分。
    let separator = if base_url.contains('?') { '&' } else { '?' };
    format!(
        "{base}{separator}SERVICE=WMS&VERSION={version}&REQUEST=GetMap&LAYERS={layers}\
         &STYLES={styles}&FORMAT={format}&TRANSPARENT=TRUE&{axis}={crs}\
         &WIDTH={TILE_SIZE}&HEIGHT={TILE_SIZE}\
         &BBOX={min_x:.3},{min_y:.3},{max_x:.3},{max_y:.3}",
        base = base_url.trim(),
        layers = encode_query_value(layers),
        styles = encode_query_value(styles),
        format = encode_query_value(format),
        crs = encode_query_value(crs),
        min_x = bbox[0],
        min_y = bbox[1],
        max_x = bbox[2],
        max_y = bbox[3],
    )
}

/// 最小化的查询值编码：足以处理带空格的图层名，以及会切断查询串的分隔符。
///
/// 不做完整百分号编码的另一个理由：`encode_query_value` 的输出会被直接拼进
/// `format!`，若把 `:` 也编码成 `%3A`，部分老服务端会拒绝该图层名。
///
/// 只转义 `%`、空格、`&`、`#`、`+`、`?` 六个字符——这些是"不编码就会改变 URL
/// 语义"的最小集合。不做完整百分号编码是刻意的：完整的编码会把 `:`（WMS 图层名
/// 里的命名空间分隔符）也转义，而多数服务端期望它保持原样。
fn encode_query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for character in value.trim().chars() {
        match character {
            ' ' => encoded.push_str("%20"),
            '%' => encoded.push_str("%25"),
            '&' => encoded.push_str("%26"),
            '#' => encoded.push_str("%23"),
            '+' => encoded.push_str("%2B"),
            '?' => encoded.push_str("%3F"),
            other => encoded.push(other),
        }
    }
    encoded
}

/// 一块瓦片像素的实际来源，用于日志、统计与"来源切换"判断。
///
/// 与 [`TileSource`] 不同：后者是配置里的策略，前者是某次请求真正命中的分支。
/// 把两者分开才能解释"配置成在线、实际拿到的是程序化"这种回退情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileOrigin {
    /// 来自网络影像服务。
    Online,
    /// 来自本地瓦片树（或 `Single` 启动图，它是本地/在线读取的）。
    Local,
    /// 由程序化生成器现画。
    Procedural,
}

impl TileOrigin {
    /// 稳定的小写短名，用于日志与 HUD。
    pub fn label(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Local => "local",
            Self::Procedural => "procedural",
        }
    }
}

/// 一块已就绪、可直接上传的瓦片像素。
///
/// 不变量：`rgba.len()` 恒为 `TILE_SIZE × TILE_SIZE × 4`（512×512×4 = 1 MiB），
/// 所有构造路径都通过 `decode_resize`/`procedural` 保证这一点；因此
/// `TileArray::upload` 的尺寸校验只是防御性的。
pub struct TileImage {
    /// 512×512 RGBA8 像素，逐行排列。
    pub rgba: Vec<u8>,
    /// 像素来源。
    pub origin: TileOrigin,
}

/// 已解码的 `Single` 源图，保留下来做逐瓦片裁剪。
///
/// 同时保存原图（用于裁剪，尽量保留分辨率）与 512² 的世界底图（用于第 0 层）：
/// 前者按瓦片范围裁剪后重采样，后者是整幅降采样。两者都常驻内存，因此源图被限制
/// 在 4096×2048（约 32 MiB）。
struct SingleBase {
    /// 原始（可能已降采样到上限的）源图。
    image: RgbaImage,
    /// 512×512×4 的世界底图字节，直接上传到图集第 0 层。
    world: Vec<u8>,
    /// 源图来源，会原样传给由它裁剪出的瓦片。
    origin: TileOrigin,
}

/// 瓦片来源的统一入口：持有 HTTP 代理池、配置，以及可选的单图基座。
///
/// 一个 `Provider` 对应一份配置；切换影像协议意味着重建 provider（以及重建
/// `TileSystem` 的图集），因为已上传的瓦片来自旧来源，混用会得到拼接错误的地图。
///
/// 线程安全：`ureq::Agent` 内部自带连接池且支持并发，`SingleBase` 只读，因此
/// `Provider` 可以放进 `Arc` 供多个 worker 线程同时调用（这正是 `TileWorker`
/// 的做法）。
///
/// 不变量：`single.is_some()` 当且仅当配置是 `Single` 且启动图加载成功。
pub struct Provider {
    /// 构造时的完整配置（只读）。
    config: ProviderConfig,
    /// 复用的 HTTP agent：连接池、超时与 UA 都在这里配置一次。
    agent: ureq::Agent,
    /// `Single` 协议的启动图；其他协议恒为 `None`。
    single: Option<SingleBase>,
}

impl Provider {
    /// 构造 provider，并在需要时加载 `Single` 启动图。
    ///
    /// 代理解析失败只告警并继续（不带代理），因为"能直连就当没配代理"比"启动
    /// 失败"更合理。`Single` 的加载失败同样只告警：世界层会退回程序化底图，
    /// 而不是让整个瓦片系统不可用。
    ///
    /// 启动图会被缩放到 512² 作为第 0 层；原图另存一份用于逐瓦片裁剪。
    pub fn new(config: ProviderConfig) -> Self {
        let mut builder = ureq::AgentBuilder::new()
            .timeout_connect(config.timeout)
            .timeout_read(config.timeout)
            .timeout_write(config.timeout)
            .user_agent(USER_AGENT);
        if let Some(proxy) = config.proxy.as_deref() {
            match ureq::Proxy::new(proxy) {
                Ok(parsed) => {
                    log::info!("imagery proxy {proxy}");
                    builder = builder.proxy(parsed);
                }
                Err(error) => {
                    log::warn!("ignoring imagery proxy {proxy:?}: {error}");
                }
            }
        }
        let agent = builder.build();
        let single = match &config.imagery {
            ImageryKind::Single { path_or_url } if !path_or_url.trim().is_empty() => {
                match load_single_source(path_or_url, &agent) {
                    Ok((image, origin)) => {
                        let world =
                            imageops::resize(&image, TILE_SIZE, TILE_SIZE, FilterType::Triangle)
                                .into_raw();
                        log::info!(
                            "single imagery {} loaded ({}x{}), world base {}x{}",
                            path_or_url,
                            image.width(),
                            image.height(),
                            TILE_SIZE,
                            TILE_SIZE
                        );
                        Some(SingleBase {
                            image,
                            world,
                            origin,
                        })
                    }
                    Err(error) => {
                        log::warn!(
                            "single imagery {path_or_url} failed: {error}; \
                             the world base falls back to the procedural map"
                        );
                        None
                    }
                }
            }
            _ => None,
        };
        Self {
            config,
            agent,
            single,
        }
    }

    /// 只读访问配置（启动日志与测试用）。
    ///
    /// 返回引用而不是克隆：配置里的 `PathBuf`/`String` 不少，而调用方只读，没必要为
    /// 打一行日志复制一份。
    pub fn config(&self) -> &ProviderConfig {
        &self.config
    }

    /// provider 提供的启动世界图（第 0 层）；`None` 表示调用方应使用程序化世界
    /// 底图。
    ///
    /// 返回的是克隆而不是引用：调用方（`TileSystem::new`）需要把它交给
    /// `TileArray::new` 并可能写盘，而且随后就不再需要，因此复制一次 1 MiB 比
    /// 引入生命周期参数更简单。
    pub fn world_image(&self) -> Option<Vec<u8>> {
        self.single.as_ref().map(|base| base.world.clone())
    }

    /// 取一块瓦片，**保证**成功（最终兜底到程序化生成）。
    ///
    /// 适合截图/离线导出这类"必须有像素"的调用场景。生产路径请用
    /// [`Self::load_optional`]：它在在线抓取失败时返回 `None`，从而避免把临时的
    /// 程序化替代品当成永久纹理。三条分支与 [`TileSource`] 一一对应。
    pub fn load(&self, id: TileId) -> TileImage {
        match self.config.source {
            TileSource::Procedural => self.procedural(id),
            TileSource::Offline | TileSource::Auto => match self.single_tile(id) {
                Some(image) => image,
                None => self.local_then_procedural(id),
            },
            TileSource::Online => match self.config.imagery.url_for(id) {
                Some(url) => match self.fetch_url(&url, id) {
                    Some(image) => image,
                    None => self.local_then_procedural(id),
                },
                None => self
                    .single_tile(id)
                    .unwrap_or_else(|| self.local_then_procedural(id)),
            },
        }
    }

    /// 瓦片请求是否可能访问网络——也就是是否需要限流与重试，而不是本地生成。
    ///
    /// `TileWorker` 用它决定是否插入 60 ms 的请求间隔：对程序化/本地来源加节流
    /// 只会白白拖慢加载。
    pub fn uses_network(&self) -> bool {
        matches!(self.config.source, TileSource::Online)
    }

    /// 工作线程的生产入口：与 [`Provider::load`] 不同，在线抓取失败时返回
    /// `None`，而不是返回程序化瓦片。
    ///
    /// 理由：把生成器当作 403/429/超时的替代品，会让那块替代品被当成该格子的
    /// **永久**纹理上传，于是格子再也无法恢复，放大后视图会长期停留在"OSM 与旧
    /// 程序化底图的补丁拼贴"状态。返回 `None` 让场景继续绘制父级瓦片（或第 0 层
    /// 世界底图），并让系统稍后重试。
    ///
    /// 离线类型仍保留程序化兜底：不涉及网络时没有什么可等待的。
    ///
    /// 三条策略的实际顺序：
    /// - `Procedural`：直接生成；
    /// - `Offline`/`Auto`：`Single` 裁剪 → 本地文件 → 程序化；
    /// - `Online`：URL 抓取 → `Single` 裁剪 → 本地文件；全失败则 `None`。
    pub fn load_optional(&self, id: TileId) -> Option<TileImage> {
        match self.config.source {
            TileSource::Procedural => Some(self.procedural(id)),
            TileSource::Offline | TileSource::Auto => Some(
                self.single_tile(id)
                    .or_else(|| self.local_tile(id))
                    .unwrap_or_else(|| self.procedural(id)),
            ),
            TileSource::Online => self
                .config
                .imagery
                .url_for(id)
                .and_then(|url| self.fetch_url(&url, id))
                .or_else(|| self.single_tile(id))
                .or_else(|| self.local_tile(id)),
        }
    }

    /// 抓取并解码一个瓦片 URL；任何一步失败都返回 `None`。
    ///
    /// 关键边界：
    /// - 只接受 2xx：3xx 不自动跟随到"登录页"，4xx/5xx 直接失败；
    /// - 响应体最多读 8 MiB（`.take(...)`），防止异常服务端把内存撑爆；
    /// - 空响应视为失败（有些代理会返回 200 + 空体）；
    /// - 解码失败只告警：一张坏图不应该中断整批瓦片。
    ///
    /// 用闭包包住"取字节"是为了让 `?` 能统一落到同一个 `Result`，再在下面统一
    /// 记录日志，避免每个错误点都写一遍 `log::warn!`。
    fn fetch_url(&self, url: &str, id: TileId) -> Option<TileImage> {
        let result = (|| -> Result<Vec<u8>, String> {
            let response = self
                .agent
                .get(url)
                .set("Accept", "image/png,image/jpeg,image/webp,image/*;q=0.8")
                .call()
                .map_err(|error| error.to_string())?;
            // 只接受 2xx：`ureq` 对 3xx 会跟随跳转，但对 4xx/5xx 返回错误或
            // 非 2xx 状态，这里再兜一层，避免把错误页当瓦片解码。
            let status = response.status();
            if !(200..300).contains(&status) {
                return Err(format!("HTTP {status}"));
            }
            // 64 KiB 只是初始容量（多数瓦片 10~40 KiB）；上限由下面的 `take` 控制。
            let mut bytes = Vec::with_capacity(64 * 1024);
            response
                .into_reader()
                .take(8 * 1024 * 1024)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            if bytes.is_empty() {
                return Err("empty response".to_string());
            }
            Ok(bytes)
        })();

        match result {
            Ok(bytes) => match decode_resize(&bytes) {
                Ok(rgba) => {
                    log::debug!("online tile {:?} loaded ({} bytes)", id, bytes.len());
                    Some(TileImage {
                        rgba,
                        origin: TileOrigin::Online,
                    })
                }
                Err(error) => {
                    log::warn!("online tile {:?} decode failed: {error}", id);
                    None
                }
            },
            Err(error) => {
                log::warn!("online tile {:?} failed ({url}): {error}", id);
                None
            }
        }
    }

    /// 把启动图按瓦片的地理范围裁剪出来（假设源图是等距圆柱投影，这与 Cesium
    /// 单图 provider 的简化一致）。
    ///
    /// UV 到像素的换算使用 `floor`/`ceil`：向外取整保证裁剪结果完全覆盖瓦片范围
    /// （宁可多几个像素，也不要出现半像素宽的透明边）。`saturating_sub` 与 `min`
    /// 把裁剪矩形限制在图内，避免 `crop_imm` 越界 panic；最后再重采样到 512²。
    fn single_tile(&self, id: TileId) -> Option<TileImage> {
        let base = self.single.as_ref()?;
        let bounds = tile_bounds(id);
        let (width, height) = base.image.dimensions();
        let width_f = width.max(1) as f64;
        let height_f = height.max(1) as f64;
        // 经纬度 → 源图 UV（等距圆柱假设）。`v` 自北向下，与图像行号同向。
        let u0 = ((bounds.lon_min + 180.0) / 360.0).clamp(0.0, 1.0);
        let u1 = ((bounds.lon_max + 180.0) / 360.0).clamp(0.0, 1.0);
        let v0 = ((90.0 - bounds.lat_max) / 180.0).clamp(0.0, 1.0);
        let v1 = ((90.0 - bounds.lat_min) / 180.0).clamp(0.0, 1.0);
        let x0 = (u0 * width_f).floor() as u32;
        let x1 = ((u1 * width_f).ceil() as u32).min(width);
        let y0 = (v0 * height_f).floor() as u32;
        let y1 = ((v1 * height_f).ceil() as u32).min(height);
        // 向外取整后的裁剪框至少 1 像素宽高；再把原点往回压，保证
        // `x0 + crop_width <= width`，否则 `crop_imm` 会越界。
        let crop_width = x1.saturating_sub(x0).max(1).min(width);
        let crop_height = y1.saturating_sub(y0).max(1).min(height);
        let x0 = x0.min(width - crop_width);
        let y0 = y0.min(height - crop_height);
        let crop = imageops::crop_imm(&base.image, x0, y0, crop_width, crop_height).to_image();
        // 裁剪结果尺寸随瓦片层级变化，必须重采样到图集层尺寸（512²）才能上传。
        let rgba = imageops::resize(&crop, TILE_SIZE, TILE_SIZE, FilterType::Triangle).into_raw();
        Some(TileImage {
            rgba,
            origin: base.origin,
        })
    }

    /// 离线策略的兜底链：本地文件优先，没有就程序化生成。
    ///
    /// 只有 [`Provider::load`]（"必须有像素"的路径）会用到它；生产路径
    /// `load_optional` 单独组合这三步，以便在在线模式下宁可返回 `None`。
    fn local_then_procedural(&self, id: TileId) -> TileImage {
        match self.local_tile(id) {
            Some(image) => image,
            None => self.procedural(id),
        }
    }

    /// 从本地瓦片树读取一块瓦片；文件不存在或解码失败时返回 `None`。
    ///
    /// 先用 `is_file()` 短路：目录里绝大多数瓦片并不存在，这样可以避免每次请求都
    /// 触发一次失败的 `read` 系统调用与错误构造。
    fn local_tile(&self, id: TileId) -> Option<TileImage> {
        let path = self.config.local_path(id);
        if !path.is_file() {
            return None;
        }
        match std::fs::read(&path) {
            Ok(bytes) => match decode_resize(&bytes) {
                Ok(rgba) => Some(TileImage {
                    rgba,
                    origin: TileOrigin::Local,
                }),
                Err(error) => {
                    log::warn!("local tile {} decode failed: {error}", path.display());
                    None
                }
            },
            Err(error) => {
                log::warn!("local tile {} read failed: {error}", path.display());
                None
            }
        }
    }

    /// 程序化生成一块瓦片。
    ///
    /// 生成分辨率固定 256 px 是历史规格（第一阶段回退），与图集的 512 不同；这样
    /// 单块生成的 CPU 成本只有 512 版的四分之一，而放大后的观感差异在兜底场景下
    /// 可以接受。
    ///
    /// 生成器固定产出 256 px（第一阶段回退规格），provider 再缩放到图集层尺寸。
    /// 分两步是为了让生成器保持轻量，也让"生成分辨率"与"图集分辨率"解耦。
    fn procedural(&self, id: TileId) -> TileImage {
        // 生成器产出 256 px（第一阶段回退规格），provider 再缩放到图集层尺寸。
        let raw = procedural::generate_tile(id, 256);
        // 生成器保证返回 256×256×4；尺寸不符属于编程错误，直接 panic 而不是静默
        // 退化成一张黑图。
        let image = RgbaImage::from_raw(256, 256, raw).expect("procedural tile dimensions");
        // 图集层尺寸与生成尺寸相同时跳过重采样（省一次 1 MiB 的拷贝）。
        let rgba = if TILE_SIZE != 256 {
            imageops::resize(&image, TILE_SIZE, TILE_SIZE, FilterType::Triangle).into_raw()
        } else {
            image.into_raw()
        };
        TileImage {
            rgba,
            origin: TileOrigin::Procedural,
        }
    }
}

/// 读取（磁盘）或下载（HTTP）单张世界图，并返回解码后的图像与来源。
///
/// 返回的 `RgbaImage` 已经过 [`decode_capped`] 限制尺寸，因此上层可以假设它不会
/// 超过 4096×2048；`TileOrigin` 用于让世界层与瓦片的来源保持一致（日志里能看出
/// "底图来自网络还是磁盘"）。
///
/// 以 `http://`/`https://` 前缀区分两种方式（而不是先试文件再试网络），这样
/// 行为确定且不会在拼错路径时产生一次无谓的网络请求。
fn load_single_source(
    source: &str,
    agent: &ureq::Agent,
) -> Result<(RgbaImage, TileOrigin), String> {
    // 只按前缀区分"网络"与"文件"，不做"先试文件再试网络"的探测：后者会让拼错
    // 的本地路径产生一次无谓的网络请求，也会让行为依赖网络状态。
    let source = source.trim();
    if source.starts_with("http://") || source.starts_with("https://") {
        let bytes = fetch_bytes(agent, source)?;
        Ok((decode_capped(&bytes)?, TileOrigin::Online))
    } else {
        let path = Path::new(source);
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok((decode_capped(&bytes)?, TileOrigin::Local))
    }
}

/// 下载一张图片的原始字节，失败时返回可读的原因。
///
/// 返回的错误字符串会原样进入日志（"HTTP 403"、"unexpected content type ..."），
/// 因此文案直接面向排障，而不是面向程序处理。
///
/// 与瓦片抓取的关键差别是**内容类型校验**：被拦截或误导的请求可能以 200 返回
/// 一个 HTML 错误页，把它交给解码器会得到一张灰色的 "403" 图并被当作底图。
/// 因此这里要求 `Content-Type` 以 `image/` 开头。
///
/// 体积上限 32 MiB（单张世界图的上限），读取用 `.take()` 限制，不会因为对方无限
/// 输出而耗尽内存。
fn fetch_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let response = agent
        .get(url)
        .set("Accept", "image/png,image/jpeg,image/webp,image/*;q=0.8")
        .call()
        .map_err(|error| error.to_string())?;
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}"));
    }
    // 被拦截或被错误路由的请求可能以 200 返回一个 HTML 错误页；把它解码会得到
    // 一张灰色的 "403" 瓦片并被画进图集，因此这里只接受真正的图片。
    let content_type = response
        .header("content-type")
        .unwrap_or("")
        .to_ascii_lowercase();
    if !content_type.starts_with("image/") {
        return Err(format!(
            "unexpected content type {:?} (blocked or not an image)",
            response.header("content-type").unwrap_or("")
        ));
    }
    // 32 MiB 上限：单张世界图的合理上界；`.take()` 保证不会因为对方无限输出
    // 而耗尽内存。
    let mut bytes = Vec::with_capacity(256 * 1024);
    response
        .into_reader()
        .take(32 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.is_empty() {
        return Err("empty response".to_string());
    }
    Ok(bytes)
}

/// 解码单图并按上限等比降采样。
///
/// 只在**启动时**调用一次，因此这里选择了质量优先的 `Triangle` 过滤而不是
/// `Nearest`；一张 8K 源图在这里的耗时是几十毫秒，可以接受。
///
/// 缩放比例取两个方向上限约束的最小值（且不超过 1.0，即永不放大），从而保持
/// 原始宽高比。降采样用 `Triangle` 过滤：比 `Nearest` 平滑、比 `Lanczos3` 快，
/// 对底图这种一次性操作是合适的折中。
fn decode_capped(bytes: &[u8]) -> Result<RgbaImage, String> {
    let image = image::load_from_memory(bytes)
        .map_err(|error| error.to_string())?
        .to_rgba8();
    let (width, height) = image.dimensions();
    if width <= MAX_SINGLE_WIDTH && height <= MAX_SINGLE_HEIGHT {
        return Ok(image);
    }
    // 缩放比例取两个方向约束的最小值，并钳到 1.0（只缩不放），从而保持宽高比。
    let scale = (MAX_SINGLE_WIDTH as f64 / width as f64)
        .min(MAX_SINGLE_HEIGHT as f64 / height as f64)
        .min(1.0);
    let scaled_width = ((width as f64 * scale).round() as u32).max(1);
    let scaled_height = ((height as f64 * scale).round() as u32).max(1);
    log::info!(
        "single imagery downscaled {width}x{height} -> {scaled_width}x{scaled_height} \
         (cap {MAX_SINGLE_WIDTH}x{MAX_SINGLE_HEIGHT})"
    );
    Ok(imageops::resize(
        &image,
        scaled_width,
        scaled_height,
        FilterType::Triangle,
    ))
}

/// 解码图片为 RGBA8，并重采样到 `TILE_SIZE × TILE_SIZE`。
///
/// 每块瓦片都会走一次（在线/本地瓦片都经过它），因此这是瓦片路径上最热的 CPU
/// 函数；尺寸已匹配时跳过重采样正是为此。
///
/// 尺寸已经是目标值时跳过重采样（避免一次无谓的拷贝）：远程服务常常直接返回 256
/// 或 512 px 的瓦片。返回的是裸字节，可以直接 `write_texture`。
fn decode_resize(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory(bytes).map_err(|error| error.to_string())?;
    let rgba = image.to_rgba8();
    // 统一转成 RGBA8：图集是 RGBA8，提前转换可以避免上传时的格式校验失败。
    let resized = if rgba.width() == TILE_SIZE && rgba.height() == TILE_SIZE {
        rgba
    } else {
        imageops::resize(&rgba, TILE_SIZE, TILE_SIZE, FilterType::Triangle)
    };
    Ok(resized.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 从 WMS URL 里抠出 `BBOX=` 的四个数，供测试断言使用。
    ///
    /// 解析失败即 panic：测试里出现这种失败说明 URL 格式回归了，应当直接暴露。
    fn bbox_of(url: &str) -> [f64; 4] {
        let start = url.find("BBOX=").expect("BBOX in the WMS URL") + "BBOX=".len();
        let rest = &url[start..];
        let end = rest.find('&').unwrap_or(rest.len());
        let values: Vec<f64> = rest[..end]
            .split(',')
            .map(|value| value.parse().expect("numeric bbox bound"))
            .collect();
        assert_eq!(values.len(), 4, "WMS bbox has four bounds");
        [values[0], values[1], values[2], values[3]]
    }

    /// XYZ 模板必须正确替换轴号与子域，并且在无占位符、z=0 两种边界下保持正确。
    #[test]
    fn xyz_template_substitutes_axes_and_subdomain() {
        let id = TileId::new(2, 1, 3);
        let url = xyz_url("https://{s}.example.test/{z}/{x}/{y}.png", id);
        // (x + y) % 3 = (1 + 3) % 3 = 1 → 子域 `b`，这正好验证了轮换规则。
        // 同时确认三个占位符各自独立替换，不会互相污染（例如 `{x}` 被 `{z}` 吃掉）。
        assert_eq!(url, "https://b.example.test/2/1/3.png");
        // 没有占位符表示固定 URL（同一块瓦片被画在所有位置）。
        assert_eq!(
            xyz_url("https://example.test/world.png", id),
            "https://example.test/world.png"
        );
        // z=0 是合法层级，不能被弄错。
        assert_eq!(
            xyz_url("https://x/{z}/{x}/{y}.png", TileId::new(0, 0, 0)),
            "https://x/0/0/0.png"
        );
    }

    /// TMS 的行号必须按 `2^z − 1 − y` 翻转，URL 里的 y 也随之翻转。
    #[test]
    fn tms_flips_the_row_axis() {
        // z=0 只有一行，翻转后仍是 0。
        assert_eq!(tms_y(0, 0), 0);
        // z=2 共 4 行：北边第 0 行对应 TMS 的第 3 行。
        assert_eq!(tms_y(2, 0), 3);
        // 南边第 3 行对应 TMS 的第 0 行：翻转是对合的。
        assert_eq!(tms_y(2, 3), 0);
        // z=4 共 16 行：1 → 14，验证通用公式（不是硬编码的特例）。
        assert_eq!(tms_y(4, 1), 14);
        let id = TileId::new(2, 1, 0);
        assert_eq!(
            tms_url("https://tms.test/{z}/{x}/{y}.png", id),
            "https://tms.test/2/1/3.png"
        );
    }

    /// ArcGIS 的地址顺序是 z/y/x（与 XYZ 相反），且基址末尾斜杠不会造成双斜杠。
    #[test]
    fn arcgis_addresses_y_before_x() {
        let id = TileId::new(3, 5, 2);
        assert_eq!(
            arcgis_url("https://example.test/MapServer/", id),
            "https://example.test/MapServer/tile/3/2/5"
        );
        // 通过 `ImageryKind` 走同一路径，确认 `url_for` 与自由函数结果一致。
        assert_eq!(
            ImageryKind::Arcgis {
                base_url: "https://example.test/MapServer".to_string()
            }
            .url_for(id)
            .as_deref(),
            Some("https://example.test/MapServer/tile/3/2/5")
        );
    }

    /// WMS bbox 必须覆盖整个 WebMercator 世界，且各层级的象限划分与 y 轴方向正确。
    #[test]
    fn wms_bbox_covers_the_web_mercator_world() {
        // z=0 的 bbox 必须正好覆盖整个 WebMercator 世界：±πR。
        let world = wms_bbox(TileId::new(0, 0, 0));
        assert!((world[0] + WEB_MERCATOR_HALF).abs() < 1e-6);
        assert!((world[1] + WEB_MERCATOR_HALF).abs() < 1e-6);
        assert!((world[2] - WEB_MERCATOR_HALF).abs() < 1e-6);
        assert!((world[3] - WEB_MERCATOR_HALF).abs() < 1e-6);

        // z=1：西北瓦片是左上象限，y 仍然向上（与瓦片行号相反）。
        // 瓦片 (1,0,0) 是西北象限：x 在西半，y 在北半。
        let nw = wms_bbox(TileId::new(1, 0, 0));
        assert!((nw[0] + WEB_MERCATOR_HALF).abs() < 1e-6);
        assert!((nw[1] - 0.0).abs() < 1e-6);
        assert!((nw[2] - 0.0).abs() < 1e-6);
        assert!((nw[3] - WEB_MERCATOR_HALF).abs() < 1e-6);

        // 东南象限在瓦片空间里是 y 翻转的。
        let se = wms_bbox(TileId::new(1, 1, 1));
        assert!((se[0] - 0.0).abs() < 1e-6);
        assert!((se[1] + WEB_MERCATOR_HALF).abs() < 1e-6);
        assert!((se[2] - WEB_MERCATOR_HALF).abs() < 1e-6);
        assert!((se[3] - 0.0).abs() < 1e-6);

        // z=2 时每块瓦片跨世界的八分之一（2πR / 4），注意这里验的是跨度而不是
        // 绝对值：四分之一世界宽度对应一半的半宽。
        let tile = wms_bbox(TileId::new(2, 3, 2));
        assert!((tile[2] - tile[0] - WEB_MERCATOR_HALF * 0.5).abs() < 1e-6);
        assert!((tile[3] - tile[1] - WEB_MERCATOR_HALF * 0.5).abs() < 1e-6);
    }

    /// WMS 1.3.0 用 `CRS`、1.1.1 用 `SRS`；已有查询串用 `&` 续接，空值回退默认。
    #[test]
    fn wms_url_uses_crs_for_130_and_srs_for_111() {
        let id = TileId::new(1, 0, 0);
        let url = wms_url(
            "https://example.test/wms",
            "workspace:layer",
            "default",
            "image/png",
            "1.3.0",
            "EPSG:3857",
            id,
        );
        assert!(
            url.starts_with("https://example.test/wms?SERVICE=WMS&"),
            "{url}"
        );
        assert!(url.contains("VERSION=1.3.0"));
        assert!(url.contains("REQUEST=GetMap"));
        assert!(url.contains("LAYERS=workspace:layer"));
        assert!(url.contains("STYLES=default"));
        assert!(url.contains("FORMAT=image/png"));
        assert!(url.contains("TRANSPARENT=TRUE"));
        assert!(url.contains("CRS=EPSG:3857"));
        assert!(!url.contains("SRS="));
        // 宽高固定为图集层尺寸：返回的图会直接作为一层瓦片使用，尺寸不符就得
        // 在 CPU 上重采样，徒增开销。
        assert!(url.contains("WIDTH=512"));
        assert!(url.contains("HEIGHT=512"));
        let bbox = bbox_of(&url);
        assert!((bbox[0] + WEB_MERCATOR_HALF).abs() < 1e-3);
        assert!((bbox[1] - 0.0).abs() < 1e-3);
        assert!((bbox[2] - 0.0).abs() < 1e-3);
        assert!((bbox[3] - WEB_MERCATOR_HALF).abs() < 1e-3);

        // 1.1.1 必须改用 `SRS`，并沿用基址里已有的查询串。
        let legacy = wms_url(
            "https://example.test/wms?map=global",
            "layer",
            "",
            "",
            "1.1.1",
            "",
            id,
        );
        assert!(legacy.contains("SRS=EPSG:3857"), "{legacy}");
        assert!(!legacy.contains("CRS="));
        // 已有查询串必须用 `&` 续接，而不是再加一个 `?`。
        assert!(legacy.starts_with("https://example.test/wms?map=global&SERVICE=WMS"));
        // 空的 format/crs 回退到文档化的默认值。
        assert!(legacy.contains("FORMAT=image/png"));
    }

    /// 带空格的图层名必须被查询编码成 `%20`，否则服务端会解析成两个参数。
    #[test]
    fn wms_layer_names_are_query_encoded() {
        let url = wms_url(
            "https://example.test/wms",
            "a b",
            "",
            "image/png",
            "1.3.0",
            "EPSG:3857",
            TileId::new(0, 0, 0),
        );
        // 空格必须被编码；否则服务端会把 `a b` 解析成两个参数。
        assert!(url.contains("LAYERS=a%20b"), "{url}");
    }

    /// 构造只含协议标签的覆盖项，其余字段取默认（`None`）。
    fn options(kind: ImageryTag) -> ImageryOptions {
        ImageryOptions {
            kind: Some(kind),
            ..Default::default()
        }
    }

    /// 命令行切换协议会替换默认配置；缺 URL/图层的 WMS 在解析阶段回退到 XYZ。
    #[test]
    fn cli_imagery_kind_switches_the_provider() {
        let mut config = ProviderConfig::default();
        // 默认协议是 XYZ（OSM）。
        assert_eq!(config.imagery.tag(), ImageryTag::Xyz);

        options(ImageryTag::Wms).apply(&mut config);
        // 没有 URL/图层的 WMS 会让每块瓦片都失败：解析阶段会回退到 XYZ，但这一步
        // 必须发生在命令行有机会填入它们之后。
        assert_eq!(config.imagery.tag(), ImageryTag::Wms);
        config.resolve_imagery();
        assert_eq!(config.imagery.tag(), ImageryTag::Xyz);

        ImageryOptions {
            kind: Some(ImageryTag::Wms),
            wms_url: Some("https://example.test/wms".to_string()),
            wms_layers: Some("layer".to_string()),
            ..Default::default()
        }
        .apply(&mut config);
        match &config.imagery {
            ImageryKind::Wms {
                base_url,
                layers,
                version,
                crs,
                ..
            } => {
                assert_eq!(base_url, "https://example.test/wms");
                assert_eq!(layers, "layer");
                assert_eq!(version, DEFAULT_WMS_VERSION);
                assert_eq!(crs, DEFAULT_WMS_CRS);
            }
            other => panic!("expected WMS, got {other:?}"),
        }

        ImageryOptions {
            kind: Some(ImageryTag::Local),
            ..Default::default()
        }
        .apply(&mut config);
        // `local` 只改网络策略，协议保持 WMS 不变。
        assert_eq!(config.source, TileSource::Offline);
    }

    /// 只覆盖 `--tile-url` 不应改变协议类型，只替换模板。
    #[test]
    fn tile_url_override_keeps_the_kind() {
        let mut config = ProviderConfig::default();
        ImageryOptions {
            tile_url: Some("https://local.test/{z}/{x}/{y}.jpg".to_string()),
            ..Default::default()
        }
        .apply(&mut config);
        assert_eq!(
            config.imagery,
            ImageryKind::Xyz {
                url_template: "https://local.test/{z}/{x}/{y}.jpg".to_string()
            }
        );
        // 标签同时体现协议与网络策略，因此能一眼看出回退链。
        assert_eq!(config.label(), "xyz (online(imagery→local→procedural))");
    }

    /// 在临时目录写一张 16×16 的测试 PNG，返回其路径。
    ///
    /// 像素值带渐变（R 通道随下标变化），因此如果裁剪/缩放把图像搞错，测试可以
    /// 通过尺寸之外的证据发现——这里只用尺寸断言，但保留渐变便于手工排查。
    fn temp_image(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ew_gis_single_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(name);
        let pixels: Vec<u8> = (0..16 * 16)
            .flat_map(|index| [index as u8, 40, 200, 255])
            .collect();
        image::save_buffer(&path, &pixels, 16, 16, image::ColorType::Rgba8)
            .expect("write test png");
        path
    }

    /// `Single` 必须提供 512² 的世界层，并能把源图裁剪成不透明瓦片（走裁剪而非程序化）。
    #[test]
    fn single_imagery_supplies_the_world_layer_and_crops_tiles() {
        let path = temp_image("world.png");
        let config = ProviderConfig {
            source: TileSource::Offline,
            imagery: ImageryKind::Single {
                path_or_url: path.display().to_string(),
            },
            ..Default::default()
        };
        let provider = Provider::new(config);
        let world = provider.world_image().expect("single world image");
        // 世界层必须是 512²×4 —— 这是图集第 0 层的硬性尺寸。
        assert_eq!(world.len(), (TILE_SIZE * TILE_SIZE * 4) as usize);
        // 源图 alpha 全为 255，缩放（三角滤波）之后仍应完全不透明。
        assert!(world.chunks(4).all(|pixel| pixel[3] == 255));

        let tile = provider.load(TileId::new(0, 0, 0));
        // 无论走裁剪还是生成，出口尺寸恒为图集层尺寸。
        assert_eq!(tile.rgba.len(), (TILE_SIZE * TILE_SIZE * 4) as usize);
        assert_eq!(tile.origin, TileOrigin::Local);

        // 粗层级瓦片走裁剪路径，而不是程序化兜底。
        let coarse = provider.load(TileId::new(1, 0, 0));
        // 粗层级：源图上有对应区域，因此走裁剪而不是生成。
        assert_eq!(coarse.origin, TileOrigin::Local);
        assert_eq!(coarse.rgba.len(), (TILE_SIZE * TILE_SIZE * 4) as usize);
    }

    /// 代理规整需支持裸 `host:port`、带协议的 URL、Windows 按协议格式，并拒绝空值。
    #[test]
    fn normalize_proxy_accepts_common_forms() {
        // 裸 host:port，且带首尾空白：应补上 `http://` 并去空白。
        assert_eq!(
            normalize_proxy(" 127.0.0.1:7893 "),
            Some("http://127.0.0.1:7893".to_string())
        );
        // 完整 URL：只去掉尾部斜杠，不改变协议。
        assert_eq!(
            normalize_proxy("http://proxy.local:8080/"),
            Some("http://proxy.local:8080".to_string())
        );
        // Windows 按协议格式：`https` 条目优先于 `http` 条目。
        assert_eq!(
            normalize_proxy("http=10.0.0.1:3128;https=10.0.0.2:3129"),
            Some("http://10.0.0.2:3129".to_string())
        );
        // 空白与仅含引号的配置表示"没有代理"，必须返回 `None` 而不是非法 URL。
        assert_eq!(normalize_proxy("   "), None);
        assert_eq!(normalize_proxy("\"\""), None);
    }

    /// 默认底图必须是 OSM 端点，且默认策略是在线。
    ///
    #[test]
    fn default_base_map_is_an_osm_endpoint() {
        // 默认必须是 OSM 端点且策略为在线——否则开箱即用的底图会退化成程序化图。
        assert!(DEFAULT_XYZ_URL.contains("openstreetmap"));
        assert_eq!(ProviderConfig::default().source, TileSource::Online);
    }

    /// 单图路径不存在时世界层为 `None`，瓦片退回程序化生成。
    #[test]
    fn missing_single_image_falls_back_to_procedural() {
        let config = ProviderConfig {
            source: TileSource::Offline,
            imagery: ImageryKind::Single {
                path_or_url: "target/definitely-does-not-exist.png".to_string(),
            },
            ..Default::default()
        };
        let provider = Provider::new(config);
        // 启动图不存在：世界层必须为空，交给调用方使用程序化底图。
        assert!(provider.world_image().is_none());
        let tile = provider.load(TileId::new(1, 0, 0));
        // `load` 保证有像素，因此兜底到程序化来源。
        assert_eq!(tile.origin, TileOrigin::Procedural);
        assert_eq!(tile.rgba.len(), (TILE_SIZE * TILE_SIZE * 4) as usize);
    }

    /// 空 URL/图层的 WMS 配置在 `resolve_imagery` 之后必须变成默认 XYZ。
    #[test]
    fn invalid_imagery_configuration_falls_back_to_xyz() {
        let mut config = ProviderConfig::default();
        // 手工构造一个缺少端点与图层的 WMS 配置。
        config.imagery = ImageryKind::Wms {
            base_url: String::new(),
            layers: String::new(),
            styles: String::new(),
            format: DEFAULT_WMS_FORMAT.to_string(),
            version: DEFAULT_WMS_VERSION.to_string(),
            crs: DEFAULT_WMS_CRS.to_string(),
        };
        ImageryOptions::default().apply(&mut config);
        // 空 URL + 空图层必然每块失败，解析阶段必须回退。
        config.resolve_imagery();
        assert_eq!(
            config.imagery,
            ImageryKind::Xyz {
                url_template: DEFAULT_XYZ_URL.to_string()
            }
        );
    }

    /// 协议解析必须等到所有覆盖项应用完毕：环境变量给协议、命令行补端点的组合要成立。
    #[test]
    fn imagery_resolution_waits_for_every_override() {
        // 环境变量只给出协议、不给端点；端点是随后由命令行补上的，因此中间不能
        // 提前做协议解析。
        let mut config = ProviderConfig::default();
        // 第一步：只给出协议（相当于环境变量），此时端点还是空的。
        options(ImageryTag::Wms).apply(&mut config);
        ImageryOptions {
            wms_url: Some("https://example.test/wms".to_string()),
            wms_layers: Some("layer".to_string()),
            ..Default::default()
        }
        .apply(&mut config);
        config.resolve_imagery();
        assert_eq!(config.imagery.tag(), ImageryTag::Wms);

        // 若命令行没有补端点，同样的"只有环境变量"状态必须回退到默认 XYZ。
        // 反例：只有协议、没有端点的单图配置，解析后必须回退到 XYZ。
        let mut bare = ProviderConfig::default();
        options(ImageryTag::Single).apply(&mut bare);
        bare.resolve_imagery();
        assert_eq!(bare.imagery.tag(), ImageryTag::Xyz);
    }

    /// 本地路径模板必须替换 `{z}/{x}/{y}` 并拼到 `tile_dir` 下。
    #[test]
    fn local_template_replaces_the_xyz_placeholders() {
        // 自定义模板：验证占位符替换与 `tile_dir` 拼接都按模板走。
        let config = ProviderConfig {
            template: "tiles/{z}/{x}/{y}.jpg".to_string(),
            tile_dir: PathBuf::from("root"),
            ..Default::default()
        };
        let path = config.local_path(TileId::new(3, 4, 5));
        // 三个占位符都被替换，且保留模板里的子目录与扩展名。
        assert!(path.ends_with("root/tiles/3/4/5.jpg"), "{path:?}");
    }
}
