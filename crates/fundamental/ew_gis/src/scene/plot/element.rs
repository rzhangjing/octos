//! 元素共享头部、强调级别与标签规格。
//!
//! 每个绘图元素（点、线、面、图标、标签）都嵌入一个 [`ElementCommon`] 并
//! 实现 [`Element`]，因此所有类型拥有完全相同的方法名：`id`、`kind`、
//! `layer`、`groups`、`enabled`、`visible`、`emphasis`、`label` 以及对应的
//! setter。图层与分组只是数据，真正的可见性解析规则在
//! [`crate::scene::plot::layers`] 中。
//!
//! 把头部抽出来的好处是：新增元素类型（例如以后加一个“航线”元素）不需要
//! 改动选择、图层、分组、导出或标签排版的任何代码，它们只依赖这个 trait。

use crate::scene::plot::image_pattern::ImagePatternId;
use crate::scene::plot::layers::{GroupId, LayerId};

use std::borrow::Borrow;
use std::sync::Arc;

/// 宿主（业务方）持有的标识，用于在不保存 `ElementId` 的情况下做 upsert。
///
/// 典型场景：上层系统用自己的业务主键（设备号、目标编号）反复调用
/// “upsert”，而不是先查一次 id 再更新。内部用 `Arc<str>` 保存，克隆廉价，
/// 并且支持按 `&str` 直接查找（见 `Borrow<str>` 实现）。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusinessId(Arc<str>);

impl BusinessId {
    /// 以字符串切片形式返回业务标识。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 从字符串切片构造，复制一次内容。
impl From<&str> for BusinessId {
    /// 分配一个新的 `Arc` 并复制 `value`。
    fn from(value: &str) -> Self {
        Self(Arc::from(value))
    }
}

/// 从 `String` 构造。
impl From<String> for BusinessId {
    /// 把已有的 `String` 转成 `Arc<str>`，不额外复制字符数据。
    fn from(value: String) -> Self {
        Self(Arc::from(value))
    }
}

/// 从共享字符串构造，零复制。
impl From<Arc<str>> for BusinessId {
    /// 直接接管已有的 `Arc`。
    fn from(value: Arc<str>) -> Self {
        Self(value)
    }
}

/// 允许把 `BusinessId` 当作 `&str` 使用（例如传给 `HashMap::get`）。
impl AsRef<str> for BusinessId {
    /// 返回内部字符串的借用。
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// 允许 `HashMap<String, _>` 或 `BTreeMap<str, _>` 直接用 `&str` 查询
/// `BusinessId` 键。
impl Borrow<str> for BusinessId {
    /// 返回内部字符串的借用，作为哈希/比较键。
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// 直接显示业务标识，便于日志与调试输出。
impl std::fmt::Display for BusinessId {
    /// 把内部字符串写入格式化器，不添加任何前缀。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// 稳定的元素标识，在文档生命周期内唯一。
///
/// 由文档统一分配，删除后不再复用；`Ord` 实现让元素可以按 id 排序，
/// 从而在批量操作与导出时得到确定的顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(
    /// 单调递增的数值标识；删除后不复用。
    pub u64,
);

/// 元素绘制什么。
///
/// 该值同时充当图层内的绘制阶段：面 → 线 → 点 → 图标 → 标签。枚举顺序
/// 就是阶段顺序，因此可以直接用派生出的 `Ord` 做稳定排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElementKind {
    /// 填充多边形。
    Area,
    /// 填充战术箭头。
    Arrow,
    /// 测地矩形。
    Rectangle,
    /// 测地椭圆。
    Ellipse,
    /// 测地圆弧（描边）。
    Arc,
    /// 贝塞尔/Catmull-Rom 曲线。
    Curve,
    /// 战术搜索区（多边形、走廊、扇区或集簇）。
    SearchArea,
    /// 扇区/整圆。
    Sector,
    /// 距离环（同心环 + 辐射线 + 轴向刻度）。
    RangeRings,
    /// 开放折线。
    Line,
    /// 屏幕尺寸的标记点。
    Point,
    /// 贴图图标。
    Icon,
    /// 独立标签。
    Label,
}

impl ElementKind {
    /// 所有元素类型，顺序与枚举声明一致。
    ///
    /// 供 UI 枚举“可添加的元素类型”以及测试遍历使用；新增变体时必须
    /// 同步更新这个数组，否则会漏掉对应的 UI 条目。
    pub const ALL: [Self; 13] = [
        Self::Area,
        Self::Arrow,
        Self::Rectangle,
        Self::Ellipse,
        Self::Arc,
        Self::Curve,
        Self::SearchArea,
        Self::Sector,
        Self::RangeRings,
        Self::Line,
        Self::Point,
        Self::Icon,
        Self::Label,
    ];

    /// 图层内的绘制阶段：数值小的先绘制。
    ///
    /// 阶段划分的目的：先铺面、再画线、然后放点、最后叠图标与文字，这样
    /// 后绘制的内容不会被先绘制的半透明填充盖住。注意圆弧与折线同属
    /// 阶段 1（都是描边），曲线被归到阶段 0（可能是闭合填充面）。
    pub fn phase(self) -> u8 {
        match self {
            Self::Area
            | Self::Arrow
            | Self::Rectangle
            | Self::Ellipse
            | Self::Curve
            | Self::SearchArea
            | Self::Sector => 0,
            Self::Arc => 1,
            Self::Line => 1,
            Self::RangeRings => 1,
            Self::Point => 2,
            Self::Icon => 3,
            Self::Label => 4,
        }
    }

    /// 稳定的短名称，用于 GeoJSON 的 `kind` 属性、日志与配置。
    ///
    /// 这些字符串是对外契约（导出文件里会出现），因此不能随意改写。
    pub fn label(self) -> &'static str {
        match self {
            Self::Area => "area",
            Self::Arrow => "arrow",
            Self::Rectangle => "rectangle",
            Self::Ellipse => "ellipse",
            Self::Arc => "arc",
            Self::Curve => "curve",
            Self::SearchArea => "search_area",
            Self::Sector => "sector",
            Self::RangeRings => "range_rings",
            Self::Line => "line",
            Self::Point => "point",
            Self::Icon => "icon",
            Self::Label => "label",
        }
    }
}

/// 元素被选中或悬停时的强调级别。
///
/// `Level(u8)` 预留给调用方自行排序的高亮（例如搜索结果按相关度分级高亮），
/// 权重随级别线性增长，因此不需要为每个业务场景新增枚举变体。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Emphasis {
    /// 无强调（默认）。
    #[default]
    None,
    /// 鼠标悬停。
    Hover,
    /// 已选中。
    Selected,
    /// 额外的强调级别，供自行比较强弱的调用方使用。
    Level(u8),
}

impl Emphasis {
    /// 是否处于任何强调状态（`None` 之外都为真）。
    pub fn is_emphasised(self) -> bool {
        self != Self::None
    }

    /// 该强调级别对应的填充色（以及描边宽度）乘子。
    ///
    /// 取值为经验值：悬停 1.35 倍让人能看出变化但不刺眼，选中 2 倍足够
    /// 醒目；`Level(n)` 每级加 0.2，上限由调用方通过 n 控制。
    pub fn weight(self) -> f32 {
        match self {
            Self::None => 1.0,
            Self::Hover => 1.35,
            Self::Selected => 2.0,
            Self::Level(level) => 1.0 + level as f32 * 0.2,
        }
    }
}

/// 描边线型，折线元素与面/环的轮廓共用。
///
/// 长度以米为单位，因此缩放地图时虚线图案的物理尺度不变：一条“5 km 一
/// 段”的虚线在任何缩放级别下都表示同样的距离，这对态势图上的边界线很
/// 重要（屏幕像素图案会随缩放变得忽密忽疏）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DashStyle {
    /// 实线。
    Solid,
    /// 画 `dash_m` 米、空 `gap_m` 米。
    Dashed {
        /// 实线段长度，单位米。
        dash_m: f32,
        /// 空白间隔长度，单位米。
        gap_m: f32,
    },
    /// 直径 `dash_m` 米的圆点，间隔 `gap_m` 米。
    Dotted {
        /// 圆点直径，单位米。
        dash_m: f32,
        /// 点与点之间的间隔，单位米。
        gap_m: f32,
    },
}

impl Default for DashStyle {
    /// 默认实线。
    fn default() -> Self {
        Self::Solid
    }
}

impl DashStyle {
    /// 是否为实线。
    pub fn is_solid(self) -> bool {
        matches!(self, Self::Solid)
    }

    /// 着色器编码：`0` 实线、`1` 虚线、`2` 点线。
    ///
    /// 该数值直接写入逐顶点属性，必须与 `plot.wgsl` 中的分支保持一致。
    pub fn code(self) -> f32 {
        match self {
            Self::Solid => 0.0,
            Self::Dashed { .. } => 1.0,
            Self::Dotted { .. } => 2.0,
        }
    }

    /// 返回 `(dash_m, gap_m)`；实线返回 `(0, 0)`。
    ///
    /// 两个分量都钳制到至少 1 m：0 长度会让着色器的取模运算除零，
    /// 而 0 间隔会让虚线退化成实线却仍然走虚线分支（多做无用计算）。
    pub fn metrics(self) -> (f32, f32) {
        match self {
            Self::Solid => (0.0, 0.0),
            Self::Dashed { dash_m, gap_m } | Self::Dotted { dash_m, gap_m } => {
                (dash_m.max(1.0), gap_m.max(1.0))
            }
        }
    }
}

/// 面填充内部绘制的图案。
///
/// 除渐变的颜色外，间距与粗细都以屏幕像素为单位，因此剖面线在任何缩放
/// 级别下的疏密看起来一致——这是“图案表示语义（如禁区、水域）”而不是
/// “图案表示尺度”的场景所需要的。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FillStyle {
    /// 纯色填充。
    Solid,
    /// 平行线：间距 `spacing_px`、线宽 `thickness_px`、相对屏幕 x 轴角度
    /// `angle_deg`。
    Hatch {
        /// 相邻线条间距，单位像素。
        spacing_px: f32,
        /// 线条粗细，单位像素。
        thickness_px: f32,
        /// 线条方向相对屏幕 x 轴的角度，单位度。
        angle_deg: f32,
    },
    /// 两组剖面线，第二组相对第一组旋转 90°。
    CrossHatch {
        /// 相邻线条间距，单位像素。
        spacing_px: f32,
        /// 线条粗细，单位像素。
        thickness_px: f32,
        /// 第一组线条的角度，单位度。
        angle_deg: f32,
    },
    /// 点阵。
    Dots {
        /// 点间距，单位像素。
        spacing_px: f32,
        /// 点半径，单位像素。
        radius_px: f32,
    },
    /// 双色线性渐变。逐顶点插值，因此不需要第二个颜色属性就能作用在任意
    /// 填充几何上。
    LinearGradient {
        /// 起点颜色，RGBA。
        start: [f32; 4],
        /// 终点颜色，RGBA。
        end: [f32; 4],
        /// 渐变方向相对屏幕 x 轴的角度，单位度。
        angle_deg: f32,
    },
    /// 屏幕空间棋盘格纹理；`cell_px` 是一个方格的边长。
    Checker {
        /// 单个方格边长，单位像素。
        cell_px: f32,
    },
    /// 位图图案，通过 `PlotDocument::add_image_pattern_*` 编写。
    Image {
        /// 当前文档中的位图。
        pattern: ImagePatternId,
        /// 每个轴向上的纹理重复次数；`1.0` 表示正好一张图。
        tile: f32,
        /// UV 偏移，单位纹理坐标。
        offset: [f32; 2],
        /// 绕图像中心旋转的 UV 角度，单位度。
        rotation_deg: f32,
    },
}

impl Default for FillStyle {
    /// 默认纯色填充。
    fn default() -> Self {
        Self::Solid
    }
}

impl FillStyle {
    /// 着色器编码：`0` 纯色、`1` 剖面线、`2` 交叉线、`3` 点阵、
    /// `4` 棋盘。
    ///
    /// 渐变与位图都返回 `0`：它们各自通过额外的颜色属性/纹理绑定实现，
    /// 复用纯色分支的图案通道开关（关闭图案绘制），因此不会触发图案代码。
    pub fn code(self) -> f32 {
        match self {
            Self::Solid => 0.0,
            Self::Hatch { .. } => 1.0,
            Self::CrossHatch { .. } => 2.0,
            Self::Dots { .. } => 3.0,
            Self::LinearGradient { .. } => 0.0,
            Self::Checker { .. } => 4.0,
            Self::Image { .. } => 0.0,
        }
    }

    /// 逐填充顶点上传的参数：`[code, spacing_px, thickness_or_radius_px,
    /// angle_radians]`。
    ///
    /// 角度在这里就从度转成弧度，避免着色器里每帧重复转换。间距与粗细
    /// 都做了钳制：间距过小会让图案在远处产生摩尔纹，粗细超出
    /// `[0.5, 8]` 像素后视觉上不再是“细线/细点”而是色块。
    pub fn params(self) -> [f32; 4] {
        match self {
            Self::Solid => [0.0, 0.0, 0.0, 0.0],
            Self::Hatch {
                spacing_px,
                thickness_px,
                angle_deg,
            } => [
                1.0,
                spacing_px.max(2.0),
                thickness_px.clamp(0.5, 8.0),
                angle_deg.to_radians(),
            ],
            Self::CrossHatch {
                spacing_px,
                thickness_px,
                angle_deg,
            } => [
                2.0,
                spacing_px.max(2.0),
                thickness_px.clamp(0.5, 8.0),
                angle_deg.to_radians(),
            ],
            Self::Dots {
                spacing_px,
                radius_px,
            } => [3.0, spacing_px.max(3.0), radius_px.clamp(0.5, 8.0), 0.0],
            Self::LinearGradient { .. } => [0.0, 0.0, 0.0, 0.0],
            Self::Checker { cell_px } => [4.0, cell_px.max(2.0), 0.0, 0.0],
            Self::Image { .. } => [0.0, 0.0, 0.0, 0.0],
        }
    }
}

/// 每个元素共享的样式。
///
/// 颜色为线性空间的 RGBA（alpha 不一定为 1），`stroke_px` 是屏幕像素宽度。
/// 之所以把填充、描边、线宽放在一起，是因为高亮解析需要同时用到三者。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommonStyle {
    /// 填充颜色，RGBA。
    pub fill: [f32; 4],
    /// 描边颜色，RGBA。
    pub stroke: [f32; 4],
    /// 描边宽度，单位屏幕像素。
    pub stroke_px: f32,
}

impl Default for CommonStyle {
    /// 默认主题：半透明蓝色填充加浅蓝描边。
    ///
    /// alpha 取 0.55，使多个面重叠时仍能看清下层内容（这是态势图的常见
    /// 需求），而不是被最上层的实色完全遮挡。
    fn default() -> Self {
        Self {
            fill: [0.25, 0.62, 0.92, 0.55],
            stroke: [0.55, 0.85, 1.0, 1.0],
            stroke_px: 2.0,
        }
    }
}

impl CommonStyle {
    /// 按强调级别提亮的填充色。
    ///
    /// 四个通道（含 alpha）都乘上权重并钳到 1.0；alpha 也参与乘法意味着
    /// 选中元素会变得更不透明，这在重叠场景里能明确指示“当前操作的是
    /// 哪一个”。
    pub fn emphasised_fill(self, emphasis: Emphasis) -> [f32; 4] {
        let weight = emphasis.weight();
        [
            (self.fill[0] * weight).min(1.0),
            (self.fill[1] * weight).min(1.0),
            (self.fill[2] * weight).min(1.0),
            (self.fill[3] * weight).min(1.0),
        ]
    }

    /// 按强调级别提亮的描边色。
    ///
    /// 与填充不同，alpha 不做乘法：描边通常已经是 1.0，保持不透明可以让
    /// 选中轮廓在任何背景上都清晰。
    pub fn emphasised_stroke(self, emphasis: Emphasis) -> [f32; 4] {
        let weight = emphasis.weight();
        [
            (self.stroke[0] * weight).min(1.0),
            (self.stroke[1] * weight).min(1.0),
            (self.stroke[2] * weight).min(1.0),
            self.stroke[3],
        ]
    }

    /// 按强调级别加粗的线宽（像素）。
    pub fn emphasised_stroke_px(self, emphasis: Emphasis) -> f32 {
        self.stroke_px * emphasis.weight()
    }
}

/// 详情表的一行。
#[derive(Clone, Debug, PartialEq)]
pub struct LabelRow {
    /// 行首的键（如“高度”）。
    pub key: String,
    /// 行尾的值（如“1200 m”）。
    pub value: String,
}

/// 标签的展示方式：只显示短标签，还是显示完整表格。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelMode {
    /// 单行短文本（默认）。
    #[default]
    Simple,
    /// 带标题与多行键值表的详情面板。
    Detail,
}

/// 附加在元素上的标签。
///
/// `anchor` 是标签所指向的地理点（由元素自身提供）；`offset_px` 是投影
/// 之后施加的屏幕空间位移，因此拖动标签永远不会移动元素本身。
/// `columns` 是详情表请求的列数，实际行数由 `rows_per_column` 决定。
///
/// 字段大多为 `Option`：`None` 表示“继承渲染通道的默认值”，这样同一份
/// 文档在不同主题下都能得到协调的观感，而不必逐元素写死颜色。
#[derive(Clone, Debug, PartialEq)]
pub struct LabelSpec {
    /// 正文文本（多行以 `\n` 分隔）。
    pub text: String,
    /// 详情表的标题；为空时不画标题栏。
    pub title: String,
    /// 详情表的键值行。
    pub rows: Vec<LabelRow>,
    /// 详情表的列数；0 视为单列。
    pub columns: u32,
    /// 屏幕空间位移，单位像素，在投影之后施加。
    pub offset_px: [f32; 2],
    /// 数值越大，在标签防重叠（declutter）过程中的优先级越高。
    pub priority: i32,
    /// 整个标签绕其中心的旋转角，单位度。
    pub rotation_deg: f32,
    /// 让整个标签沿所附线/曲线的方向排布。
    ///
    /// 与 `path_text` 同时设置时，`path_text` 优先。
    pub follow_path: bool,
    /// 只保留中心落在所附填充形状内部的字形。此模式下不画面板与边框。
    pub clip_to_shape: bool,
    /// 把每个字符沿所附线/曲线的路径排布。
    ///
    /// 这是 `follow_path` 的逐字符版本；设置它会清除 `follow_path`。
    /// 此模式下不画面板、边框与引线。
    pub path_text: bool,
    /// 路径文字相对路径的垂直偏移，单位像素。
    pub path_offset_px: f32,
    /// 路径文字字符之间的额外间距，单位像素。
    pub path_letter_spacing_px: f32,
    /// 正文每行超过该宽度时用省略号截断。
    ///
    /// 只对面板/内联标签有效；路径文字以路径长度为约束。
    pub max_width_px: Option<f32>,
    /// 最多渲染的行数；超出部分被丢弃。
    pub max_lines: Option<usize>,
    /// 展示方式（短标签或详情表）。
    pub mode: LabelMode,
    /// 标签是否可见（独立于元素的可见性）。
    pub visible: bool,
    /// 是否绘制从标签框到锚点的引线。
    pub leader: bool,
    /// 内联模式：不画面板与边框，直接在锚点处绘制文字。
    pub inline: bool,
    /// 元素级样式覆盖；`None` 表示继承元素样式。
    pub style: Option<CommonStyle>,
    /// 文字大小，单位像素；`None` 使用通道默认值（13 px）。
    pub font_px: Option<f32>,
    /// 字体族名称；`None` 使用查看器已加载的字体族。
    pub font_family: Option<String>,
    /// 详情表标题字号，单位像素；`None` 使用 `font_px + 1`。
    pub title_px: Option<f32>,
    /// 面板填充色；`None` 使用默认玻璃色。
    pub plate: Option<[f32; 4]>,
    /// 面板边框颜色；`None` 使用默认边框色。
    pub border: Option<[f32; 4]>,
    /// 正文颜色；`None` 使用近白色。
    pub text_color: Option<[f32; 4]>,
    /// 可选的字形描边颜色，绘制在正文下方以提高可读性。
    pub text_outline: Option<[f32; 4]>,
    /// 字形描边粗细，单位像素；`None` 使用 1.5。
    pub outline_px: Option<f32>,
    /// 标题颜色；`None` 使用正文颜色。
    pub title_color: Option<[f32; 4]>,
    /// 内边距，单位像素；`None` 使用 6 × 4。
    pub padding: Option<[f32; 2]>,
    /// 引线颜色；`None` 使用边框颜色。
    pub leader_color: Option<[f32; 4]>,
    /// 引线宽度，单位像素；`None` 使用 1 px。
    pub leader_px: Option<f32>,
}

impl Default for LabelSpec {
    /// 一个可见、带引线、单列短文本的标签；所有视觉参数都留给通道默认值。
    fn default() -> Self {
        Self {
            text: String::new(),
            title: String::new(),
            rows: Vec::new(),
            columns: 1,
            offset_px: [0.0, 0.0],
            priority: 0,
            rotation_deg: 0.0,
            follow_path: false,
            clip_to_shape: false,
            path_text: false,
            path_offset_px: 0.0,
            path_letter_spacing_px: 0.0,
            max_width_px: None,
            max_lines: None,
            mode: LabelMode::Simple,
            visible: true,
            leader: true,
            inline: false,
            style: None,
            font_px: None,
            font_family: None,
            title_px: None,
            plate: None,
            border: None,
            text_color: None,
            text_outline: None,
            outline_px: None,
            title_color: None,
            padding: None,
            leader_color: None,
            leader_px: None,
        }
    }
}

impl LabelSpec {
    /// 构造一个只含正文的短标签。
    pub fn simple(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// 构造一个详情表标签。
    ///
    /// 标题同时写入 `text`，这样即使渲染端不支持表格布局，标签仍然能显示
    /// 出标题而不是空白。`columns` 至少为 1，避免后续求每列行数时除零。
    pub fn table(
        title: impl Into<String>,
        rows: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        columns: u32,
    ) -> Self {
        let title = title.into();
        let rows: Vec<LabelRow> = rows
            .into_iter()
            .map(|(key, value)| LabelRow {
                key: key.into(),
                value: value.into(),
            })
            .collect();
        Self {
            text: title.clone(),
            title,
            rows,
            columns: columns.max(1),
            mode: LabelMode::Detail,
            ..Self::default()
        }
    }

    /// 是否包含任何详情内容（标题或行）。
    ///
    /// 渲染端据此决定是否走表格布局；两者都为空时退化为短标签，避免画出
    /// 一个空的详情面板。
    pub fn has_detail(&self) -> bool {
        !self.title.is_empty() || !self.rows.is_empty()
    }

    /// 详情布局下每列的行数（向上取整）。
    ///
    /// `columns == 0` 视为单列，此时直接返回总行数；用 `div_ceil` 而不是
    /// `(n + c - 1) / c` 是为了避免加法溢出。
    pub fn rows_per_column(&self) -> usize {
        if self.columns == 0 {
            return self.rows.len();
        }
        self.rows.len().div_ceil(self.columns as usize)
    }
}

/// 每个元素都携带的头部。
///
/// 它把“身份 + 归属 + 可见性 + 样式 + 标签”打包在一起，而把几何留给
/// 具体类型。所有字段都是公开的，便于渲染层直接读取；但修改应尽量通过
/// [`Element`] 的方法，以保证不变式（例如分组去重）。
#[derive(Clone, Debug, PartialEq)]
pub struct ElementCommon {
    /// 元素标识，由文档分配。
    pub id: ElementId,
    /// 宿主业务键；元素通过 upsert 创建时才会填写。
    pub business: Option<BusinessId>,
    /// 所属图层；每个元素恰好属于一个图层。
    pub layer: LayerId,
    /// 图层内的绘制顺序；数值小的先绘制。
    pub order: i32,
    /// 所属分组；可以为空，也可以属于多个分组。
    pub groups: Vec<GroupId>,
    /// 由调用方打开的总开关；禁用的元素既不绘制也不参与拾取。
    pub enabled: bool,
    /// 元素自身的可见性，独立于图层与分组。
    pub visible: bool,
    /// 高亮级别。
    pub emphasis: Emphasis,
    /// 基础样式。
    pub style: CommonStyle,
    /// 可选标签。
    pub label: Option<LabelSpec>,
}

impl ElementCommon {
    /// 创建一个处于默认状态的头部：启用、可见、无分组、无标签、默认样式。
    pub fn new(id: ElementId, layer: LayerId) -> Self {
        Self {
            id,
            business: None,
            layer,
            order: 0,
            groups: Vec::new(),
            enabled: true,
            visible: true,
            emphasis: Emphasis::None,
            style: CommonStyle::default(),
            label: None,
        }
    }
}

/// 所有元素类型共享的 API，方法名完全一致。
///
/// trait 刻意只暴露头部：几何留在各具体类型上，因此新增元素类型不会改变
/// 这个共享接口，调用方（图层遍历、导出、标签排版、拾取）也能对任意元素
/// 一视同仁。
///
/// 注意 `enabled`/`is_enabled` 与 `visible`/`is_visible` 是历史遗留的成对
/// 方法：`enabled` 同时充当 getter 与 setter（Rust 不允许同名重载，
/// 这里 `enabled()` 是 getter，`set_enabled` 是 setter），保留是为了兼容
/// 既有调用点。
pub trait Element {
    /// 返回共享头部的只读引用。实现者必须返回自身内部的同一个字段。
    fn common(&self) -> &ElementCommon;

    /// 返回共享头部的可变引用，供默认 setter 使用。
    fn common_mut(&mut self) -> &mut ElementCommon;

    /// 返回本元素的种类判别值。
    fn kind(&self) -> ElementKind;

    /// 元素标识。
    fn id(&self) -> ElementId {
        self.common().id
    }

    /// 所属图层。
    fn layer(&self) -> LayerId {
        self.common().layer
    }

    /// 把元素移动到另一个图层。
    fn set_layer(&mut self, layer: LayerId) {
        self.common_mut().layer = layer;
    }

    /// 图层内的绘制顺序。
    fn order(&self) -> i32 {
        self.common().order
    }

    /// 设置图层内的绘制顺序。
    fn set_order(&mut self, order: i32) {
        self.common_mut().order = order;
    }

    /// 所属分组列表。
    fn groups(&self) -> &[GroupId] {
        &self.common().groups
    }

    /// 整体替换分组列表。
    fn set_groups(&mut self, groups: impl IntoIterator<Item = GroupId>) {
        self.common_mut().groups = groups.into_iter().collect();
    }

    /// 追加一个分组，已存在时不重复添加。
    ///
    /// 去重是必要的：重复的 `GroupId` 会让可见性检查多做一次查找，
    /// 也会让“移除分组”的语义变得含混。
    fn add_group(&mut self, group: GroupId) {
        let common = self.common_mut();
        if !common.groups.contains(&group) {
            common.groups.push(group);
        }
    }

    /// 移除一个分组；不存在时是空操作。
    fn remove_group(&mut self, group: GroupId) {
        self.common_mut()
            .groups
            .retain(|candidate| *candidate != group);
    }

    /// 清空全部分组，元素从此不受分组可见性影响。
    fn clear_groups(&mut self) {
        self.common_mut().groups.clear();
    }

    /// 元素总开关是否打开。
    fn enabled(&self) -> bool {
        self.common().enabled
    }

    /// 元素总开关是否打开（与 [`Self::enabled`] 等价的别名）。
    fn is_enabled(&self) -> bool {
        self.common().enabled
    }

    /// 设置元素总开关。
    fn set_enabled(&mut self, enabled: bool) {
        self.common_mut().enabled = enabled;
    }

    /// 元素自身是否可见（不含图层与分组的判定）。
    fn is_visible(&self) -> bool {
        self.common().visible
    }

    /// 设置元素自身可见性。
    fn set_visible(&mut self, visible: bool) {
        self.common_mut().visible = visible;
    }

    /// 当前高亮级别。
    fn emphasis(&self) -> Emphasis {
        self.common().emphasis
    }

    /// 设置高亮级别。
    fn set_emphasis(&mut self, emphasis: Emphasis) {
        self.common_mut().emphasis = emphasis;
    }

    /// 标签规格，未设置时返回 `None`。
    fn label(&self) -> Option<&LabelSpec> {
        self.common().label.as_ref()
    }

    /// 标签规格的可变引用，用于就地修改（例如拖动改 `offset_px`）。
    fn label_mut(&mut self) -> Option<&mut LabelSpec> {
        self.common_mut().label.as_mut()
    }

    /// 设置或清除标签。
    fn set_label(&mut self, label: Option<LabelSpec>) {
        self.common_mut().label = label;
    }

    /// 当前的基础样式（未应用高亮）。
    fn style(&self) -> CommonStyle {
        self.common().style
    }

    /// 整体替换样式。
    fn set_style(&mut self, style: CommonStyle) {
        self.common_mut().style = style;
    }

    /// 样式的可变引用，便于只改其中一个字段。
    fn style_mut(&mut self) -> &mut CommonStyle {
        &mut self.common_mut().style
    }

    /// 只改填充色。
    fn set_fill(&mut self, fill: [f32; 4]) {
        self.common_mut().style.fill = fill;
    }

    /// 只改描边色。
    fn set_stroke(&mut self, stroke: [f32; 4]) {
        self.common_mut().style.stroke = stroke;
    }

    /// 只改描边宽度（像素）。
    fn set_stroke_px(&mut self, stroke_px: f32) {
        self.common_mut().style.stroke_px = stroke_px;
    }

    /// 宿主业务键；仅 upsert 创建的元素才有。
    fn business_id(&self) -> Option<&BusinessId> {
        self.common().business.as_ref()
    }

    /// 按当前高亮级别解析出的填充色。
    ///
    /// 渲染与导出都应使用这个值，而不是直接读 `style.fill`，否则选中态
    /// 在导出结果里会丢失。
    fn resolved_fill(&self) -> [f32; 4] {
        self.common().style.emphasised_fill(self.common().emphasis)
    }

    /// 按当前高亮级别解析出的描边色。
    fn resolved_stroke(&self) -> [f32; 4] {
        self.common()
            .style
            .emphasised_stroke(self.common().emphasis)
    }

    /// 按当前高亮级别解析出的描边宽度（像素）。
    fn resolved_stroke_px(&self) -> f32 {
        self.common()
            .style
            .emphasised_stroke_px(self.common().emphasis)
    }
}

#[cfg(test)]
mod priority_tests {
    use super::*;

    /// 标签可以指定字体族，默认继承查看器字体。
    #[test]
    fn labels_can_select_a_font_family() {
        let mut label = LabelSpec::simple("target");
        assert_eq!(label.font_family, None);
        label.font_family = Some("Microsoft YaHei".to_owned());
        assert_eq!(label.font_family.as_deref(), Some("Microsoft YaHei"));
    }

    /// 标签优先级默认为 0，并且可以被显式设置以参与排序。
    #[test]
    fn labels_default_to_zero_priority_and_can_be_ranked() {
        let mut label = LabelSpec::simple("target");
        assert_eq!(label.priority, 0);
        label.priority = 10;
        assert_eq!(label.priority, 10);
    }
}
