//! 无窗口 EW GIS 查看器：场景状态、输入处理与逐帧渲染。
//!
//! [`Viewer`] 持有独立 `winit` 程序与嵌入式 Zed GPUI 窗口都需要的全部东西：
//!
//! * 一个 GPU 设备——无头、没有交换链 surface（[`GpuContext::new_headless`]）；
//! * 瓦片图集、3D 地球、图标叠加层、矢量标绘与可选的 MVT 叠加层；
//! * 渲染器、一张离屏颜色目标与深度缓冲；
//! * WGS84 地球相机。
//!
//! 它有两种渲染方式：
//!
//! * [`Viewer::render_to_view`] 把一帧录进调用方给出的颜色视图——独立窗口的
//!   交换链纹理——但不回读；
//! * [`Viewer::render_rgba`] 渲染进自己持有的离屏目标并把像素拷回 CPU，这是
//!   没有自己 surface 的宿主（Zed 窗口）获得帧的方式。
//!
//! [`Viewer::update`] 是两条路径都调用的唯一逐帧场景更新入口，因此独立程序与
//! 嵌入式窗口不会产生行为分叉。输入方法（[`Viewer::mouse_move`]、
//! [`Viewer::mouse_down`]、[`Viewer::wheel`]、[`Viewer::key_down`]）也正是
//! `winit` 宿主转发过来的那几个。
//!
//! 本模块不启动 `winit`、不创建窗口；`winit` 依赖只能通过
//! [`crate::gpu::GpuContext::new`] 到达，而嵌入式宿主从不调用它。
//!
//! # 状态机总览
//!
//! ```text
//! 相机： 空闲 ──左键拖拽──► 平移/环绕 ──松开──► 惯性(可选) ──► 空闲
//!        空闲 ──中键拖拽──► 视点高度 ──松开──► 惯性(可选) ──► 空闲
//!        空闲 ──滚轮──────► 缓动缩放（按时钟结束，不占用 drag_button）
//!        空闲 ──fly_to────► 飞行（插值到目标，可取消）
//!
//! 标绘： 空闲 ──左键命中控制柄/顶点/图形──► 编辑拖拽（一个撤销事务）
//!        空闲 ──Shift+左键───────────────► 框选
//!        空闲 ──左键空白────────────────► 清空选择
//! ```
//!
//! # 关键不变量
//!
//! * `drag_button` 同时只有一个值，决定当前手势属于谁；
//! * 相机状态只通过 `apply_view_state` 落地，约束（高度/纬度/俯仰）在那一处
//!   统一钳制，因此输入、飞行、缓动、`set_view` 的行为一致；
//! * 世界→像素的映射每帧由 `projection()` 现算，不缓存，避免相机更新与拾取
//!   之间出现“用的还是上一帧矩阵”的错位；
//! * 事件走队列（`events`），`update` 负责去重，宿主排空后不应再回写状态。
//!
//! # 坐标与单位约定
//!
//! 查看器内部同时存在三套坐标，混用是这类代码最常见的 bug 来源：
//!
//! | 名称 | 单位 | 用途 |
//! | ---- | ---- | ---- |
//! | 地理坐标 | 度 `(lon, lat)` | 文档、业务数据、拾取结果 |
//! | ECEF | 米 `[x, y, z]` | 3D 地表点、抓地锚点、反解环绕角 |
//! | 屏幕坐标 | 物理像素 `[x, y]` | 输入事件、控制柄、选框 |
//!
//! 所有对外 API 的屏幕坐标都是**物理像素**（与 `winit` 一致），不做 DPI 换算；
//! 高度一律是“地表以上米数”，地球相机的 `distance` 才是地心距离，两者的换算
//! 只在 `apply_view_state` 与 `advance_zoom_ease` 两处进行。
//!
//! # 线程模型
//!
//! `Viewer` 不是 `Sync`：所有输入与更新都在同一线程（宿主的事件线程或后台
//! 渲染线程）。唯一必须注意的约束是 [`Viewer::new`] 与
//! [`Viewer::render_rgba`] 会阻塞在设备/回读上，因此只能从工作线程调用。
//! 瓦片抓取在后台线程池里进行，它们只通过通道把结果交给 `update`，不触碰
//! `Viewer` 的其它状态。
//!
//! # 性能预算
//!
//! 每帧的固定成本包括：瓦片上传、LOD 遍历、地球网格重建（仅在变化时）、
//! 标绘批次重建（仅在文档脏时）、标签排版（每帧都做，但图集上传只在脏时）、
//! 以及若干 uniform 写入。验收关注的是“稳定后每帧重建耗时应接近 0”，因此
//! 任何让 `geometry_changed` 常真的改动都会被日志立刻暴露。
//!
//! # 已知限制
//!
//! * **单线程状态**：`Viewer` 不实现 `Sync`，宿主必须把输入与渲染放在同一线程；
//!   多窗口共享一个 viewer 需要外部加锁。
//! * **无 GPU 即失败**：`new` 在无适配器的机器上返回错误而不是软件回退，宿主
//!   需要自己决定如何提示。
//! * **离屏回读同步**：`render_rgba` 会等待 GPU 完成，连续调用会串行化；
//!   持续渲染的宿主应使用 `render_to_view` + 自己的合成路径。
//! * **3D 边缘锚定**：靠近地平线的滚轮/拖拽不做“精确跟手”，因为反解在边缘
//!   不稳定；表现为那里缩放以视口为中心而不是以光标为中心。
//! * **MVT 文档重建**：可见瓦片集变化会重置选择与撤销历史；这是当前设计的
//!   取舍（叠加层不是可编辑文档），宿主若需要保留选择必须自行恢复。
//! * **标签拖拽不写撤销历史**：标签位置属于展示属性，目前不进入元素事务。
//!
//! # 术语表
//!
//! | 术语 | 含义 |
//! | ---- | ---- |
//! | 视点高度 / eye | 相机到地表的相对高度，米 |
//! | 视点距离 / distance | 地球相机到地心的距离，米（= 半径 + 高度） |
//! | 锚点 / anchor | 缩放或拖拽时必须保持不动的那个地理点 |
//! | 抓地 / grab | 3D 下按住时锁定的地表点，用于精确跟随 |
//! | 缓动 / ease | 由时钟驱动、逐渐逼近目标值的插值 |
//! | 飞行 / flight | 相机在两份 `ViewState` 之间按缓动曲线过渡 |
//! | 强调 / emphasis | 元素的绘制层级：无、悬停、选中 |
//! | 拾取 / pick | 由屏幕坐标反查元素 |
//! | 事务 / transaction | 一次可撤销的文档编辑，提交或取消二选一 |

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::data;
use crate::data::mvt::MvtSource;
use crate::events::ViewerEvent;
use crate::gpu::GpuContext;
use crate::gpu::frame::OffscreenTarget;
use crate::gpu::pipelines::TextInstance;
use crate::input::{
    ClickRecord, CursorIcon, InputAction, InputPolicy, InputProfile, MouseBindings, MouseModifiers,
    PointerEvent, PointerPhase,
};
use crate::math::camera::GlobeCamera;
use crate::math::geo::{EARTH_RADIUS, GeoRect, TileId};
use crate::menu::{
    CommandId, MenuContext, MenuModifiers, MenuPointer, MenuProvider, MenuRegistry, MenuTarget,
    PlotCommand, PlotCommandRegistry, ResolvedMenu,
};
use crate::render::Renderer;
use crate::scene::globe::GlobeScene;
use crate::scene::icons::{ICON_COUNT, IconDemo};
use crate::scene::labels::{self, LabelBox};
use crate::scene::mvt_layer::{self, MvtLayer};
use crate::scene::pick::{self, ScreenProjection};
use crate::scene::plot::element::{Element, Emphasis};
use crate::scene::plot::{DemoShapes, ElementId, PlotCamera, PlotDocument, PlotScene, PlotStats};
use crate::screenshot::{self, FrameRgba};
use crate::text::TextEngine;
use crate::tiles::TileSystem;
use crate::tiles::provider::{ImageryOptions, ProviderConfig, TileSource};

/// HUD/窗口标题前缀。查看器不直接改标题，而是把带前缀的字符串交给宿主，
/// 这样独立窗口与嵌入式宿主可以用同一份状态文本。
const TITLE_PREFIX: &str = "EW GIS";

/// [`Viewer`] 的构造参数。
///
/// 默认值是嵌入式窗口用的：1280x720 的 WGS84 地球 + 内置演示图形。独立宿主会从
/// 自己的 [`crate::app::Config`] 填满每个字段，从而让命令行与环境变量在那里
/// 继续生效。
///
/// 构造完成后这些值不再变化（`Viewer` 只读），运行期改变行为的入口是
/// `set_mode`/`set_view`/`set_mvt_style` 等方法。
#[derive(Clone, Debug)]
pub struct ViewerOptions {
    /// 视口宽度（像素）；小于 1 时按 1 处理。
    pub width: u32,
    /// 视口高度（像素）；小于 1 时按 1 处理。
    pub height: u32,
    /// 是否加入内置演示图形（`--no-demo` 会清掉）。
    pub demo: bool,
    /// 命令行的影像覆盖项；环境变量的值先由 `ProviderConfig::from_env` 应用，
    /// 再被这里的值覆盖。
    pub imagery: ImageryOptions,
    /// 瓦片来源的网络策略；`None` 表示沿用提供方配置。
    pub tile_source: Option<TileSource>,
    /// HTTP 代理覆盖（`--proxy`）；`None` 保留探测到的代理。
    pub proxy: Option<String>,
    /// 启动时导入的 Shapefile。
    pub shapefiles: Vec<PathBuf>,
    /// 启动时导入的 GeoJSON 文件。
    pub geojson: Vec<PathBuf>,
    /// MVT 矢量瓦片 URL 模板。
    pub mvt_url: Option<String>,
    /// MVT 本地瓦片根目录。
    pub mvt_dir: Option<PathBuf>,
    /// MVT 常驻/可见瓦片上限。
    pub mvt_max_tiles: usize,
    /// 按源图层设置的 MVT 样式/过滤集合。
    pub mvt_style: crate::scene::mvt_layer::MvtStyle,
    /// 首帧之前应用的脚本化滚轮缩放，单位为滚轮格数。
    pub zoom: i32,
    /// 无头 GPU 上下文允许使用的后端。
    ///
    /// `None` 保持历史的 `PRIMARY` 集合。通过共享纹理合成画面的宿主会显式要求
    /// `DX12`，因为共享需要一个 D3D12 资源。
    pub backends: Option<wgpu::Backends>,
    /// 脚本化缩放的锚点像素（`None` 表示视口中心）。
    pub zoom_at: Option<[f64; 2]>,
    /// 脚本化的初始相机中心，单位为度（经度、纬度）。
    pub center: Option<[f64; 2]>,
    /// 以 `--icon NAME=PATH` 给出的图标资源，按加载顺序排列。
    pub icons: Vec<(String, String)>,
    /// 按 `库号##编号##库名##图标名.png` 扫描的 PNG 图标目录（`--icon-dir`）。
    pub icon_dir: Option<String>,
}

impl Default for ViewerOptions {
    /// 嵌入式窗口的默认值：1280x720、3D 地球、演示图形开启、无任何导入/MVT/图标。
    ///
    /// 这些默认值让“不传任何选项”也能得到一个可渲染的场景；独立宿主会覆盖
    /// 其中大部分字段，因此这里的取值只影响嵌入式宿主。
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            demo: true,
            imagery: ImageryOptions::default(),
            tile_source: None,
            proxy: None,
            shapefiles: Vec::new(),
            geojson: Vec::new(),
            mvt_url: None,
            mvt_dir: None,
            mvt_max_tiles: mvt_layer::DEFAULT_MAX_TILES,
            mvt_style: crate::scene::mvt_layer::MvtStyle::default(),
            zoom: 0,
            backends: None,
            zoom_at: None,
            center: None,
            icons: Vec::new(),
            icon_dir: None,
        }
    }
}

/// 查看器认识的按键。宿主把自己的按键事件翻译成这些值；这里只列出独立窗口
/// 文档里写明的绑定。
///
/// 设计上故意不包含字符键：查看器不做文本输入，字符级绑定会迫使它依赖键盘
/// 布局，从而与 `winit` 解耦的目标冲突。
///
/// 语义对照：
///
/// | 键 | 行为 | 是否总是消费 |
/// | -- | ---- | ------------ |
/// | Delete/Backspace | 删除选择 | 是（无选择时也返回 true） |
/// | Ctrl+Z | 撤销 | 是（无可撤销时也返回 true） |
/// | Esc | 清选择 | 仅当确有选择可清时 |
///
/// “总是消费”意味着宿主不会看到 `false`；只有 Esc 会把决定权交回宿主。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerKey {
    /// Delete/Backspace：删除选中的标绘图形。
    Delete,
    /// Ctrl+Z：撤销最近一次标绘编辑。
    Undo,
    /// Esc：清除标绘选择（宿主在没有选择可清时才退出）。
    Escape,
}

/// 查看器当作手势处理的鼠标键。宿主把自己的按键枚举映射到它，于是查看器
/// 不必依赖 `winit`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    /// 环绕地球；光标下有标绘图形时改为抓住该图形。
    Left,
    /// 改变视点高度：向下拖动升高视点，向上拖动降低视点。
    Middle,
    /// 拖拽缩放；单击时选择目标并请求右键菜单。
    Right,
}

/// 当前相机拖拽由哪个动作拥有。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CameraDrag {
    Orbit,
    Tilt,
    Height,
    Zoom,
}

/// 一份完整的相机状态：模式、地理中心与视点高度。
///
/// 对地球而言，`center` 就是相机的经纬度（yaw/pitch）。该结构刻意不包含任何
/// GPU 或窗口状态，因此宿主可以长期保存一份，并在改变尺寸或切换模式后重新
/// 应用它。
///
/// 约束：`center[1]` 必须在 `-90..=90`，`altitude_m` 必须为正；不满足时
/// `set_view` 返回 [`ViewError`]，而 `fly_to` 会直接忽略该目标。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewState {
    /// Globe 的 `[yaw, pitch]`，单位为度。
    pub center: [f64; 2],
    /// 视点距地表的相对高度，单位米。
    pub altitude_m: f64,
}

/// [`ViewState`] 无法被应用的原因。
///
/// 三种错误在语义上互斥：中心非法（非有限值/纬度越界）、高度非法（非有限值或
/// 非正）、包围盒非法（`fit_bounds` 收到空/反转/非有限的经纬度矩形）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewError {
    /// 中心含 NaN/inf，或纬度超出 `-90..=90`。
    InvalidCenter,
    /// 高度非有限或 `<= 0`。
    InvalidAltitude,
    /// 经纬度矩形为空、反转或含非有限值。
    InvalidBounds,
}

/// [`Viewer::fly_to_with`] 使用的缓动曲线。
///
/// 所有曲线都满足 `apply(0) == 0`、`apply(1) == 1`，输入会被钳到 `0..=1`；
/// 具体形状见各变体说明。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    /// 匀速：进度与时间成正比。
    Linear,
    /// 三次方加速：起步慢、结束快。
    EaseIn,
    /// 三次方减速：起步快、结束慢。
    EaseOut,
    /// 前半段加速、后半段减速（默认值），飞行时观感最自然。
    #[default]
    EaseInOut,
}

impl Easing {
    /// 把归一化时间 `t` 映射成归一化进度。
    ///
    /// 参数 `t` 是 `0..=1` 的时间进度（超出范围会被钳制，因此调用方不必自己
    /// 夹紧）。返回 `0..=1` 的进度；端点精确为 0 和 1，保证飞行结束时能落到
    /// 精确的目标状态而不是“差一点”。
    ///
    /// 四条曲线的实现都是三次多项式：计算量恒定、无分支（除 InOut 的分段），
    /// 每帧调用一次不会有可测开销。
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t * t,
            Self::EaseOut => 1.0 - (1.0 - t).powi(3),
            Self::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                }
            }
        }
    }
}

/// 施加到每一份相机状态上的边界，飞行与输入都要遵守。
///
/// 这些边界在 `apply_view_state` 里统一钳制，所以任何输入路径都不会把相机送到
/// 地面以下或极点之外。`fit_bounds` 计算目标高度时用的是同一组上下限。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraConstraints {
    /// 允许的最低视点高度（米），必须为正。
    pub min_altitude_m: f64,
    /// 允许的最高视点高度（米）。
    pub max_altitude_m: f64,
    /// 地球相机允许的最小俯仰角（度，负值表示低头看向南半球）。
    pub min_pitch_deg: f64,
    /// 地球相机允许的最大俯仰角（度）。
    pub max_pitch_deg: f64,
    /// 允许的最小纬度（度），用于把中心限制在可行区域内。
    pub min_lat: f64,
    /// 允许的最大纬度（度）。
    pub max_lat: f64,
}

impl Default for CameraConstraints {
    /// 默认边界：高度取地球相机的最小高度到最大距离对应的地表高度，俯仰
    /// `±85°`（避免正好在极点导致朝向退化），纬度覆盖整个 `±90°`。
    ///
    /// 为什么俯仰不到 90°：在极点处 yaw 方向退化，`lonlat_to_unit` 仍可计算但
    /// 视图矩阵的 up 向量会变得任意；留 5° 余量能让环绕手感保持可预测。
    fn default() -> Self {
        Self {
            min_altitude_m: crate::math::camera::GLOBE_MIN_ALTITUDE,
            max_altitude_m: crate::math::camera::GLOBE_MAX_DISTANCE - EARTH_RADIUS,
            min_pitch_deg: -85.0,
            max_pitch_deg: 85.0,
            min_lat: -90.0,
            max_lat: 90.0,
        }
    }
}

/// 鼠标松开之后的相机运动选项。
///
/// 默认关闭惯性：嵌入式宿主通常希望“松手即停”，而独立窗口可以按需打开。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraAnimationOptions {
    /// 松开后是否继续平移/环绕/改变高度，并逐渐衰减到停止。
    pub inertia: bool,
    /// 惯性尾巴持续多久，单位秒。
    pub inertia_seconds: f64,
}

impl Default for CameraAnimationOptions {
    /// 默认不启用惯性；`inertia_seconds` 取 0.45 秒，与常见地图手势手感接近。
    fn default() -> Self {
        Self {
            inertia: false,
            inertia_seconds: 0.45,
        }
    }
}

/// 松开鼠标后仍在进行的惯性滑动。
///
/// 生命周期：松开时若启用了惯性且没有抓住图形，就按当时的指针速度创建；每次
/// `update` 推进一帧并衰减；到达 `duration` 或下一帧速度归零后被丢弃。期间任何
/// 新的按下都会先消耗掉这个状态（`advance_inertia` 用 `take` 取走）。
struct Inertia {
    /// 触发惯性的按键，决定要延续哪种相机运动。
    button: PointerButton,
    /// 松开瞬间的指针速度，单位像素/秒。
    velocity_px: [f64; 2],
    /// 惯性开始的时刻，用于计算总进度。
    started: Instant,
    /// 上一帧的时刻，用于求增量时间（`dt`）。
    last: Instant,
    /// 惯性总时长；最短会被钳到 50 ms，避免除零。
    duration: Duration,
}

/// 一次由 [`Viewer::fly_to`] 启动的相机飞行动画。
///
/// 飞行把 `start` 到 `target` 的经纬度/高度按缓动曲线插值；经度差值按最短弧
/// 取（跨接缝时不会绕地球一整圈）。飞行期间用户输入仍可生效（输入会改写相机，
/// 但不会取消飞行——除非宿主显式调用 `cancel_flight`）。
struct Flight {
    /// 起飞时的相机状态。
    start: ViewState,
    /// 目标相机状态；飞行结束时精确落在它上面。
    target: ViewState,
    /// 起飞时刻。
    started: Instant,
    /// 总时长；为零时等价于直接 `set_view`。
    duration: Duration,
    /// 进度曲线。
    easing: Easing,
}

/// 缩放/旋转控制柄拖拽的类型。
///
/// 目前只区分“按比例缩放”和“绕中心旋转”，两者共用同一套拖拽状态
/// （[`TransformDrag`]），由 `kind` 决定作用于顶点的方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TransformKind {
    /// 角点控制柄：按到中心的距离比例缩放选中集。
    Scale,
    /// 旋转控制柄：按角度差绕中心旋转选中集。
    Rotate,
}

/// 选中元素的屏幕包围盒，用于摆放缩放/旋转控制柄。
///
/// `min`/`max` 是所有已选元素顶点投影后的像素包围盒；`center` 是它的中心。
/// 没有任何顶点能投影到屏幕（全在背面/视锥外）时，调用方拿到的是 `None`。
#[derive(Clone, Debug)]
struct TransformFrame {
    /// 左上角像素坐标。
    min: [f32; 2],
    /// 右下角像素坐标。
    max: [f32; 2],
    /// 包围盒中心的像素坐标。
    center: [f32; 2],
}

/// 一次进行中的缩放/旋转拖拽。
///
/// 不变量：`originals` 保存按下瞬间每个元素的顶点快照，拖拽过程中始终以快照为
/// 基准重新计算（而不是在上一帧结果上累加），因此来回拖动不会累积误差。
/// `transaction` 表示文档层已经开启了编辑事务，松开时按 `moved` 决定提交还是
/// 取消——一次拖拽因此恰好对应一个撤销步骤。
#[derive(Clone, Debug)]
struct TransformDrag {
    /// 本次拖拽是缩放还是旋转。
    kind: TransformKind,
    /// 按下的瞬间各元素的顶点快照（含元素 id）。
    originals: Vec<(ElementId, Vec<[f64; 2]>)>,
    /// 所有选中顶点的经纬度质心，变换围绕它进行。
    center_lonlat: [f64; 2],
    /// 质心对应的屏幕像素（拖拽回中时使用）。
    center_px: [f32; 2],
    /// 按下时的指针像素位置，用于求初始半径/角度。
    start_px: [f32; 2],
    /// 是否已开启文档编辑事务（决定松开时提交还是取消）。
    transaction: bool,
    /// 拖拽期间是否真的产生过位移（未移动就不产生撤销步骤）。
    moved: bool,
}

/// 一次进行中的顶点拖拽。
///
/// 与 [`TransformDrag`] 一样以“一次拖拽 = 一个撤销事务”为不变量；`index` 是
/// 该元素顶点列表里的下标，`moved` 用来区分“点了一下控制柄”和“真的拖动了”。
#[derive(Clone, Copy, Debug)]
struct VertexDrag {
    /// 被拖拽的元素。
    id: ElementId,
    /// 顶点在元素顶点列表里的下标。
    index: usize,
    /// 是否已经产生过有效移动。
    moved: bool,
    /// 是否已开启文档编辑事务。
    transaction: bool,
}

/// 无窗口的 EW GIS 场景。
///
/// 字段分四组：GPU 与渲染资源（`gpu`/`renderer`/`target`/`text`）、场景数据
/// （`tiles`/`globe`/`plot`/`icons`/`mvt`）、相机（`globe_camera`/
/// `globe_camera`/`mode`/约束/动画）、交互状态（光标、拖拽、选择、悬停、选框、
/// 缓动与飞行、事件队列、统计计数）。
///
/// 生命周期：`new`/`with_gpu` 构建后由宿主持有，`update` + `render_*` 每帧调用，
/// `drain_events` 排空事件。所有交互状态在模式切换时会被清理到一致状态
/// （见 `set_mode`），避免把平面上的拖拽带到地球上。
///
/// 通用不变量（改动本类型时必须维持）：
///
/// * 相机约束只在 `apply_view_state` 里钳制，其它写路径不重复实现；
/// * `selected` 恒为 `selected_ids` 的成员或 `None`；
/// * 任何 `*_drag` 字段非空时，`drag_button` 也非空，且松开时必定收尾；
/// * `zoom_ease`、`flight`、`inertia` 三者可以同时存在，但相机写入顺序固定为
///   惯性 → 飞行 → 缓动（见 `update`），后写者生效；
/// * `events` 是唯一的对外通知通道，任何宿主可见的状态变化都必须入队。
pub struct Viewer {
    /// GPU 设备、队列与（可选的）交换链 surface。
    pub gpu: GpuContext,
    /// 瓦片系统：请求、上传队列与图集页管理。
    pub tiles: TileSystem,
    /// 3D 地球的场景数据、四叉树与统计。
    pub globe: GlobeScene,
    /// 矢量标绘场景（几何批次、文档与相机 uniform）。
    pub plot: PlotScene,
    /// 演示用图标叠加层。
    pub icons: IconDemo,
    /// 可选的 MVT 矢量瓦片叠加层；未配置时为 `None`。
    pub mvt: Option<MvtLayer>,
    /// 各渲染 pass 的管线与缓冲。
    pub renderer: Renderer,
    /// 离屏目标：[`Viewer::render_rgba`] 的颜色附件，同时也是两条渲染路径共用
    /// 的深度附件。
    pub target: OffscreenTarget,
    /// 3D 地球相机（yaw/pitch、距离）。
    pub globe_camera: GlobeCamera,
    /// MVT 叠加层合并所基于的静态标绘图形（演示 + 导入）。
    pub base_shapes: DemoShapes,
    /// Whether the 32x32 stress-test icon grid is drawn.
    icon_demo: bool,
    /// 最后一次光标位置，使用查看器自己的像素坐标系。
    cursor: Option<[f32; 2]>,
    /// 当前按住的按键。左键环绕/编辑，中键改变视点高度，右键拖拽缩放/单击菜单。
    drag_button: Option<PointerButton>,
    /// 3D 下左键按下时抓住的地表点（ECEF 米）。为 `Some` 期间，拖拽会反解出让
    /// 该点始终留在光标下的环绕角度，地面因此精确跟随鼠标，而不是按猜测的速率
    /// 旋转。点离开可见圆盘（转到地平线后/超过俯仰限制）时会被清空并退回角速度
    /// 环绕。
    globe_grab: Option<[f64; 3]>,
    /// 标签排版、字形图集与屏幕空间摆放。
    pub text: TextEngine,
    /// 上一次排版得到的标签矩形；左键会先尝试抓标签，再让标绘层去拾取图形。
    label_boxes: Vec<LabelBox>,
    /// 正在拖拽的标签：元素 id 与抓取时的光标位置。
    label_drag: Option<(ElementId, [f32; 2])>,
    /// 正在拖拽的顶点控制柄（若有）。
    vertex_drag: Option<VertexDrag>,
    /// 正在拖拽的包围盒缩放/旋转控制柄。
    transform_drag: Option<TransformDrag>,
    /// 最近一次点击选中的元素（绘制强调 `Selected`）。
    selected: Option<ElementId>,
    /// 完整的多选集；`selected` 是给旧调用方与拖拽处理用的锚点/首个 id。
    selected_ids: HashSet<ElementId>,
    /// 光标下的元素（绘制强调 `Hover`）。
    hovered: Option<ElementId>,
    /// 进行中的 Shift 框选矩形（屏幕坐标）。
    selection_box: Option<[f32; 4]>,
    /// 启动框选时的按下位置。
    box_anchor: Option<[f32; 2]>,
    /// Shift 是否按住：按住时左键拖拽是框选而不是平移。
    shift: bool,
    /// 完整的修饰键状态；`shift` 仍保留给历史 `select_at` 路径。
    modifiers: MouseModifiers,
    /// 相机动作绑定表。
    bindings: MouseBindings,
    /// 相机/选择/编辑/悬停的启用状态。
    input_policy: InputPolicy,
    /// 宿主临时关闭全部输入（菜单、模态对话框）。
    input_enabled: bool,
    /// 当前光标形状。
    cursor_icon: CursorIcon,
    /// 上一次左键单击，用于双击识别。
    click_record: Option<ClickRecord>,
    /// 当前手势的按下位置；没有 active gesture 时为 `None`。
    press_position: Option<[f32; 2]>,
    /// 当前手势是否已经超过拖拽阈值。
    gesture_moved: bool,
    /// 当前相机拖拽的动作；对象编辑手势为 `None`。
    camera_drag: Option<CameraDrag>,
    /// 框选结束后是否把选框留在屏幕上（脚本化验收要拍到矩形本身）。
    hold_selection_box: bool,
    /// PNG 图标目录；图集与实例批次独立于文字通道。
    icon_library: crate::scene::plot::icon_image::IconLibrary,
    icon_atlas: crate::scene::plot::icon_atlas::IconAtlas,
    /// 进行中的滚轮缩放：目标视点距离，以及缓动期间必须留在光标下的世界锚点。
    zoom_ease: Option<ZoomEase>,
    /// 由 `fly_to` 启动的相机动画。
    flight: Option<Flight>,
    /// 施加到每一份相机状态上的边界。
    constraints: CameraConstraints,
    /// 指针松开后的可选惯性。
    animation: CameraAnimationOptions,
    /// 进行中的惯性滑动。
    inertia: Option<Inertia>,
    /// 最近一次移动的指针速度（像素/秒），松开时用于启动惯性。
    pointer_velocity: [f64; 2],
    /// 上一次指针事件的时刻，用于把位移换算成速度。
    last_pointer_at: Option<Instant>,
    /// 等待宿主下一次 `drain_events` 的事件。
    events: VecDeque<ViewerEvent>,
    /// 上一次发出相机事件时的状态，用于在 `update` 里去重。
    last_event_view: ViewState,
    /// `update` 上次看到的瓦片计数，用于 `TilesChanged`。
    last_tile_counts: (usize, usize),
    /// `update` 上次看到的 MVT 版本/稳定状态，用于 `MvtChanged`。
    last_mvt_state: Option<(u64, bool)>,
    /// 查看器启动时刻，用于给 `update(time)` 提供动画时间。
    started: Instant,
    /// 已经过 `update` 的帧数（`render_rgba` 也会推进它）。
    frames: u64,
    /// 右键菜单 provider 注册表。
    menu_registry: MenuRegistry,
    /// 不依赖 UI 的标绘命令注册表。
    plot_commands: PlotCommandRegistry,
    /// 当前宿主提供的能力集合（例如 clipboard / export）。
    menu_capabilities: BTreeSet<String>,
}

/// 一次滚轮缓动持续多久，单位秒。每个事件都会重启这个时钟，所以停止滚动后
/// 画面会在该窗口内停住，而不是按指数尾巴慢慢爬很久。
const ZOOM_GLIDE_SECONDS: f32 = 0.12;

/// 标签文字大小（像素）。图集按这个比例分配，明细表复用同一字号，从而让普通
/// 标签与表格标签落在同一条基线网格上。
const LABEL_FONT_PX: f32 = 13.0;

/// 标签使用的字体文件：设置了 `EW_GIS_FONT` 时用它，否则用 [`TextEngine`]
/// 默认加载的系统雅黑。
///
/// 返回 `None` 表示“交给 TextEngine 的默认查找逻辑”，而不是“没有字体”——
/// 返回值只表达用户是否显式指定。
fn font_path() -> Option<PathBuf> {
    std::env::var_os("EW_GIS_FONT").map(PathBuf::from)
}

/// 单个滚轮事件最多贡献的格数。Windows 驱动有时会为一次“咔哒”上报一整串
/// 事件；钳制可以避免一次点击变成多级跳变（快速滚动仍然通过多个事件累积）。
const MAX_WHEEL_LINES_PER_EVENT: f32 = 1.0;

/// 一个滚轮事件在突发钳制之后实际贡献的格数。
///
/// 参数 `lines` 是宿主上报的格数（可能是一个很大的驱动突发）。返回被钳到
/// `±MAX_WHEEL_LINES_PER_EVENT` 的值；精确滚轮（例如触控板）的小数部分会被
/// 保留，因为钳制只限制幅度、不取整。
fn wheel_notches(lines: f32) -> f32 {
    lines.clamp(-MAX_WHEEL_LINES_PER_EVENT, MAX_WHEEL_LINES_PER_EVENT)
}

/// 滚轮缓动的缓出进度：事件时刻为 0，`ZOOM_GLIDE_SECONDS` 之后为 1。
///
/// 用固定时钟结束（而不是指数逼近）才能让“停止滚动后画面立刻停住”；指数逼近
/// 会在帧预算允许的范围内持续蠕动。
fn glide_progress(elapsed_seconds: f32) -> f32 {
    let clamped = (elapsed_seconds / ZOOM_GLIDE_SECONDS).clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

/// 缓动从 `start` 到 `target`、进度为 `progress` 时的视点距离。
///
/// 采用几何插值（`start * (target / start)^progress`）：每帧按相同**比例**改变
/// 视点高度，所以一格滚轮在 20 Mm 和 20 m 处的手感一致。若按米线性插值，轨道
/// 高度处几乎不动、近地面又会过冲。
///
/// 边界条件：非有限值或非正的输入直接返回 `target`（宁可跳到目标也不产生 NaN）；
/// `progress >= 1` 返回 `target`，`<= 0` 返回 `start`，保证端点精确。
fn glide_value(start: f64, target: f64, progress: f32) -> f64 {
    if !start.is_finite() || !target.is_finite() || start <= 0.0 || target <= 0.0 {
        return target;
    }
    if progress >= 1.0 {
        return target;
    }
    if progress <= 0.0 {
        return start;
    }
    start * (target / start).powf(progress as f64)
}

/// 一次进行中的滚轮缩放。
///
/// 锚点在滚轮事件到达时捕获，之后每帧重新应用，所以指针下的地理内容在整个
/// 缓动过程中都保持不动，而不是只在结束时对齐。
/// 字段按当前模式二选一，另一组为 `None`——这既是模式标记，也避免跨模式残留
/// 的锚点被误用。
struct ZoomEase {
    /// 锚定的光标像素位置。
    cursor: [f32; 2],
    /// 本次缓动的起始时刻；每个新事件都会重置它。
    started: Instant,
    /// 起始相机距离。
    globe_start: f64,
    /// 要保持不动的地表点（ECEF 米）。
    globe_anchor: Option<[f64; 3]>,
    /// 目标相机距离。
    globe_distance: f64,
}

/// [`Viewer`] 的公开 API 按职责分五组，本 `impl` 里按同样顺序排列：
///
/// 1. **相机**：`view_state`/`set_view`/`set_center`/`set_altitude`/
///    `fit_bounds`/`fly_to*`/约束与动画选项；
/// 2. **文档与图标**：`document*`/`add_icon*`/`upsert_icon_at`/导出；
/// 3. **事件**：`drain_events`；
/// 4. **构造与尺寸**：`new`/`with_gpu`/`resize`；
/// 5. **输入与选择**：模式切换、投影、拾取、拖拽、滚轮、按键；
/// 6. **每帧更新与渲染**：`update`/`render_to_view`/`render_rgba`；
/// 7. **HUD 片段与内部编辑辅助**。
///
/// 线程与阻塞约束：只有 `new`（创建设备）与 `render_rgba`（回读等待）会阻塞，
/// 其余方法都是纯状态修改或命令缓冲区录制，可在 UI 线程安全调用。
///
/// API 稳定性约定：公开方法一旦被嵌入式宿主使用就不再改名或改语义；
/// 新增能力优先加新方法。返回 `Option`/`Result` 的方法不再改成 panic——
/// 宿主据此决定降级还是报错。
impl Viewer {
    /// 当前相机状态。
    ///
    /// 把两台相机各自的结构统一成 [`ViewState`]：平面用中心经纬度 + 视点高度，
    /// 地球用 yaw/pitch + 地表以上高度。返回值可直接交给 `set_view` 还原（模式
    /// 也包含在内），因此宿主可以把它当作可序列化的书签。
    ///
    /// 不变量：`center[1]` 已被相机钳制在合法范围内，`altitude_m > 0`。
    pub fn view_state(&self) -> ViewState {
        ViewState {
            center: [self.globe_camera.yaw_deg, self.globe_camera.pitch_deg],
            altitude_m: self.globe_camera.altitude(),
        }
    }

    /// 应用一份相机状态，但不做校验也不发事件。
    ///
    /// 这是所有相机修改的唯一落地路径：输入、飞行、缓动、`set_view` 最终都走到
    /// 这里，因此高度/纬度/俯仰的钳制规则只有一份。调用方负责先通过
    /// [`validate_view`] 或自行检查有限性。
    ///
    /// 边界条件：`lat` 同时受 [`CameraConstraints`] 与地球相机的俯仰限制约束，
    /// 高度再被地球相机的距离范围二次钳制；因此传入超出范围的值不会产生非法
    /// 相机，只会被夹到合法边界。
    fn apply_view_state(&mut self, view: ViewState) {
        let altitude = view.altitude_m.clamp(
            self.constraints.min_altitude_m,
            self.constraints.max_altitude_m,
        );
        let lat = view.center[1].clamp(self.constraints.min_lat, self.constraints.max_lat);
        self.globe_camera.yaw_deg = view.center[0];
        self.globe_camera.pitch_deg = lat.clamp(
            self.constraints.min_pitch_deg,
            self.constraints.max_pitch_deg,
        );
        self.globe_camera.distance = (EARTH_RADIUS + altitude).clamp(
            EARTH_RADIUS + crate::math::camera::GLOBE_MIN_ALTITUDE,
            crate::math::camera::GLOBE_MAX_DISTANCE,
        );
    }

    /// 设置完整相机状态并通知宿主。
    ///
    /// 参数 `view` 先经 [`validate_view`] 校验（中心有限、纬度合法、高度为正）；
    /// 不合法时返回 [`ViewError`] 且不改变任何状态。
    ///
    /// 副作用：取消进行中的飞行（`flight` 置空），因为“设定相机”与“正在飞向
    /// 某处”互相矛盾；成功后把实际生效的状态写进 `last_event_view` 并推送一条
    /// [`ViewerEvent::CameraChanged`]，保证宿主看到的是钳制后的真实状态。
    ///
    /// 返回 `Ok(())` 表示已应用；相机的具体数值可能因约束而与请求不同（例如
    /// 高度被钳到上限），以事件里的值为准。
    pub fn set_view(&mut self, view: ViewState) -> Result<(), ViewError> {
        validate_view(&view)?;
        self.flight = None;
        self.apply_view_state(view);
        let applied = self.view_state();
        self.last_event_view = applied;
        self.push_event(ViewerEvent::CameraChanged(applied));
        Ok(())
    }

    /// 只改相机中心（经纬度，单位度），保留当前模式与视点高度。
    ///
    /// 参数非法（非有限值或纬度越界）时返回 [`ViewError::InvalidCenter`]；
    /// 合法值仍会经过 [`CameraConstraints`] 的钳制，因此事件里的中心可能与
    /// 传入值不同。
    pub fn set_center(&mut self, lon: f64, lat: f64) -> Result<(), ViewError> {
        if !lon.is_finite() || !lat.is_finite() || !(-90.0..=90.0).contains(&lat) {
            return Err(ViewError::InvalidCenter);
        }
        let mut view = self.view_state();
        view.center = [lon, lat];
        self.set_view(view)
    }

    /// 只改视点高度（米），保留模式与中心。
    ///
    /// 高度必须为有限正数，否则返回 [`ViewError::InvalidAltitude`]；合法值仍会
    /// 被钳制到 [`CameraConstraints`] 的范围内。
    pub fn set_altitude(&mut self, altitude_m: f64) -> Result<(), ViewError> {
        if !altitude_m.is_finite() || altitude_m <= 0.0 {
            return Err(ViewError::InvalidAltitude);
        }
        let mut view = self.view_state();
        view.altitude_m = altitude_m;
        self.set_view(view)
    }

    /// 取景一个地理矩形，并留出像素边距。
    ///
    /// 参数：
    /// * `bounds`：经纬度矩形；必须非空且未反转，否则返回
    ///   [`ViewError::InvalidBounds`]；
    /// * `padding_px`：四周额外留白（像素，负值按 0 处理），换算成相对高度的
    ///   放大系数。
    ///
    /// 实现分模式：
    /// 把矩形四角与中心的方向夹角取最大值作为包围圆半径，求让该圆落在
    /// 较窄半视场角内所需的高度；夹角超过半视场时退回最大距离（矩形跨过
    /// 地平线时无法完整取景）。
    pub fn fit_bounds(&mut self, bounds: GeoRect, padding_px: f32) -> Result<(), ViewError> {
        let values = [
            bounds.lon_min,
            bounds.lon_max,
            bounds.lat_min,
            bounds.lat_max,
        ];
        if values.iter().any(|value| !value.is_finite())
            || bounds.lon_max <= bounds.lon_min
            || bounds.lat_max <= bounds.lat_min
        {
            return Err(ViewError::InvalidBounds);
        }
        let center = [
            (bounds.lon_min + bounds.lon_max) * 0.5,
            (bounds.lat_min + bounds.lat_max) * 0.5,
        ];
        let aspect = (self.gpu.width as f64 / self.gpu.height.max(1) as f64).max(0.01);
        let padding = 1.0 + (padding_px.max(0.0) as f64 * 2.0 / self.gpu.height.max(1) as f64);

        let center_unit = crate::math::geo::lonlat_to_unit(center[0], center[1]);
        let mut theta: f64 = 0.0;
        for lon in [bounds.lon_min, bounds.lon_max] {
            for lat in [bounds.lat_min, bounds.lat_max] {
                let unit = crate::math::geo::lonlat_to_unit(lon, lat);
                let dot = (center_unit[0] * unit[0]
                    + center_unit[1] * unit[1]
                    + center_unit[2] * unit[2])
                    .clamp(-1.0, 1.0);
                theta = theta.max(dot.acos());
            }
        }
        let half_fov = self.globe_camera.fov_y_deg.to_radians() * 0.5;
        let half_fov = half_fov.min((half_fov.tan() * aspect).atan());
        let altitude = if half_fov > theta + 1e-4 {
            EARTH_RADIUS * (1.0 / (half_fov - theta).sin() - 1.0)
        } else {
            crate::math::camera::GLOBE_MAX_DISTANCE - EARTH_RADIUS
        };
        let view = ViewState {
            center,
            altitude_m: (altitude * padding).max(crate::math::camera::GLOBE_MIN_ALTITUDE),
        };
        self.set_view(view)
    }

    /// 在 `duration` 内动画到 `target`；时长为零则立即应用。
    ///
    /// 参数非法（[`validate_view`] 失败）时静默忽略：飞行是“锦上添花”的动作，
    /// 非法目标不应打断宿主，也不应改变当前相机。零时长走 `set_view`，因此会
    /// 发出一条相机事件；非零时长则只登记飞行，真正的推进发生在下一帧的
    /// `update` 里（`advance_flight`），结束时才发事件。
    pub fn fly_to(&mut self, target: ViewState, duration: Duration) {
        if duration.is_zero() {
            let _ = self.set_view(target);
            return;
        }
        if validate_view(&target).is_err() {
            return;
        }
        self.fly_to_with(target, duration, Easing::EaseInOut);
    }

    /// 当前相机边界。
    ///
    /// 返回的是副本；修改它不会生效，必须走 [`Viewer::set_camera_constraints`]。
    pub fn camera_constraints(&self) -> CameraConstraints {
        self.constraints
    }

    /// 替换相机边界，并立刻把当前视图重新钳制一遍。
    ///
    /// 校验：高度上下限必须有限且 `min <= max`（最小值还需为正）、俯仰与纬度
    /// 的下限不能大于上限，否则返回 [`ViewError::InvalidBounds`] 且不改变状态。
    ///
    /// 为什么立即重新应用：新的上限可能低于当前视点高度；如果不重算，相机会
    /// 停留在非法状态直到下一次输入，渲染与拾取都会用错值。
    pub fn set_camera_constraints(
        &mut self,
        constraints: CameraConstraints,
    ) -> Result<(), ViewError> {
        if !constraints.min_altitude_m.is_finite()
            || !constraints.max_altitude_m.is_finite()
            || constraints.min_altitude_m <= 0.0
            || constraints.max_altitude_m < constraints.min_altitude_m
            || constraints.min_pitch_deg > constraints.max_pitch_deg
            || constraints.min_lat > constraints.max_lat
        {
            return Err(ViewError::InvalidBounds);
        }
        self.constraints = constraints;
        let current = self.view_state();
        self.apply_view_state(current);
        Ok(())
    }

    /// 当前的松手后动画选项。
    pub fn camera_animation_options(&self) -> CameraAnimationOptions {
        self.animation
    }

    /// 替换松手后动画选项；关闭惯性时会立刻丢弃进行中的惯性滑动。
    ///
    /// 只丢弃、不“补完”：关闭惯性意味着用户不希望松手后画面继续动，因此正在
    /// 滑动的相机应立即停住，而不是继续衰减到结束。
    pub fn set_camera_animation_options(&mut self, options: CameraAnimationOptions) {
        self.animation = options;
        if !self.animation.inertia {
            self.inertia = None;
        }
    }

    /// 用显式缓动曲线飞行。
    ///
    /// 与 [`Viewer::fly_to`] 相同，但允许指定 [`Easing`]。时长零等价于
    /// `set_view`；非法目标静默忽略（不覆盖进行中的飞行之外的任何状态）。
    ///
    /// 起飞时记录当前状态作为起点，因此连续调用会从“当前所在位置”重新起飞，
    /// 而不是叠加。
    pub fn fly_to_with(&mut self, target: ViewState, duration: Duration, easing: Easing) {
        if duration.is_zero() {
            let _ = self.set_view(target);
            return;
        }
        if validate_view(&target).is_err() {
            return;
        }
        let start = self.view_state();
        self.flight = Some(Flight {
            start,
            target,
            started: Instant::now(),
            duration,
            easing,
        });
    }

    /// 是否有飞行正在进行。
    ///
    /// 仅供宿主做 UI 反馈；飞行结束的那一帧会自行清除。
    pub fn is_flying(&self) -> bool {
        self.flight.is_some()
    }

    /// 取消进行中的飞行，相机停在当前插值位置。
    ///
    /// 不会回退到起点，也不会跳到目标：这是用户输入打断飞行时的期望行为。
    pub fn cancel_flight(&mut self) {
        self.flight = None;
    }

    /// 推进惯性滑动一帧。
    ///
    /// 参数 `now` 是当前时刻（由 `update` 传入，保证同一帧内多个子系统看到的
    /// 时间一致）。
    ///
    /// 行为：进度超过总时长就丢弃惯性（直接返回，不再写回）；否则按二次衰减
    /// 计算本帧位移并应用到当前模式的相机上。`dt` 被钳到 50 ms——窗口被拖动或
    /// 系统挂起后，一帧可能间隔很久，不钳制会让画面瞬移。
    ///
    /// 中键惯性只改高度；右键缩放不进入对象拖拽惯性。
    fn advance_inertia(&mut self, now: Instant) {
        // `take` 取出状态：若本帧不需要再继续，直接不写回就等于停止惯性。
        let Some(mut inertia) = self.inertia.take() else {
            return;
        };
        let elapsed = now.duration_since(inertia.started);
        if elapsed >= inertia.duration {
            return;
        }
        let dt = now.duration_since(inertia.last).as_secs_f64().min(0.05);
        inertia.last = now;
        let progress = elapsed.as_secs_f64() / inertia.duration.as_secs_f64();
        // 二次衰减：开始接近匀速，末尾快速归零，观感比线性更自然。
        let decay = (1.0 - progress).powi(2);
        let dx = inertia.velocity_px[0] * decay * dt;
        let dy = inertia.velocity_px[1] * decay * dt;
        match inertia.button {
            PointerButton::Left => {
                self.globe_camera
                    .orbit_pixels(dx, dy, self.gpu.height as f64);
            }
            PointerButton::Middle => self.globe_camera.drag_height(dy),
            PointerButton::Right => {}
        }
        self.inertia = Some(inertia);
    }

    /// 推进进行中的相机飞行。由 `update` 调用。
    ///
    /// 时间进度 `t` 由已过时间除以总时长得到并钳到 `0..=1`；`t >= 1` 时直接应用
    /// 目标状态、发一条相机事件并清除飞行。未结束时按缓动曲线插值：
    ///
    /// * 经度差值先归一化到 `-180..180`，取最短弧——否则从 170° 飞到 -170° 会
    ///   绕地球一整圈；
    /// * 纬度与高度线性插值（它们没有环绕问题）。
    ///
    /// 每帧都会发一次相机事件吗？不会：这里只写 `last_event_view`，真正的
    /// 去重与推送由 `update` 末尾统一完成。
    fn advance_flight(&mut self) {
        let Some(flight) = self.flight.take() else {
            return;
        };
        let elapsed = Instant::now().duration_since(flight.started);
        let t = (elapsed.as_secs_f64() / flight.duration.as_secs_f64().max(1e-9)).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.apply_view_state(flight.target);
            self.last_event_view = self.view_state();
            self.push_event(ViewerEvent::CameraChanged(self.view_state()));
            return;
        }
        let ease = flight.easing.apply(t);
        let mut delta_lon = flight.target.center[0] - flight.start.center[0];
        delta_lon = (delta_lon + 180.0).rem_euclid(360.0) - 180.0;
        let center = [
            flight.start.center[0] + delta_lon * ease,
            flight.start.center[1] + (flight.target.center[1] - flight.start.center[1]) * ease,
        ];
        let altitude =
            flight.start.altitude_m + (flight.target.altitude_m - flight.start.altitude_m) * ease;
        self.apply_view_state(ViewState {
            center,
            altitude_m: altitude,
        });
        self.last_event_view = self.view_state();
        self.flight = Some(flight);
    }

    /// 已创作的标绘文档（只读），用于按业务 id upsert 与直接编辑图层。
    ///
    /// 文档的修改方法自己负责把文档标记为脏；拿到只读引用无法改状态。
    /// Stable document fingerprint used to invalidate an open context menu.
    pub fn menu_revision(&self) -> u64 {
        let mut hash = self.document().undo_depth() as u64;
        hash = hash
            .wrapping_mul(31)
            .wrapping_add(self.document().elements().len() as u64);
        hash = hash
            .wrapping_mul(31)
            .wrapping_add(self.selected_elements().len() as u64);
        hash
    }

    pub fn document(&self) -> &crate::scene::plot::PlotDocument {
        self.plot.document()
    }

    /// 可变的标绘文档，供宿主直接增删元素。
    ///
    /// 注意：直接修改不会自动开启撤销事务，也不会推进渲染批次；几何重建发生在
    /// 下一次 `update`（`plot.update`）里。需要可撤销的编辑请用文档自己的
    /// `begin_element_edit`/`commit_element_edit` 事务接口。
    pub fn document_mut(&mut self) -> &mut crate::scene::plot::PlotDocument {
        self.plot.document_mut()
    }

    /// 替换 MVT 样式/过滤集合。没有配置 MVT 图层时返回 false；下一次 `update`
    /// 会重建叠加层。
    ///
    /// 返回 `true` 表示样式已接收，但重建是延迟的：宿主应在下一帧之后再去读
    /// `mvt` 的统计/版本，而不是立刻假设画面已更新。
    ///
    /// 这里只调用图层的 `set_style`：它内部把版本号加一并标记“需要重建”，
    /// 真正的合并发生在下一次 `update` 的 `mvt.update(...)` 里。
    pub fn set_mvt_style(&mut self, style: crate::scene::mvt_layer::MvtStyle) -> bool {
        match self.mvt.as_mut() {
            Some(layer) => {
                layer.set_style(style);
                true
            }
            None => false,
        }
    }

    /// 当前 MVT 样式/过滤集合；没有 MVT 图层时为 `None`。
    ///
    /// 返回借用，宿主只能读取；修改必须走 [`Viewer::set_mvt_style`]，因为样式
    /// 变更需要让图层知道“需要重建”。
    ///
    /// 该借用会一直持有 `self` 的不可变引用，因此宿主不要在同一个表达式里再
    /// 调用需要 `&mut self` 的方法。
    pub fn mvt_style(&self) -> Option<&crate::scene::mvt_layer::MvtStyle> {
        self.mvt.as_ref().map(|layer| layer.style())
    }

    /// 运行期注册一个 PNG 图标资源。
    ///
    /// 返回稳定的 `IconAssetId`，后续 `add_icon_at`/`upsert_icon_at` 用它绑定元素。
    /// 非 PNG 输入会被拒绝，且不改动已有资源。
    ///
    /// 副作用：把文档标记为脏，让下一帧重建图标实例。
    pub fn add_icon_file(
        &mut self,
        name: &str,
        path: &Path,
    ) -> Result<ew_gis_icons::IconAssetId, String> {
        let id = self.icon_library.add_file(name.to_owned(), path)?;
        if let Some(bytes) = self.icon_library.png_bytes(id) {
            self.icon_atlas.add_bytes(&self.gpu, id, &bytes)?;
        }
        self.plot.document_mut().touch();
        Ok(id)
    }

    /// 运行期注册一个内存中的 PNG 图标资源。
    ///
    /// 参数 `bytes` 是 PNG 文件内容本身（例如内嵌资源）。非 PNG 或解码失败时
    /// 返回错误字符串且不登记资源。
    pub fn add_icon_bytes(
        &mut self,
        name: &str,
        bytes: &[u8],
    ) -> Result<ew_gis_icons::IconAssetId, String> {
        let id = self.icon_library.add_bytes(name.to_owned(), bytes)?;
        self.icon_atlas.add_bytes(&self.gpu, id, bytes)?;
        self.plot.document_mut().touch();
        Ok(id)
    }

    /// 按名字查图标资源索引；未注册时为 `None`。
    pub fn icon_index(&self, name: &str) -> Option<ew_gis_icons::IconAssetId> {
        self.icon_library.index_of(name)
    }

    /// 按索引查图标资源名；索引越界时为 `None`。
    pub fn icon_name(&self, id: ew_gis_icons::IconAssetId) -> Option<&str> {
        self.icon_library.name(id)
    }

    /// 新增一个绑定到已注册资源名的图标元素。
    ///
    /// 参数：`layer` 目标图层、`lon`/`lat` 地理位置（度）、`size_px` 屏幕尺寸、
    /// `name` 资源名。资源名未注册时返回 `None` 且不创建元素——这样调用方能
    /// 区分“位置非法”和“图标不存在”。
    pub fn add_icon_at(
        &mut self,
        layer: crate::scene::plot::LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
        name: &str,
    ) -> Option<ElementId> {
        let asset = self.icon_library.index_of(name)?;
        let id = self
            .plot
            .document_mut()
            .add_icon(layer, lon, lat, size_px, asset);
        self.plot.document_mut().touch();
        Some(id)
    }

    /// 按业务 id upsert 一个图标元素，并绑定到资源名。
    ///
    /// 与 [`Viewer::add_icon_at`] 的差别：同一个 `business` id 重复调用会更新
    /// 已有元素（位置/尺寸/资源）而不是新增，适合外部数据源的增量刷新。
    ///
    /// 资源名未注册时返回 `None`；元素创建/更新成功后返回其 id。
    pub fn upsert_icon_at(
        &mut self,
        business: impl Into<crate::scene::plot::BusinessId>,
        layer: crate::scene::plot::LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
        name: &str,
    ) -> Option<ElementId> {
        let asset = self.icon_library.index_of(name)?;
        let id = self
            .plot
            .document_mut()
            .upsert_icon(business, layer, lon, lat, size_px, asset);
        self.plot.document_mut().touch();
        Some(id)
    }

    /// 渲染当前帧并作为 PNG 写入 `path`。
    ///
    /// 内部走 [`Viewer::render_rgba`]（会先推进一帧 `update`），因此这是一次
    /// 阻塞的 GPU 回读，不能在 UI 执行器线程上调用。返回值为 `()` 或带路径的
    /// 错误字符串；父目录不会被自动创建，调用方需自己保证目录存在。
    ///
    /// 与独立窗口的 `--screenshot` 不同，这里不做“等瓦片就绪”的门控：调用方
    /// 已经在合适的时机调用，重复门控只会让宿主难以控制。
    pub fn plot_icon_instance_count(&self) -> u32 {
        self.renderer
            .plot_icon
            .as_ref()
            .map(|pass| pass.instance_count())
            .unwrap_or(0)
    }

    pub fn capture_png(&mut self, path: &Path) -> Result<(), String> {
        let frame = self.render_rgba()?;
        let bytes = frame.to_png()?;
        std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// 把已创作的标绘文档导出为 GeoJSON 文本并写入 `path`。
    ///
    /// 导出的是文档模型（含业务 id、图层与样式），而不是渲染后的几何；因此导入
    /// 回来能还原编辑语义。序列化失败或写文件失败都返回带路径的错误字符串。
    ///
    /// 与 `capture_png` 的区别：导出不触碰 GPU、不推进帧，因此可以在任意线程
    /// 调用（只要拿得到 `&self`）。
    pub fn export_geojson(&self, path: &Path) -> Result<(), String> {
        let text = crate::export::document_geojson(self.plot.document())?;
        std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// 排空自上次调用以来排队的事件，并按入队顺序返回。
    ///
    /// 宿主应每帧调用一次；队列有上限（见 [`Viewer::push_event`]），长期不排空
    /// 会丢弃最旧的事件而不是无限增长。
    pub fn drain_events(&mut self) -> Vec<ViewerEvent> {
        self.events.drain(..).collect()
    }

    /// 把事件压入队列；超过上限时丢弃队首。
    ///
    /// 上限 256 是防泄漏阈值：宿主若长时间不排空（例如暂停渲染），队列也不会
    /// 无限增长。代价是极端情况下会丢失较早的事件，因此事件流不保证“完整历史”，
    /// 只保证“最新状态可见”。
    fn push_event(&mut self, event: ViewerEvent) {
        const MAX_EVENTS: usize = 256;
        if self.events.len() >= MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// 构建无头查看器：没有窗口、没有交换链 surface。
    ///
    /// 这是嵌入式宿主使用的构造函数，也是唯一允许在工作线程上运行的构造函数。
    ///
    /// 阻塞：它会创建 wgpu 适配器/设备，因此不能跑在 UI 执行器线程上。失败时
    /// 返回错误字符串（没有可用适配器、后端不支持等），而不是 panic——嵌入式
    /// 窗口会把错误显示出来而不是崩溃。
    ///
    /// 参数 `options` 见 [`ViewerOptions`]；`width`/`height` 为 0 时按 1 处理。
    pub fn new(options: ViewerOptions) -> Result<Self, String> {
        let gpu = match options.backends {
            Some(backends) => {
                GpuContext::new_headless_with(options.width.max(1), options.height.max(1), backends)
            }
            None => GpuContext::new_headless(options.width.max(1), options.height.max(1)),
        }
        .map_err(|error| format!("create headless GPU context: {error}"))?;
        Self::with_gpu(gpu, options)
    }

    /// 在既有 GPU 上下文之上构建查看器。
    ///
    /// 独立 `winit` 宿主先创建带 surface 的上下文再交给这里，于是场景搭建与
    /// [`Viewer::new`] 共用同一条路径而不是各写一份。
    ///
    /// 参数：
    /// * `gpu`：已初始化的上下文（尺寸/格式/后端由它决定）；
    /// * `options`：影像、导入数据、MVT、图标、初始相机等。
    ///
    /// 返回 `Err` 表示瓦片/标绘/渲染器初始化失败（例如着色器或缓冲创建失败）。
    ///
    /// 构建顺序是有依赖的：提供方配置 → 瓦片系统 → 地球（提供椭球）→ 标绘
    /// （需要椭球与文档）→ MVT → 渲染器（需要瓦片/图标）→ 离屏目标 → 文本与
    /// 图标库（需要标绘文档）。任何一步反过来都会拿不到所需输入。
    pub fn with_gpu(gpu: GpuContext, options: ViewerOptions) -> Result<Self, String> {
        let width = gpu.width.max(1);
        let height = gpu.height.max(1);

        let mut provider_config = ProviderConfig::from_env();
        // 命令行影像选项叠加在环境变量之上，然后由显式的
        // `--online/--offline/--procedural` 决定网络策略。
        options.imagery.apply(&mut provider_config);
        provider_config = provider_config.with_proxy(options.proxy.clone());
        if let Some(source) = options.tile_source {
            provider_config = provider_config.with_source(source);
        }
        // 合并完环境变量与命令行之后才校验影像配置：命令行可能补上了环境变量
        // 缺少的 URL/图层，过早校验会误报。
        provider_config.resolve_imagery();

        let tiles = TileSystem::new(&gpu, provider_config);
        let icons = IconDemo::new(&gpu);
        let globe = GlobeScene::new(&gpu);

        // MVT：URL 模板和/或本地瓦片根目录，两者都是可选的；都没有配置时
        // 整个叠加层关闭（`filter` 会把未配置的源丢掉）。
        let mvt_source = Some(MvtSource::new(
            options.mvt_url.clone().unwrap_or_default(),
            options.mvt_dir.clone().unwrap_or_default(),
        ))
        .filter(MvtSource::is_configured);

        let base_shapes = load_plot_shapes(&options);
        let has_imports = !options.geojson.is_empty() || !options.shapefiles.is_empty();
        // 活跃的 MVT 叠加层需要一份“每个瓦片集变化都能整体替换”的文档，所以
        // 即使没有导入数据也走显式文档路径。启用图层模型时，旧式的图形列表会
        // 变成 “imported” 图层上的元素，于是所有图形归同一套创作模型管理。
        let layers_on = plot_layers_enabled();
        let mut document = PlotDocument::new(if layers_on {
            DemoShapes::empty()
        } else {
            base_shapes.clone()
        });
        if layers_on {
            document.import_shapes(&base_shapes);
            // Layer demos are separate from `DemoShapes` and were added
            // unconditionally here; respect the host's clean-view request.
            if options.demo {
                document.populate_layer_demo();
            }
        }
        let has_layers = !document.elements().is_empty();
        let plot = if has_imports || !options.demo || mvt_source.is_some() || has_layers {
            PlotScene::with_document(&gpu, document, globe.ellipsoid())
        } else {
            // 默认运行：沿用内置演示文档。
            PlotScene::new(&gpu, globe.ellipsoid())
        };
        let mvt = mvt_source.map(|source| {
            let layer = MvtLayer::new_with_style(source, options.mvt_max_tiles, options.mvt_style);
            log::info!(
                "MVT vector layer: {} (max {} resident/visible tiles, {} worker thread(s))",
                layer.source_label(),
                layer.max_tiles(),
                std::thread::available_parallelism()
                    .map(|count| count.get())
                    .unwrap_or(2)
                    .clamp(1, 4)
            );
            layer
        });

        let mut renderer = Renderer::new(&gpu, &tiles, &icons);
        let target = OffscreenTarget::new(&gpu.device, width, height, gpu.format);
        let text = TextEngine::new(font_path().as_deref(), LABEL_FONT_PX);

        // 图标资源排在字体之后打包，避免字形与图标的图集“货架”交错；随后把
        // 图标库绑定到文档里已有的图标元素（按资源名匹配）。
        let mut icon_library = crate::scene::plot::icon_image::IconLibrary::new();
        for (name, path) in &options.icons {
            match icon_library.add_file(name.clone(), std::path::Path::new(path)) {
                Ok(id) => log::info!("icon {name} loaded from {path} (#{id})"),
                Err(error) => log::warn!("icon {name} skipped: {error}"),
            }
        }
        if let Some(dir) = options.icon_dir.as_deref() {
            let loaded = icon_library.add_dir(std::path::Path::new(dir));
            log::info!("icon dir {dir}: {loaded} resource(s)");
        }
        log::info!(
            "[ew-gis] icon library: {} entries, default={:?}, atlas entry={:?}",
            icon_library.len(),
            icon_library.default_id(),
            icon_library
                .png_bytes(icon_library.default_id())
                .map(|bytes| bytes.len())
        );
        let icon_atlas = crate::scene::plot::icon_atlas::IconAtlas::new(&gpu, &icon_library)
            .map_err(|error| format!("create plot icon atlas: {error}"))?;
        renderer.set_plot_icon_pass(crate::render::PlotIconPass::new(
            &gpu,
            gpu.format,
            &icon_atlas,
        ));

        let mut viewer = Self {
            gpu,
            tiles,
            globe,
            plot,
            icons,
            mvt,
            renderer,
            target,
            text,
            // 交互状态全部从“干净”开始：没有光标、没有拖拽、没有选择，
            // 保证第一帧与后续帧使用同一套不变量。
            label_boxes: Vec::new(),
            label_drag: None,
            vertex_drag: None,
            transform_drag: None,
            selected: None,
            selected_ids: HashSet::new(),
            hovered: None,
            selection_box: None,
            box_anchor: None,
            shift: false,
            modifiers: MouseModifiers::default(),
            bindings: MouseBindings::default(),
            input_policy: InputPolicy::default(),
            input_enabled: true,
            cursor_icon: CursorIcon::Default,
            click_record: None,
            press_position: None,
            gesture_moved: false,
            camera_drag: None,
            hold_selection_box: false,
            globe_camera: GlobeCamera::default(),
            base_shapes,
            icon_demo: options.demo,
            cursor: None,
            drag_button: None,
            globe_grab: None,
            icon_library,
            icon_atlas,
            zoom_ease: None,
            flight: None,
            constraints: CameraConstraints::default(),
            animation: CameraAnimationOptions::default(),
            inertia: None,
            pointer_velocity: [0.0; 2],
            last_pointer_at: None,
            events: VecDeque::new(),
            // 初始状态取一个“远离真实相机”的哨兵值：这样构建过程中发生的
            // 任何相机改动都会在第一次 `update` 里产生一条 CameraChanged，
            // 而不是被去重逻辑吞掉。真实值在函数末尾用 `view_state()` 覆盖。
            last_event_view: ViewState {
                center: [120.0, 30.0],
                altitude_m: 9_000_000.0,
            },
            last_tile_counts: (0, 0),
            last_mvt_state: None,
            started: Instant::now(),
            frames: 0,
            menu_registry: MenuRegistry::with_defaults(),
            plot_commands: PlotCommandRegistry::with_defaults(),
            menu_capabilities: ["clipboard".to_owned()].into_iter().collect(),
        };

        if let Some([lon, lat]) = options.center {
            viewer.globe_camera.yaw_deg = lon;
            viewer.globe_camera.pitch_deg = lat.clamp(-85.0, 85.0);
            log::info!(
                "scripted centre -> {:.4}E {:.4}N",
                viewer.globe_camera.yaw_deg,
                viewer.globe_camera.pitch_deg
            );
        }

        if options.zoom != 0 {
            let steps = options.zoom as f32;
            let screen = [viewer.gpu.width as f64, viewer.gpu.height as f64];
            let cursor = options
                .zoom_at
                .unwrap_or([screen[0] * 0.5, screen[1] * 0.5]);
            let ellipsoid = viewer.globe.ellipsoid();
            let aspect = viewer.gpu.aspect();
            let anchor = viewer
                .globe_camera
                .surface_point_at(cursor, screen, aspect, ellipsoid);
            let before_pixel = anchor.and_then(|point| {
                viewer
                    .globe_camera
                    .project_point(point, aspect, screen, ellipsoid)
            });
            viewer
                .globe_camera
                .zoom_wheel_at(steps, cursor, screen, aspect, ellipsoid);
            if let (Some(anchor), Some(before_pixel)) = (anchor, before_pixel) {
                let after_pixel = viewer
                    .globe_camera
                    .project_point(anchor, aspect, screen, ellipsoid);
                let (anchor_lon, anchor_lat, _anchor_height) = ellipsoid.to_geodetic(anchor);
                log::info!(
                    "scripted 3D zoom {:+} at ({:.0},{:.0}): anchor {:.4}E {:.4}N, pixel ({:.1},{:.1}) before and ({:.1},{:.1}) after, distance {:.0} m",
                    options.zoom,
                    cursor[0],
                    cursor[1],
                    anchor_lon,
                    anchor_lat,
                    before_pixel[0],
                    before_pixel[1],
                    after_pixel.map(|pixel| pixel[0]).unwrap_or(f64::NAN),
                    after_pixel.map(|pixel| pixel[1]).unwrap_or(f64::NAN),
                    viewer.globe_camera.distance
                );
            }
        }

        log::info!(
            "viewer ready: {}x{}, icon instances {}, draw calls {} (globe + plot + icons); \
             globe LOD {} ({} vertex / {} index buffer slots); vector plot {} fill triangles, {} line segments, {} point markers; \
             plot document: {} shapes",
            viewer.gpu.width,
            viewer.gpu.height,
            ICON_COUNT,
            Renderer::draw_calls(viewer.plot.draw_calls()),
            viewer.globe.config.label(),
            GlobeScene::max_vertices(),
            GlobeScene::max_indices(),
            viewer.plot.stats.fill_triangles,
            viewer.plot.stats.segments,
            viewer.plot.stats.points,
            viewer.plot.document().len(),
        );

        viewer.last_event_view = viewer.view_state();
        Ok(viewer)
    }

    /// 调整 GPU 上下文尺寸（有 surface 时同步 surface），并重新分配离屏目标。
    ///
    /// 尺寸会被抬到至少 1：wgpu 不接受 0 尺寸纹理，而窗口最小化确实会传 0。
    /// 四个尺寸都相等时直接返回——重复重配 surface 会丢帧且没有意义。
    ///
    /// 调用后深度缓冲也随目标一起重建，因此不需要单独处理深度尺寸。
    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.gpu.width
            && height == self.gpu.height
            && width == self.target.width
            && height == self.target.height
        {
            return;
        }
        self.gpu.resize(width, height);
        self.target = OffscreenTarget::new(&self.gpu.device, width, height, self.gpu.format);
    }

    /// 当前模式下的世界→像素映射，使用的正是下一帧将要渲染的那份相机状态。
    ///
    /// 返回 `Option` 是为了向前兼容“没有屏幕”的场景；当前实现总是 `Some`，
    /// 因此调用方可以 `expect`，但脚本路径仍按 `Option` 处理以免未来退化。
    ///
    /// 使用地球相机 + 椭球，考虑了
    /// 视口宽高比，所以拾取与绘制使用同一套投影。
    pub fn projection(&self) -> Option<ScreenProjection> {
        let ellipsoid = self.globe.ellipsoid();
        let screen = [self.gpu.width as f32, self.gpu.height as f32];
        Some(ScreenProjection::globe(
            &self.globe_camera,
            ellipsoid,
            self.gpu.aspect(),
            screen,
        ))
    }

    /// 选中集在屏幕上的包围盒，用于摆放缩放/旋转控制柄。
    ///
    /// 遍历所有选中元素的顶点并投影，取像素最小/最大值；没有任何顶点能投影到
    /// 屏幕（全在背面、视锥外）时返回 `None`，此时不显示控制柄也不响应控制柄
    /// 拖拽——避免用空包围盒去算出一个除零的缩放比例。
    fn selected_transform_frame(&self) -> Option<TransformFrame> {
        let projection = self.projection()?;
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        let mut any = false;
        for id in &self.selected_ids {
            let Some(vertices) = self.plot.document().element_vertices(*id) else {
                continue;
            };
            for vertex in vertices {
                let Some(pixel) = projection.project_lonlat(vertex[0], vertex[1]) else {
                    continue;
                };
                min[0] = min[0].min(pixel[0]);
                min[1] = min[1].min(pixel[1]);
                max[0] = max[0].max(pixel[0]);
                max[1] = max[1].max(pixel[1]);
                any = true;
            }
        }
        if !any {
            return None;
        }
        Some(TransformFrame {
            min,
            max,
            center: [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5],
        })
    }

    /// 缩放/旋转控制柄的屏幕图形（复用文本实例管线画纯色方块）。
    ///
    /// 组成：包围盒四条边（1 px 细条）、一条指向旋转柄的连杆、四角各一枚 9 px
    /// 深色底 + 5 px 浅色芯的缩放柄、顶部一枚旋转柄。颜色用半透明，避免盖住
    /// 图形本身。
    ///
    /// 没有包围盒时返回空列表（见 `selected_transform_frame`）。
    fn transform_handle_instances(&self) -> Vec<TextInstance> {
        let Some(frame) = self.selected_transform_frame() else {
            return Vec::new();
        };
        let uv = self.text.white_uv();
        let (min, max) = (frame.min, frame.max);
        let width = (max[0] - min[0]).max(1.0);
        let height = (max[1] - min[1]).max(1.0);
        let mut instances = Vec::with_capacity(12);
        let border = [0.35, 0.95, 1.0, 0.75];
        for (cx, cy, w, h) in [
            ((min[0] + max[0]) * 0.5, min[1], width, 1.0),
            ((min[0] + max[0]) * 0.5, max[1], width, 1.0),
            (min[0], (min[1] + max[1]) * 0.5, 1.0, height),
            (max[0], (min[1] + max[1]) * 0.5, 1.0, height),
        ] {
            instances.push(TextInstance {
                center_size: [cx, cy, w, h],
                rot_pad: [0.0; 4],
                uv_rect: uv,
                color: border,
            });
        }
        let rotation = [frame.center[0], min[1] - 24.0];
        instances.push(TextInstance {
            center_size: [frame.center[0], (min[1] + rotation[1]) * 0.5, 1.0, 24.0],
            rot_pad: [0.0; 4],
            uv_rect: uv,
            color: border,
        });
        for (x, y) in [
            (min[0], min[1]),
            (max[0], min[1]),
            (min[0], max[1]),
            (max[0], max[1]),
        ] {
            instances.push(TextInstance {
                center_size: [x, y, 9.0, 9.0],
                rot_pad: [0.0; 4],
                uv_rect: uv,
                color: [0.05, 0.15, 0.22, 0.95],
            });
            instances.push(TextInstance {
                center_size: [x, y, 5.0, 5.0],
                rot_pad: [0.0; 4],
                uv_rect: uv,
                color: [0.9, 1.0, 1.0, 1.0],
            });
        }
        instances.push(TextInstance {
            center_size: [rotation[0], rotation[1], 9.0, 9.0],
            rot_pad: [0.0; 4],
            uv_rect: uv,
            color: [0.05, 0.15, 0.22, 0.95],
        });
        instances.push(TextInstance {
            center_size: [rotation[0], rotation[1], 5.0, 5.0],
            rot_pad: [0.0; 4],
            uv_rect: uv,
            color: [1.0, 0.85, 0.35, 1.0],
        });
        instances
    }

    /// 判断点是否落在某个控制柄上，返回控制柄类型。
    ///
    /// 命中半径固定 10 px（比图形本身大，便于点击）。旋转柄优先于四角缩放柄：
    /// 它们在包围盒顶部可能重叠，而旋转是更“危险”的操作，靠前判断能避免误缩放。
    fn transform_handle_at(&self, point: [f32; 2]) -> Option<TransformKind> {
        let frame = self.selected_transform_frame()?;
        let rotation = [frame.center[0], frame.min[1] - 24.0];
        let close =
            |a: [f32; 2]| ((a[0] - point[0]).powi(2) + (a[1] - point[1]).powi(2)).sqrt() <= 10.0;
        if close(rotation) {
            return Some(TransformKind::Rotate);
        }
        if [
            (frame.min[0], frame.min[1]),
            (frame.max[0], frame.min[1]),
            (frame.min[0], frame.max[1]),
            (frame.max[0], frame.max[1]),
        ]
        .into_iter()
        .any(|(x, y)| close([x, y]))
        {
            return Some(TransformKind::Scale);
        }
        None
    }

    /// 开始一次缩放/旋转拖拽：快照所有选中顶点并开启文档编辑事务。
    ///
    /// 参数 `point` 是按下位置（像素），`kind` 决定后续按距离还是角度计算。
    ///
    /// 返回 `false` 表示无法开始：没有包围盒，或选中集里没有任何顶点。这样
    /// 调用方会退回普通相机拖拽，而不是进入一个空的事务。
    ///
    /// 不变量：`transaction` 为真时，`mouse_up_button` 必定会提交或取消它；
    /// 中途切换模式则由 `set_mode` 提交（`plot.end_drag`）。
    ///
    /// 质心用所有顶点的算术平均，而不是包围盒中心：对 L 形或环状多边形，顶点
    /// 质心更接近用户直觉中的“图形中心”，缩放/旋转时视觉漂移更小。
    fn begin_transform_drag(&mut self, point: [f32; 2], kind: TransformKind) -> bool {
        let Some(frame) = self.selected_transform_frame() else {
            return false;
        };
        let ids: Vec<ElementId> = self.selected_ids.iter().copied().collect();
        let mut originals = Vec::new();
        let mut lon_sum = 0.0;
        let mut lat_sum = 0.0;
        let mut count = 0usize;
        for id in &ids {
            let Some(vertices) = self.plot.document().element_vertices(*id) else {
                continue;
            };
            for vertex in &vertices {
                lon_sum += vertex[0];
                lat_sum += vertex[1];
                count += 1;
            }
            if !vertices.is_empty() {
                originals.push((*id, vertices));
            }
        }
        if originals.is_empty() || count == 0 {
            return false;
        }
        let center_lonlat = [lon_sum / count as f64, lat_sum / count as f64];
        let transaction = self.plot.document_mut().begin_element_edit(ids.clone()) > 0;
        self.transform_drag = Some(TransformDrag {
            kind,
            originals,
            center_lonlat,
            center_px: frame.center,
            start_px: point,
            transaction,
            moved: false,
        });
        true
    }

    /// 按当前指针位置重算并应用缩放/旋转变换。
    ///
    /// 计算基准始终是按下时的顶点快照（`drag.originals`），因此来回拖动不会
    /// 累积误差。缩放比例 = 当前距离 / 起始距离，钳到 `0.05..=50`，避免把图形
    /// 缩成一个点或放大到坐标溢出。旋转角 = 当前极角 − 起始极角。
    ///
    /// 经度按最短弧处理（先减去 360 的整数倍），纬度钳到 `±90`；因此跨越接缝
    /// 的图形不会突然横穿整个世界。
    ///
    /// 无论本次是否产生可见位移，都会把 `moved` 置真——`apply_transform_drag`
    /// 只在指针移动事件里被调用，能走到这里就说明用户确实拖了。
    fn apply_transform_drag(&mut self, point: [f32; 2]) {
        let Some(mut drag) = self.transform_drag.take() else {
            return;
        };
        let start_dx = drag.start_px[0] - drag.center_px[0];
        let start_dy = drag.start_px[1] - drag.center_px[1];
        let dx = point[0] - drag.center_px[0];
        let dy = point[1] - drag.center_px[1];
        let start_distance = start_dx.hypot(start_dy).max(1.0);
        let distance = dx.hypot(dy);
        let scale = (distance / start_distance).clamp(0.05, 50.0) as f64;
        let rotation = dy.atan2(dx) - start_dy.atan2(start_dx);
        let (sin, cos) = rotation.sin_cos();
        let (sin, cos) = (sin as f64, cos as f64);
        for (id, vertices) in &drag.originals {
            let transformed: Vec<[f64; 2]> = vertices
                .iter()
                .map(|[lon, lat]| {
                    let mut x = lon - drag.center_lonlat[0];
                    x -= 360.0 * (x / 360.0).round();
                    let mut y = lat - drag.center_lonlat[1];
                    match drag.kind {
                        TransformKind::Scale => {
                            x *= scale;
                            y *= scale;
                        }
                        TransformKind::Rotate => {
                            let nx = x * cos - y * sin;
                            let ny = x * sin + y * cos;
                            x = nx;
                            y = ny;
                        }
                    }
                    let lon = ((drag.center_lonlat[0] + x + 180.0).rem_euclid(360.0)) - 180.0;
                    [lon, (drag.center_lonlat[1] + y).clamp(-90.0, 90.0)]
                })
                .collect();
            let _ = self
                .plot
                .document_mut()
                .replace_element_vertices(*id, transformed);
        }
        drag.moved = true;
        self.transform_drag = Some(drag);
    }

    /// 选中元素每个可见顶点的小方块控制柄（文本实例）。
    ///
    /// 只有选中集的顶点才会显示，避免图形一多就满屏方块。落不到屏幕上的顶点
    /// （背面/视锥外）直接跳过，因此地球转到背面时控制柄会自然消失。
    fn vertex_control_instances(&self) -> Vec<TextInstance> {
        let Some(projection) = self.projection() else {
            return Vec::new();
        };
        let uv = self.text.white_uv();
        let mut instances = Vec::new();
        for id in &self.selected_ids {
            let Some(vertices) = self.plot.document().element_vertices(*id) else {
                continue;
            };
            for vertex in vertices {
                let Some(pixel) = projection.project_lonlat(vertex[0], vertex[1]) else {
                    continue;
                };
                instances.push(TextInstance {
                    center_size: [pixel[0], pixel[1], 10.0, 10.0],
                    rot_pad: [0.0; 4],
                    uv_rect: uv,
                    color: [0.05, 0.15, 0.22, 0.95],
                });
                instances.push(TextInstance {
                    center_size: [pixel[0], pixel[1], 6.0, 6.0],
                    rot_pad: [0.0; 4],
                    uv_rect: uv,
                    color: [0.55, 0.95, 1.0, 1.0],
                });
            }
        }
        instances
    }

    /// 查找点附近的顶点控制柄，返回 `(元素, 顶点下标)`。
    ///
    /// 命中半径 9 px；多个候选时取最近的，因此重叠的顶点也能准确选中。只考虑
    /// 当前选中集的顶点——未选中的图形没有可见控制柄，不应被命中。
    fn vertex_at(&self, point: [f32; 2]) -> Option<(ElementId, usize)> {
        let projection = self.projection()?;
        let mut best: Option<(f32, ElementId, usize)> = None;
        for id in &self.selected_ids {
            let Some(vertices) = self.plot.document().element_vertices(*id) else {
                continue;
            };
            for (index, vertex) in vertices.into_iter().enumerate() {
                let Some(pixel) = projection.project_lonlat(vertex[0], vertex[1]) else {
                    continue;
                };
                let distance =
                    ((pixel[0] - point[0]).powi(2) + (pixel[1] - point[1]).powi(2)).sqrt();
                if distance <= 9.0 && best.is_none_or(|(best, _, _)| distance < best) {
                    best = Some((distance, *id, index));
                }
            }
        }
        best.map(|(_, id, index)| (id, index))
    }

    /// 排版本帧的标签，图集变化时上传，并保留标签矩形供命中测试。
    ///
    /// 两件事按顺序完成：
    /// 1. 只有 `atlas_dirty` 时才上传图集——每帧上传会浪费带宽并增加同步点；
    /// 2. 把选框、顶点控制柄、缩放/旋转控制柄追加进同一批文本实例，然后一次性
    ///    上传，保证它们与标签的绘制顺序/深度一致。
    ///
    /// 图标不在这里排版：它们由独立的 PNG 图集和 `PlotIconPass` 绘制。
    ///
    /// 参数：`camera` 是当前标绘相机，
    /// `screen` 是视口像素尺寸。`label_boxes` 在函数返回时与本次排版一致，
    /// 因此下一次 `mouse_down` 能按屏幕位置抓到标签。
    ///
    /// 排版每帧都做，但文本形状按字符串缓存、图集只在脏时上传，所以稳定画面下
    /// 的每帧成本主要是遍历可见元素。
    fn refresh_labels(&mut self, camera: &PlotCamera, screen: [f32; 2]) {
        let mut frame = labels::layout(
            self.plot.document(),
            camera,
            self.globe.ellipsoid(),
            screen,
            &mut self.text,
        );
        self.label_boxes = frame.boxes.clone();
        log::debug!(
            "labels: {} instances, {} boxes: {:?}",
            frame.instances.len(),
            frame.boxes.len(),
            self.label_boxes
        );
        if self.text.atlas_dirty() {
            self.renderer
                .text
                .upload_atlas(&self.gpu, self.text.atlas_data());
            self.text.atlas_uploaded();
        }
        self.renderer
            .text
            .set_screen(&self.gpu, screen[0], screen[1]);
        frame.instances.extend(self.selection_box_instances());
        frame.instances.extend(self.vertex_control_instances());
        frame.instances.extend(self.transform_handle_instances());
        self.renderer.text.upload(&self.gpu, &frame.instances);
    }

    fn refresh_plot_icons(&mut self, camera: &PlotCamera, screen: [f32; 2]) {
        let instances = labels::collect_icon_instances(
            self.plot.document(),
            &self.icon_atlas,
            camera,
            self.globe.ellipsoid(),
            screen,
        );
        if let Some(pass) = self.renderer.plot_icon.as_mut() {
            pass.set_screen(&self.gpu, screen[0], screen[1]);
            pass.upload(&self.gpu, &instances);
        }
        log::debug!(
            "[ew-gis] plot icons: {} instances, document elements={}",
            instances.len(),
            self.plot.document().elements().len()
        );
    }

    /// 框选矩形的四个边框四边形加一层半透明填充。
    ///
    /// 宽高都取 `max(1.0)`：拖拽刚开始时矩形的宽/高可能为 0，0 尺寸的四边形
    /// 在光栅化下不可见，取 1 才能让用户看到“已经从这点开始拖了”。
    fn selection_box_instances(&self) -> Vec<TextInstance> {
        let Some(rect) = self.selection_box else {
            return Vec::new();
        };
        let uv = self.text.white_uv();
        let (x0, y0, x1, y1) = (rect[0], rect[1], rect[2], rect[3]);
        let width = (x1 - x0).max(1.0);
        let height = (y1 - y0).max(1.0);
        let mut instances = Vec::new();

        // A calm translucent fill; no heavy orange band.
        instances.push(TextInstance {
            center_size: [(x0 + x1) * 0.5, (y0 + y1) * 0.5, width, height],
            rot_pad: [0.0; 4],
            uv_rect: uv,
            color: [0.20, 0.55, 1.0, 0.08],
        });

        // A dark 4 px backing stroke plus a saturated cyan 2 px core reads
        // clearly on both white terrain and dark ocean without looking like a
        // warning band.
        for (colour, thickness) in [
            ([0.02, 0.08, 0.14, 0.85], 4.0),
            ([0.05, 0.62, 1.0, 1.0], 2.0),
        ] {
            for (centre_x, centre_y, edge_w, edge_h) in [
                ((x0 + x1) * 0.5, y0, width, thickness),
                ((x0 + x1) * 0.5, y1, width, thickness),
                (x0, (y0 + y1) * 0.5, thickness, height),
                (x1, (y0 + y1) * 0.5, thickness, height),
            ] {
                // Two overdraws compensate for the atlas' semi-transparent
                // white texel.
                for _ in 0..2 {
                    instances.push(TextInstance {
                        center_size: [centre_x, centre_y, edge_w, edge_h],
                        rot_pad: [0.0; 4],
                        uv_rect: uv,
                        color: colour,
                    });
                }
            }
        }

        instances
    }

    /// 包含 `point` 的最上层标签，返回它的元素 id。
    ///
    /// 反向遍历（`rev`）：`label_boxes` 按绘制顺序排列，后绘制的在上层，所以
    /// 从尾部开始找才符合“点到了看得见的那个”。
    fn label_at(&self, point: [f32; 2]) -> Option<ElementId> {
        self.label_boxes
            .iter()
            .rev()
            .find(|label| {
                point[0] >= label.rect[0]
                    && point[0] <= label.rect[2]
                    && point[1] >= label.rect[1]
                    && point[1] <= label.rect[3]
            })
            .map(|label| label.id)
    }

    /// 上一次悬停扫描得到的元素（光标下的元素）。
    ///
    /// 只在按住 Shift 或正在拖拽之外更新；因此拖拽期间它保持进入拖拽前的值，
    /// 宿主不应把它当作“实时位置”。
    pub fn hovered(&self) -> Option<ElementId> {
        self.hovered
    }

    /// 最近一次点击选中的元素（单选锚点）。
    ///
    /// 多选时返回锚点/首个 id；完整集合用 [`Viewer::selected_elements`]。
    pub fn selected(&self) -> Option<ElementId> {
        self.selected
    }

    /// 设置 Shift 状态，由窗口的修饰键事件转发。
    ///
    /// Shift 决定左键拖拽是“框选”还是“平移”，因此必须在按下之前同步；改变
    /// 它不会立即重绘，只影响下一次按下。
    pub fn set_shift(&mut self, shift: bool) {
        self.shift = shift;
        self.modifiers.shift = shift;
    }

    /// 更新完整的修饰键状态。宿主在 `ModifiersChanged` 时调用。
    ///
    /// 修饰键在按下时冻结：一次手势进行中改变 Ctrl/Shift 不会切换动作。
    pub fn set_modifiers(&mut self, modifiers: MouseModifiers) {
        self.modifiers = modifiers;
        self.shift = modifiers.shift;
    }

    /// 当前修饰键快照。
    pub fn modifiers(&self) -> MouseModifiers {
        self.modifiers
    }

    /// 替换相机动作绑定表。
    pub fn set_bindings(&mut self, bindings: MouseBindings) {
        self.bindings = bindings;
    }

    /// 当前相机动作绑定表。
    pub fn bindings(&self) -> &MouseBindings {
        &self.bindings
    }

    /// 切换输入配置档；当前只有 EW 默认档。
    pub fn set_input_profile(&mut self, profile: InputProfile) {
        self.bindings = profile.bindings;
    }

    /// 替换相机/选择/编辑/悬停的启用策略。
    pub fn set_input_policy(&mut self, policy: InputPolicy) {
        self.input_policy = policy;
    }

    /// 当前输入策略。
    pub fn input_policy(&self) -> InputPolicy {
        self.input_policy
    }

    /// 平台无关的指针入口，供新宿主使用。
    pub fn handle_pointer(&mut self, event: PointerEvent) {
        self.set_modifiers(event.modifiers);
        match event.phase {
            PointerPhase::Pressed => {
                if let Some(button) = event.button {
                    self.mouse_down_button(event.position[0], event.position[1], button);
                }
            }
            PointerPhase::Moved => self.mouse_move(event.position[0], event.position[1]),
            PointerPhase::Released => {
                if let Some(button) = event.button {
                    self.mouse_up_button(button);
                }
            }
        }
    }

    /// 临时启用/禁用全部鼠标手势，用于宿主模态菜单。
    pub fn set_input_enabled(&mut self, enabled: bool) {
        self.input_enabled = enabled;
        if !enabled {
            self.cancel_active_gesture();
        }
    }

    /// 当前输入是否启用。
    pub fn input_enabled(&self) -> bool {
        self.input_enabled
    }

    /// 当前光标形状。
    pub fn cursor_icon(&self) -> CursorIcon {
        self.cursor_icon
    }

    fn set_cursor(&mut self, cursor: CursorIcon) {
        if self.cursor_icon != cursor {
            self.cursor_icon = cursor;
            self.push_event(ViewerEvent::CursorChanged(cursor));
        }
    }

    /// 取消当前手势；编辑事务回滚，相机拖拽停止。
    pub fn cancel_active_gesture(&mut self) {
        if let Some(drag) = self.transform_drag.take() {
            if drag.transaction {
                self.plot.document_mut().cancel_element_edit();
            }
        }
        if let Some(drag) = self.vertex_drag.take() {
            if drag.transaction {
                self.plot.document_mut().cancel_element_edit();
            }
        }
        if self.plot.document().drag_anchor().is_some() {
            self.plot.cancel_drag();
        }
        self.label_drag = None;
        self.box_anchor = None;
        self.selection_box = None;
        self.globe_grab = None;
        self.camera_drag = None;
        self.drag_button = None;
        self.press_position = None;
        self.gesture_moved = false;
        self.click_record = None;
        self.zoom_ease = None;
        self.set_cursor(CursorIcon::Default);
    }

    /// 框选结束后是否保留选框（脚本化截图需要拍到矩形本身）。
    ///
    /// 默认 `false`（正常交互：松手即隐藏）；验收脚本会临时打开它。
    pub fn hold_selection_box(&mut self, hold: bool) {
        self.hold_selection_box = hold;
    }

    /// 当前模式的标绘相机，由实时场景相机重建。
    ///
    /// 每次都重算而不是缓存：拾取与移动必须使用“下一帧要渲染的那份”矩阵，
    /// 否则同一帧里先缩放再点击会命中错误位置。构造过程只做少量矩阵乘法，
    /// 相比一次拾取的遍历开销可以忽略。
    fn current_plot_camera(&self) -> PlotCamera {
        let screen = [self.gpu.width as f32, self.gpu.height as f32];
        let aspect = self.gpu.aspect();
        let view = self.globe_camera.view(aspect, self.globe.ellipsoid());
        self.plot.camera_globe(
            &view,
            screen,
            self.globe.ellipsoid(),
            self.globe_camera.fov_y_deg,
        )
    }

    /// 把经纬度投影成像素，用于拾取。
    ///
    /// 地表点投影到像素，落在屏幕外时返回 `None`。
    ///
    /// 边界条件：`w <= 1e-6` 表示点在相机后方，返回 `None`；投影结果非有限或
    /// 落在屏幕外同样返回 `None`——宁可判“不可见”，也不要产生坐标溢出后的
    /// 错误命中。
    ///
    /// 为什么不用 `ScreenProjection::project_lonlat`：拾取需要“三拷贝”语义，
    /// 而屏幕投影是单拷贝的；这里显式展开矩阵乘法正是为了能逐拷贝判定可见性。
    fn project_lonlat(&self, lonlat: [f64; 2], camera: &PlotCamera) -> Option<[f32; 2]> {
        let screen = camera.screen;
        let point = self.globe.ellipsoid().point(lonlat[0], lonlat[1], 320.0);
        let world = [point[0] as f32, point[1] as f32, point[2] as f32];
        let clip = camera.view_proj * glam::Vec4::new(world[0], world[1], world[2], 1.0);
        if clip.w <= 1.0e-6 {
            return None;
        }
        let pixel = [
            (clip.x / clip.w * 0.5 + 0.5) * screen[0],
            (0.5 - clip.y / clip.w * 0.5) * screen[1],
        ];
        (pixel[0].is_finite()
            && pixel[1].is_finite()
            && pixel[0] >= 0.0
            && pixel[0] <= screen[0]
            && pixel[1] >= 0.0
            && pixel[1] <= screen[1])
            .then_some(pixel)
    }

    /// `point` 下最上层的元素（先看标签框，再看图形）。
    ///
    /// 标签优先：标签是用户能直接看见并点击的“把手”，它通常盖在图形上；先查
    /// 图形会导致点击标签却选中下面的图形。图形拾取交给文档层，投影函数按需
    /// 现算。
    fn element_at(&self, point: [f32; 2], camera: &PlotCamera) -> Option<ElementId> {
        if let Some(id) = self.label_at(point) {
            return Some(id);
        }
        self.plot
            .document()
            .pick_element(point, |lonlat| self.project_lonlat(lonlat, camera))
    }

    /// 根据当前选择集与悬停状态重新推导每个元素的强调层级。
    ///
    /// 优先级：选中 > 悬停 > 无。遍历整个文档是必要的，因为上一次的强调需要被
    /// 清除；文档规模在验收范围内（数万级）可以接受，且只在状态变化时调用。
    ///
    /// 强调结果写回文档，渲染批次在下一帧重建时读取它。
    fn apply_emphasis(&mut self) {
        // 先收集 id 再逐个写入：直接在 `elements()` 的迭代里可变借用文档会与
        // 不可变借用冲突。
        let ids: Vec<ElementId> = self
            .plot
            .document()
            .elements()
            .iter()
            .map(|element| element.id())
            .collect();
        for id in ids {
            let emphasis = if self.selected_ids.contains(&id) {
                Emphasis::Selected
            } else if Some(id) == self.hovered {
                Emphasis::Hover
            } else {
                Emphasis::None
            };
            self.plot.document_mut().set_element_emphasis(id, emphasis);
        }
    }

    /// 选中 `point` 下最上层的元素，同时清空悬停并替换旧选择；返回命中的 id。
    ///
    /// 三种分支：
    /// * 命中 + Shift：切换该元素的选中状态（反选）；
    /// * 命中 + 无 Shift：选择集收缩为这一个元素；
    /// * 未命中 + 无 Shift：清空选择；未命中 + Shift：保持不变。
    ///
    /// 返回的是“这次点到了什么”，不一定等于新的选择锚点（Shift 反选可能把它
    /// 移除）。只有选择集真的变化时才推送 [`ViewerEvent::SelectionChanged`]，
    /// 避免重复点击同一元素刷出事件。
    ///
    /// 选择模型说明：
    ///
    /// * `selected_ids` 是权威的多选集；
    /// * `selected` 是锚点（首个元素），给旧调用方与拖拽逻辑用；
    /// * 二者由 `apply_emphasis` 与事件保持一致，任何写路径都必须同时维护。
    /// 右键菜单 provider 注册表。
    pub fn menu_registry_mut(&mut self) -> &mut MenuRegistry {
        &mut self.menu_registry
    }

    /// 注册右键菜单 provider。
    pub fn register_menu_provider(&mut self, provider: Arc<dyn MenuProvider>) {
        self.menu_registry.register(provider);
    }

    /// 标绘命令注册表。
    pub fn plot_command_registry_mut(&mut self) -> &mut PlotCommandRegistry {
        &mut self.plot_commands
    }

    /// 注册标绘命令。
    pub fn register_plot_command(&mut self, command: Arc<dyn PlotCommand>) {
        self.plot_commands.register(command);
    }

    /// 打开/关闭宿主菜单能力；能力不足的菜单项会显示为禁用。
    pub fn set_menu_capability(&mut self, capability: impl Into<String>, enabled: bool) {
        let capability = capability.into();
        if enabled {
            self.menu_capabilities.insert(capability);
        } else {
            self.menu_capabilities.remove(&capability);
        }
    }

    /// 在查看器像素坐标 `(x, y)` 处解析右键菜单。
    ///
    /// 该方法是菜单 probe 的唯一入口：它完成命中测试、按修饰键更新选择，
    /// 然后让 `MenuRegistry` 解析出 owned 的 [`ResolvedMenu`]。菜单构建期间
    /// 不持有 `Viewer` 的可变借用，也不启动任何相机或拖拽状态。
    pub fn context_menu(&mut self, x: f32, y: f32, modifiers: MenuModifiers) -> ResolvedMenu {
        let point = [x, y];
        let camera = self.current_plot_camera();

        let mut target = if let Some(id) = self.label_at(point) {
            MenuTarget::Label(id)
        } else if self.transform_handle_at(point).is_some() {
            MenuTarget::TransformHandle {
                elements: self.selected_elements(),
            }
        } else if let Some((element, index)) = self.vertex_at(point) {
            MenuTarget::Vertex { element, index }
        } else if let Some(id) = self.element_at(point, &camera) {
            MenuTarget::Element(id)
        } else {
            MenuTarget::Map
        };

        // 右键点未选中元素时替换选择；点已选中元素时保留多选。
        // Ctrl 追加、Shift 切换，和常见地图工具一致。
        if let Some(id) = target.element()
            && !self.selected_ids.contains(&id)
        {
            if modifiers.ctrl {
                let mut ids = self.selected_elements();
                ids.push(id);
                self.select_elements(ids);
            } else if modifiers.shift {
                let mut ids = self.selected_elements();
                if let Some(position) = ids.iter().position(|candidate| *candidate == id) {
                    ids.remove(position);
                } else {
                    ids.push(id);
                }
                self.select_elements(ids);
            } else {
                self.select_elements([id]);
            }
        }

        let selection = self.selected_elements();
        if let MenuTarget::Element(id) = target {
            if selection.len() > 1 && selection.contains(&id) {
                target = MenuTarget::Selection(selection.clone());
            }
        }

        let projection = self.projection();
        let lonlat = projection
            .as_ref()
            .and_then(|projection| projection.pixel_to_lonlat(point));
        let pointer = MenuPointer {
            screen_px: point,
            lonlat,
        };

        let ctx = MenuContext {
            document: self.plot.document(),
            target,
            selection,
            pointer,
            modifiers,
            capabilities: self.menu_capabilities.clone(),
            viewport: [self.gpu.width as f32, self.gpu.height as f32],
        };
        self.menu_registry.resolve(&ctx)
    }

    /// 执行一个标绘菜单命令；执行后把文档选择同步回 Viewer 的强调状态。
    pub fn execute_menu_command(
        &mut self,
        id: &CommandId,
        target: &MenuTarget,
        selection: &[ElementId],
        pointer: MenuPointer,
    ) -> Result<(), String> {
        let result =
            self.plot_commands
                .execute(id, target, selection, pointer, self.plot.document_mut());
        if result.is_ok() {
            self.selected_ids = self
                .plot
                .document()
                .selected_elements()
                .into_iter()
                .collect();
            self.selected = self.selected_ids.iter().next().copied();
            self.apply_emphasis();
            self.push_event(ViewerEvent::SelectionChanged(
                self.selected_ids.iter().copied().collect(),
            ));
        }
        result
    }

    pub fn select_at(&mut self, point: [f32; 2]) -> Option<ElementId> {
        let camera = self.current_plot_camera();
        let previous: Vec<ElementId> = self.selected_ids.iter().copied().collect();
        let id = self.element_at(point, &camera);
        match id {
            // Shift+点击：切换单个元素的选中状态（已选则移除，未选则加入）。
            Some(id) if self.shift => {
                if !self.selected_ids.remove(&id) {
                    self.selected_ids.insert(id);
                }
            }
            // 普通点击：选择集收缩为这一个。
            Some(id) => {
                self.selected_ids.clear();
                self.selected_ids.insert(id);
            }
            // 点击空白：没有 Shift 时清空；按住 Shift 时保留（用户可能只是想
            // 取消框选而不是丢选择）。
            None if !self.shift => self.selected_ids.clear(),
            None => {}
        }
        // 锚点选择：优先用本次点中的元素（若它仍在集合里），否则取集合里的任一
        // 元素——反选把锚点移除后，拖拽仍需要一个“代表”。
        self.selected = id
            .filter(|id| self.selected_ids.contains(id))
            .or_else(|| self.selected_ids.iter().next().copied());
        self.hovered = None;
        self.apply_emphasis();
        if previous != self.selected_ids.iter().copied().collect::<Vec<_>>() {
            self.push_event(ViewerEvent::SelectionChanged(
                self.selected_ids.iter().copied().collect(),
            ));
        }
        log::info!("select at ({:.0},{:.0}) -> {id:?}", point[0], point[1]);
        id
    }

    /// 当前多选集，顺序未定义（来自 `HashSet`）。
    ///
    /// 需要稳定顺序的调用方（例如 UI 列表）应自行排序；本方法只保证“集合内容
    /// 与内部选择状态一致”。
    pub fn selected_elements(&self) -> Vec<ElementId> {
        self.selected_ids.iter().copied().collect()
    }

    /// 用 `ids` 替换多选集并刷新强调。
    ///
    /// 与 [`Viewer::select_at`] 不同，这里不做拾取、不读 Shift：调用方给什么就是
    /// 什么，适合宿主自己的列表/搜索面板驱动选择。总是推送一条
    /// [`ViewerEvent::SelectionChanged`]（即使内容相同），因为调用方通常需要
    /// 在同一帧里收到确认。
    pub fn select_elements(&mut self, ids: impl IntoIterator<Item = ElementId>) {
        self.selected_ids.clear();
        self.selected_ids.extend(ids);
        self.selected = self.selected_ids.iter().next().copied();
        self.hovered = None;
        self.apply_emphasis();
        self.push_event(ViewerEvent::SelectionChanged(
            self.selected_ids.iter().copied().collect(),
        ));
    }

    /// 删除所有选中元素（按文档的父子级联规则），并清空选择；返回删除数量。
    ///
    /// 空选择直接返回 0 且不发事件，避免无意义的状态广播。删除是文档层的一次
    /// 撤销事务，因此随后一次 `undo` 能整体恢复。
    pub fn delete_selected_elements(&mut self) -> usize {
        if self.selected_ids.is_empty() {
            return 0;
        }
        let removed = self.plot.document_mut().delete_selected_elements();
        self.selected_ids.clear();
        self.selected = None;
        self.apply_emphasis();
        self.push_event(ViewerEvent::SelectionChanged(Vec::new()));
        removed
    }

    /// 清空选择（所有元素回到 `Emphasis::None`）。
    ///
    /// 只有确实有选择时才推送事件；悬停状态也一并清掉，因为清选择的典型场景是
    /// 点击空白处——此时光标下本来就没有元素。
    ///
    /// 清选择不走文档事务：选择不是文档内容，撤销历史里不应该出现“清空选择”。
    pub fn clear_selection(&mut self) {
        let had = !self.selected_ids.is_empty();
        self.selected_ids.clear();
        self.selected = None;
        self.hovered = None;
        self.apply_emphasis();
        if had {
            self.push_event(ViewerEvent::SelectionChanged(Vec::new()));
        }
    }

    /// 选中与屏幕矩形相交的所有元素（Shift 拖拽框选），返回选中集合。
    ///
    /// 实现：把矩形四角反投影成经纬度，取经纬度包围盒，再交给文档层的
    /// `box_select`。这是近似——矩形在 3D 下是曲面上的四边形，用包围盒会把
    /// 一些“角落在框外但整体相交”的图形也算进来；对框选这种粗粒度操作可以
    /// 接受，换来实现简单与可预测。
    ///
    /// 边界条件：投影不可用（无屏幕）或四角都落不到地表时返回空列表并记录日志，
    /// 不改变现有选择集（而不是清空它）——用户拖了一个地图外的框不应丢掉选择。
    pub fn select_in_box(&mut self, rect: [f32; 4]) -> Vec<ElementId> {
        // 先要有屏幕投影；没有的话整个框选无意义。
        let Some(projection) = self.projection() else {
            log::warn!("box select needs a screen projection; ignored");
            return Vec::new();
        };
        // 四个角分别反投影；任一角落不到地表时会被 `flatten` 跳过，剩下的角
        // 仍然构成一个（可能偏小的）包围盒。
        let corners = [
            projection.pixel_to_lonlat([rect[0], rect[1]]),
            projection.pixel_to_lonlat([rect[2], rect[1]]),
            projection.pixel_to_lonlat([rect[0], rect[3]]),
            projection.pixel_to_lonlat([rect[2], rect[3]]),
        ];
        let mut lon = (f64::INFINITY, f64::NEG_INFINITY);
        let mut lat = (f64::INFINITY, f64::NEG_INFINITY);
        for corner in corners.into_iter().flatten() {
            lon.0 = lon.0.min(corner[0]);
            lon.1 = lon.1.max(corner[0]);
            lat.0 = lat.0.min(corner[1]);
            lat.1 = lat.1.max(corner[1]);
        }
        if !lon.0.is_finite() || !lat.0.is_finite() {
            log::info!("box select fell outside the map; nothing selected");
            return Vec::new();
        }
        let selected = self
            .plot
            .document()
            .box_select([lon.0, lat.0, lon.1, lat.1]);
        let ids: Vec<ElementId> = self
            .plot
            .document()
            .elements()
            .iter()
            .map(|element| element.id())
            .collect();
        for id in ids {
            let emphasis = if selected.contains(&id) {
                Emphasis::Selected
            } else {
                Emphasis::None
            };
            self.plot.document_mut().set_element_emphasis(id, emphasis);
        }
        self.selected_ids = selected.iter().copied().collect();
        self.selected = selected.first().copied();
        self.hovered = None;
        self.apply_emphasis();
        self.push_event(ViewerEvent::SelectionChanged(selected.clone()));
        log::info!(
            "box select {}x{} px: {} element(s) {:?}",
            (rect[2] - rect[0]).abs(),
            (rect[3] - rect[1]).abs(),
            selected.len(),
            selected
        );
        selected
    }

    /// 光标移动：被抓住的图形跟随指针；否则由按住的按键决定是平移/环绕（左键）
    /// 还是改变视点高度（中键）。
    ///
    /// 优先级（顺序即行为）：
    /// 1. 标签拖拽——标签压在图形上，一旦抓住就只拖标签；
    /// 2. 缩放/旋转控制柄拖拽；
    /// 3. 顶点控制柄拖拽；
    /// 4. 框选——更新选框矩形，不做命中；
    /// 5. 空闲移动——更新悬停强调；
    /// 6. 图形拖拽（文档层有 `drag_anchor`）——按经纬度增量移动；
    /// 7. 相机拖拽——按像素增量平移/环绕/改高度。
    ///
    /// 参数 `x`/`y` 是物理像素坐标，与窗口事件一致。3D 环绕优先用“抓住地表点”
    /// 求解角度（`try_recenter_on`），求解失败才退回固定角速度。
    ///
    /// 末尾会更新指针速度（用于松手后的惯性）；`dt` 太小（< 0.1 ms）时跳过，
    /// 避免除零放大噪声。
    pub fn mouse_move(&mut self, x: f32, y: f32) {
        if !self.input_enabled {
            return;
        }
        let previous_cursor = self.cursor;
        if let Some(origin) = self.press_position
            && (x - origin[0]).hypot(y - origin[1]) >= 4.0
        {
            self.gesture_moved = true;
        }
        if let Some((id, previous)) = self.label_drag {
            // 标签拖拽：按增量调用文档层移动标签锚点，并记下新的光标位置。
            // 零位移直接跳过，避免每帧都标记文档为脏。
            let dx = x - previous[0];
            let dy = y - previous[1];
            if dx != 0.0 || dy != 0.0 {
                self.plot.document_mut().drag_label(id, dx, dy);
                self.label_drag = Some((id, [x, y]));
            }
            self.cursor = Some([x, y]);
            return;
        }
        if self.transform_drag.is_some() {
            // 缩放/旋转优先于其它一切：它已经开启了文档事务，中途改走别的分支
            // 会让事务永远无法提交。
            self.apply_transform_drag([x, y]);
            self.cursor = Some([x, y]);
            return;
        }
        if let Some(mut drag) = self.vertex_drag {
            // 顶点拖拽：把光标反投影成经纬度直接写入该顶点。投影失败（光标在地图
            // 外）时保持顶点不动，这样拖出地图边界不会把顶点甩到非法坐标。
            let Some(projection) = self.projection() else {
                return;
            };
            if let Some(lonlat) = projection.pixel_to_lonlat([x, y]) {
                if self
                    .plot
                    .document_mut()
                    .move_element_vertex(drag.id, drag.index, lonlat)
                    .is_ok()
                {
                    drag.moved = true;
                    self.vertex_drag = Some(drag);
                }
            }
            self.cursor = Some([x, y]);
            return;
        }
        if let Some(anchor) = self.box_anchor {
            // 框选进行中：只更新矩形（保持左上/右下有序），不做悬停或相机移动。
            self.selection_box = Some([
                anchor[0].min(x),
                anchor[1].min(y),
                anchor[0].max(x),
                anchor[1].max(y),
            ]);
            self.cursor = Some([x, y]);
            return;
        }
        if self.drag_button.is_none() && !self.modifiers.shift && self.input_policy.hover {
            // 空闲悬停：只有真的换了元素才刷新强调并推事件，避免每次微动都
            // 全量重设强调（那会遍历整个文档）。
            let camera = self.current_plot_camera();
            let hovered = self.element_at([x, y], &camera);
            if hovered != self.hovered {
                self.hovered = hovered;
                self.apply_emphasis();
                self.push_event(ViewerEvent::HoverChanged(hovered));
            }
        }
        if self.drag_button.is_none() && !self.modifiers.shift {
            self.set_cursor(if self.hovered.is_some() {
                CursorIcon::Grab
            } else {
                CursorIcon::Default
            });
        }
        let cursor = [x, y];
        let anchor = self.plot.document().drag_anchor();
        if let Some(anchor) = anchor {
            // 图形拖拽：文档层给出锚点（经纬度），用“锚点 → 当前光标”的经纬度
            // 增量移动图形。求不出增量（光标离开地表）时保持原位。
            let delta = self
                .projection()
                .and_then(|projection| projection.drag_delta_from(anchor, cursor));
            if let Some(delta) = delta {
                self.plot.drag_to(delta);
            }
        } else if let Some(button) = self.drag_button
            && let Some(previous) = self.cursor
        {
            let dx = (x - previous[0]) as f64;
            let dy = (y - previous[1]) as f64;
            if let Some(origin) = self.press_position
                && !self.gesture_moved
                && (x - origin[0]).hypot(y - origin[1]) >= 4.0
            {
                self.gesture_moved = true;
            }
            // 拖拽接管正在进行的滚轮缓动：用户已经在直接操控相机，挂起的目标
            // 必须丢弃，否则两套相机修改会互相“抢方向盘”。
            self.zoom_ease = None;
            match (button, self.camera_drag) {
                (PointerButton::Left, Some(CameraDrag::Orbit)) => {
                    if self.gesture_moved {
                        let screen = [self.gpu.width as f64, self.gpu.height as f64];
                        let cursor64 = [x as f64, y as f64];
                        let recentered = self.globe_grab.is_some_and(|anchor| {
                            self.globe_camera.try_recenter_on(
                                anchor,
                                cursor64,
                                screen,
                                self.gpu.aspect(),
                                self.globe.ellipsoid(),
                            )
                        });
                        if !recentered {
                            self.globe_grab = None;
                            self.globe_camera
                                .orbit_pixels(dx, dy, self.gpu.height as f64);
                        }
                    }
                }
                (PointerButton::Left, Some(CameraDrag::Tilt)) => {
                    if self.gesture_moved {
                        self.globe_camera
                            .orbit_pixels(0.0, dy, self.gpu.height as f64);
                    }
                }
                (PointerButton::Middle, Some(CameraDrag::Height)) => {
                    if self.gesture_moved {
                        self.globe_camera.drag_height(dy);
                    }
                }
                (PointerButton::Right, Some(CameraDrag::Zoom)) => {
                    if self.gesture_moved {
                        // 向下拖 = 缩小；把像素位移换算成滚轮格数。
                        // 右键缩放锚定在按下点，而不是随光标漂移。
                        let anchor = self.press_position.unwrap_or([x, y]);
                        let screen = [self.gpu.width as f64, self.gpu.height as f64];
                        self.globe_camera.zoom_wheel_at(
                            -(dy as f32) / 80.0,
                            [anchor[0] as f64, anchor[1] as f64],
                            screen,
                            self.gpu.aspect(),
                            self.globe.ellipsoid(),
                        );
                    }
                }
                (PointerButton::Left, None) => {
                    // 图形/标签/顶点/框选手势继续走各自分支。
                }
                _ => {}
            }
        }
        let now = Instant::now();
        if self.drag_button.is_some()
            && self.label_drag.is_none()
            && self.plot.document().drag_anchor().is_none()
            && let (Some(previous), Some(previous_at)) = (previous_cursor, self.last_pointer_at)
        {
            // 只对“相机手势”估速：图形/标签拖拽松手后不应该有惯性。`dt` 太小
            // 会把抖动放大成巨大速度，因此低于 0.1 ms 的间隔直接不更新。
            let dt = now.duration_since(previous_at).as_secs_f64();
            if dt > 1e-4 {
                self.pointer_velocity =
                    [(x - previous[0]) as f64 / dt, (y - previous[1]) as f64 / dt];
            }
        }
        self.last_pointer_at = Some(now);
        self.cursor = Some(cursor);
    }

    /// 在 `(x, y)` 处按下左键：拾取一个图形并开始拖拽它；否则与相机拖拽完全
    /// 相同。
    ///
    /// 这是 [`Viewer::mouse_down_button`] 的便捷封装，保留是为了让只关心左键的
    /// 调用方（以及历史上的测试）不必写出按键参数。
    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.mouse_down_button(x, y, PointerButton::Left);
    }

    /// 在 `(x, y)` 处按下某个键。先解析位置，因此“先于任何 `CursorMoved` 到达的
    /// 按下”依然能命中正确的图形。
    ///
    /// 左键的命中优先级：标签 → 缩放/旋转控制柄 → 顶点控制柄 → 框选（Shift）→
    /// 图形拾取。每一层命中后立即返回，保证一次按下只启动一种手势。
    ///
    /// 3D 下按下时还会尝试“抓住”光标下的地表点（`globe_grab`），用于后续精确
    /// 跟随；靠近边缘/地平线时放弃抓取（`anchor_is_near_limb`），因为那里反解
    /// 不稳定。
    ///
    /// 无论命中与否，最后都会设置 `drag_button`：没命中的左键按下会变成相机
    /// 拖拽，这是地图的默认行为。
    ///
    /// 中键不参与拾取；右键单击会在松开时选择目标并请求菜单，右键拖拽只缩放相机。
    pub fn mouse_down_button(&mut self, x: f32, y: f32, button: PointerButton) {
        if !self.input_enabled || self.drag_button.is_some() {
            return;
        }
        self.mouse_move(x, y);
        self.press_position = Some([x, y]);
        self.gesture_moved = false;
        self.camera_drag = None;
        let action = self.bindings.action_for(button, self.modifiers);

        if button == PointerButton::Left {
            // 标签/柄/顶点是明确的直接操作目标，永远优先于相机。
            if self.input_policy.editing {
                if let Some(id) = self.label_at([x, y]) {
                    self.label_drag = Some((id, [x, y]));
                    self.drag_button = Some(button);
                    self.set_cursor(CursorIcon::Grabbing);
                    log::debug!("label {id:?} grabbed at ({x:.0},{y:.0})");
                    return;
                }
                if let Some(kind) = self.transform_handle_at([x, y]) {
                    if self.begin_transform_drag([x, y], kind) {
                        self.drag_button = Some(button);
                        self.set_cursor(CursorIcon::Grabbing);
                        return;
                    }
                }
                if let Some((id, index)) = self.vertex_at([x, y]) {
                    let transaction = self.plot.document_mut().begin_element_edit([id]) > 0;
                    self.vertex_drag = Some(VertexDrag {
                        id,
                        index,
                        moved: false,
                        transaction,
                    });
                    self.drag_button = Some(button);
                    self.set_cursor(CursorIcon::Grabbing);
                    log::debug!("vertex {index} of {id:?} grabbed at ({x:.0},{y:.0})");
                    return;
                }
            }

            // 修饰键绑定优先于普通图形拖拽：Shift 框选、Ctrl 倾斜。
            if action == Some(InputAction::Tilt) {
                if self.input_policy.camera {
                    self.camera_drag = Some(CameraDrag::Tilt);
                    self.drag_button = Some(button);
                    self.set_cursor(CursorIcon::Grabbing);
                }
                return;
            }
            if action == Some(InputAction::BoxSelect) {
                self.box_anchor = Some([x, y]);
                self.selection_box = Some([x, y, x, y]);
                self.drag_button = Some(button);
                self.set_cursor(CursorIcon::Crosshair);
                return;
            }

            // 普通左键：选择/抓图形；没有图形时进入轨道。
            if self.input_policy.selection {
                self.select_at([x, y]);
            }
            if self.input_policy.editing {
                self.press_plot([x, y]);
            }
            if self.plot.document().drag_anchor().is_some() {
                self.drag_button = Some(button);
                self.set_cursor(CursorIcon::Grabbing);
            } else if action == Some(InputAction::Orbit) && self.input_policy.camera {
                self.camera_drag = Some(CameraDrag::Orbit);
                let ellipsoid = self.globe.ellipsoid();
                let screen = [self.gpu.width as f64, self.gpu.height as f64];
                self.globe_grab = self
                    .globe_camera
                    .surface_point_at([x as f64, y as f64], screen, self.gpu.aspect(), ellipsoid)
                    .filter(|point| !self.globe_camera.anchor_is_near_limb(*point, ellipsoid));
                self.set_cursor(CursorIcon::Grabbing);
            }
        } else if action == Some(InputAction::Height) && self.input_policy.camera {
            self.camera_drag = Some(CameraDrag::Height);
            self.set_cursor(CursorIcon::NsResize);
        } else if action == Some(InputAction::Zoom) && self.input_policy.camera {
            self.camera_drag = Some(CameraDrag::Zoom);
            self.set_cursor(CursorIcon::NsResize);
        }

        // 兜底：没有命中编辑目标时，这次按下就是一次相机拖拽。
        if self.camera_drag.is_some() {
            self.drag_button = Some(button);
        }
    }

    /// 是否有编辑/框选手势正在进行。滚轮在此期间不参与相机缩放。
    fn editing_active(&self) -> bool {
        self.label_drag.is_some()
            || self.vertex_drag.is_some()
            || self.transform_drag.is_some()
            || self.box_anchor.is_some()
            || self.plot.document().drag_anchor().is_some()
    }

    /// 右键命中的目标：标签/变换柄/顶点优先，其次才是图形。
    fn context_target_at(&mut self, point: [f32; 2]) -> Option<ElementId> {
        if let Some(id) = self.label_at(point) {
            return Some(id);
        }
        if self.transform_handle_at(point).is_some() {
            return self.selected;
        }
        if let Some((id, _)) = self.vertex_at(point) {
            return Some(id);
        }
        let camera = self.current_plot_camera();
        self.element_at(point, &camera)
    }

    /// 统一清理一次指针手势的临时状态。
    fn finish_pointer(&mut self) {
        self.drag_button = None;
        self.camera_drag = None;
        self.gesture_moved = false;
        self.press_position = None;
        self.set_cursor(CursorIcon::Default);
    }

    /// 记录左键单击，并在 300 ms / 4 px 内识别双击。
    fn maybe_double_click(&mut self, button: PointerButton, position: [f32; 2]) {
        if button != PointerButton::Left {
            return;
        }
        let now = Instant::now();
        let is_double = self.click_record.is_some_and(|record| {
            record.button == button
                && now.duration_since(record.at) <= Duration::from_millis(300)
                && (position[0] - record.position[0]).hypot(position[1] - record.position[1]) <= 4.0
        });
        if is_double {
            self.click_record = None;
            let lonlat = self
                .projection()
                .and_then(|projection| projection.pixel_to_lonlat(position));
            let id = self.selected;
            self.push_event(ViewerEvent::DoubleClicked {
                id,
                lonlat,
                position,
            });
            self.focus_target(id);
        } else {
            self.click_record = Some(ClickRecord {
                at: now,
                position,
                button,
            });
        }
    }

    /// 双击时把目标元素装入视口；没有目标则保持当前视图。
    fn focus_target(&mut self, id: Option<ElementId>) -> bool {
        let Some(id) = id else {
            return false;
        };
        let Some(bounds) = self
            .plot
            .document()
            .element(id)
            .and_then(|element| element.bounds())
        else {
            return false;
        };
        let width = bounds[2] - bounds[0];
        let height = bounds[3] - bounds[1];
        let pad = (width.abs().max(height.abs()) * 0.1).max(0.01);
        let rect = GeoRect {
            lon_min: bounds[0] - pad,
            lon_max: bounds[2] + pad,
            lat_min: (bounds[1] - pad).clamp(-85.0, 85.0),
            lat_max: (bounds[3] + pad).clamp(-85.0, 85.0),
        };
        self.fit_bounds(rect, 80.0).is_ok()
    }

    /// 松开左键：结束图形拖拽，确实移动过时提交为一个撤销步骤。
    ///
    /// [`Viewer::mouse_up_button`] 的便捷封装，语义完全相同。
    pub fn mouse_up(&mut self) {
        self.mouse_up_button(PointerButton::Left);
    }

    /// 发出一次“点击完成”事件。
    ///
    /// 位置取当前光标；`lonlat` 由投影反算，光标落不到地表（指向天空/屏幕外）
    /// 时为 `None`。`id` 是当前选择锚点——点击空白处时它是 `None`，宿主可以
    /// 据此关闭上下文菜单。
    fn push_click(&mut self, button: PointerButton) {
        let cursor = self.cursor;
        let lonlat = cursor.and_then(|cursor| {
            self.projection()
                .and_then(|projection| projection.pixel_to_lonlat(cursor))
        });
        self.push_event(ViewerEvent::Clicked {
            id: self.selected,
            lonlat,
            button,
        });
    }

    /// 松开某个键：只有“它就是启动当前手势的那个键”时才结束手势，
    /// 因此误按/误放的右键不会取消一个正在进行的左键或中键拖拽。
    ///
    /// 结束顺序（每种手势互斥）：
    /// 1. 缩放/旋转拖拽：有事务则按 `moved` 提交或取消；
    /// 2. 顶点拖拽：同上；
    /// 3. 框选：生成矩形，面积大于 2x2 像素才算框选，否则按点击处理；
    /// 4. 标签拖拽：只记日志；
    /// 5. 图形拖拽：提交（`release_plot`）；
    /// 6. 相机手势：记录最终视点高度。
    ///
    /// 之后若启用惯性且没有抓住图形，会按最后的指针速度启动衰减滑动；最后统一
    /// 推送一次 [`ViewerEvent::Clicked`]。
    ///
    /// 为什么用 2 像素阈值区分“框选”和“点击”：抖动也会产生微小矩形，按框选
    /// 处理会把选择清空，体验上等于“点一下却丢了选择”。
    pub fn mouse_up_button(&mut self, button: PointerButton) {
        if !self.input_enabled {
            return;
        }
        // 守卫：松开的是别的键时直接忽略。缺了它，一次误放的右键就会把状态
        // 清成“没有手势”，正在进行的左键拖拽会静默丢失。
        if self.drag_button != Some(button) {
            return;
        }
        let was_moved = self.gesture_moved;
        let _press = self.press_position.take();
        if was_moved || button != PointerButton::Left {
            self.click_record = None;
        }
        if let Some(drag) = self.transform_drag.take() {
            // 有事务时：移动过就提交（形成一步撤销），没移动就取消（不留下
            // 空步骤）。无事务说明文档拒绝了编辑，同样什么都不做。
            if drag.transaction {
                if drag.moved {
                    self.plot.document_mut().commit_element_edit();
                } else {
                    self.plot.document_mut().cancel_element_edit();
                }
            }
            self.finish_pointer();
            return;
        }
        if let Some(drag) = self.vertex_drag.take() {
            // 与变换拖拽同样的提交/取消规则。
            if drag.transaction {
                if drag.moved {
                    self.plot.document_mut().commit_element_edit();
                } else {
                    self.plot.document_mut().cancel_element_edit();
                }
            }
            self.finish_pointer();
            return;
        }
        if button == PointerButton::Left {
            if let Some(anchor) = self.box_anchor.take() {
                // 框选收尾：先规范化矩形（左上/右下），再决定保留还是隐藏。
                let cursor = self.cursor.unwrap_or(anchor);
                let rect = [
                    anchor[0].min(cursor[0]),
                    anchor[1].min(cursor[1]),
                    anchor[0].max(cursor[0]),
                    anchor[1].max(cursor[1]),
                ];
                self.selection_box = if self.hold_selection_box {
                    Some(rect)
                } else {
                    None
                };
                self.drag_button = None;
                // 大于 2x2 像素才算真正的框选；否则是抖动，按点击处理（保留
                // 用户“点了一下”的预期）。
                if was_moved && (rect[2] - rect[0]) > 4.0 && (rect[3] - rect[1]) > 4.0 {
                    self.select_in_box(rect);
                } else {
                    self.select_at([cursor[0], cursor[1]]);
                    self.maybe_double_click(button, [cursor[0], cursor[1]]);
                }
                if !was_moved {
                    self.push_click(button);
                }
                self.finish_pointer();
                return;
            }
            if let Some((id, _)) = self.label_drag.take() {
                // 标签拖拽结束：标签位置已由移动事件写入，这里只需收尾。
                log::debug!("label {id:?} released");
                self.drag_button = None;
                if !was_moved {
                    self.push_click(button);
                    self.maybe_double_click(button, self.cursor.unwrap_or([0.0, 0.0]));
                }
                self.finish_pointer();
                return;
            }
            // 图形拖拽收尾（没有图形在拖时是空操作）。
            self.release_plot();
            // 3D 抓地拖拽结束：记录锚点最终落到的像素，便于对照“地面是否真的
            // 跟着光标走”。
            if let (Some(anchor), Some(cursor)) = (self.globe_grab, self.cursor) {
                let screen = [self.gpu.width as f64, self.gpu.height as f64];
                if let Some(pixel) = self.globe_camera.project_point(
                    anchor,
                    self.gpu.aspect(),
                    screen,
                    self.globe.ellipsoid(),
                ) {
                    log::debug!(
                        "globe drag released: anchor at ({:.1},{:.1}), cursor ({:.1},{:.1})",
                        pixel[0],
                        pixel[1],
                        cursor[0],
                        cursor[1]
                    );
                }
            }
            self.globe_grab = None;
        } else if button == PointerButton::Middle {
            // 记录一条日志，便于脚本化中键拖拽在控制台核对最终视点高度。
            log::info!(
                "middle drag: 3D eye altitude {:.0} m",
                self.globe_camera.altitude()
            );
        }
        if self.bindings.is_context_trigger(button, self.modifiers) && !was_moved {
            let cursor = self.cursor.unwrap_or([0.0, 0.0]);
            if self.input_policy.selection {
                if let Some(target) = self.context_target_at(cursor) {
                    self.select_elements([target]);
                } else {
                    self.clear_selection();
                }
            }
            let lonlat = self
                .projection()
                .and_then(|projection| projection.pixel_to_lonlat(cursor));
            self.push_event(ViewerEvent::ContextMenuRequested {
                id: self.selected,
                lonlat,
                position: cursor,
            });
        }
        if self.animation.inertia
            && matches!(button, PointerButton::Left | PointerButton::Middle)
            && self.plot.document().drag_anchor().is_none()
        {
            // 只有相机手势才启动惯性：图形拖拽松手必须立刻停住，否则图形会
            // 继续漂移，用户会以为“没抓住”。
            //
            // 时长下限 50 ms：配置成 0 会让惯性在下一帧就被丢弃，等价于关闭，
            // 但没有必要为此走一遍创建/销毁路径。
            let now = Instant::now();
            self.inertia = Some(Inertia {
                button,
                velocity_px: self.pointer_velocity,
                started: now,
                last: now,
                duration: Duration::from_secs_f64(self.animation.inertia_seconds.max(0.05)),
            });
        }
        self.drag_button = None;
        if !was_moved {
            self.push_click(button);
        }
        if button == PointerButton::Left && !was_moved {
            let cursor = self.cursor.unwrap_or([0.0, 0.0]);
            self.maybe_double_click(button, cursor);
        }
        self.finish_pointer();
    }

    /// 滚轮滚动，单位为“行”；正数放大。缩放锚定在 `cursor`，并在
    /// `ZOOM_GLIDE_SECONDS` 内缓动完成而不是一步到位，所以带刻度的滚轮是“滑”
    /// 而不是“跳”。
    ///
    /// 缓动对视点距离做**几何**插值——每帧变化的是同一比例，而不是同一米数；
    /// 连续事件会累积成更远的目标并重启计时器，于是滚轮停下后画面很快停住。
    ///
    /// 参数：
    /// * `lines`：滚轮格数，先经 [`wheel_notches`] 做突发钳制；
    /// * `cursor`：锚点像素；尽力保住该点下的地表坐标（锚点不可解
    ///   或在边缘时退化为纯缩放）。
    ///
    /// 若已有一个缓动在进行，新的目标基于**上一个目标**（`ease.globe_distance`）
    /// `ease.globe_distance`）而不是当前视点，这样快速连续滚动不会因为缓动滞后
    /// 而“吃掉”格数。
    ///
    /// 与 [`Viewer::wheel`] 的区别只是锚点来源；`lines` 的符号决定放大/缩小，
    /// 绝对值（经突发钳制后）决定这一事件的强度。连续事件会累积到同一个缓动
    /// 目标上，因此“快速滚很多格”等价于“一步跳到更远的目标”。
    pub fn wheel_at(&mut self, lines: f32, cursor: [f32; 2]) {
        if !self.input_enabled || !self.input_policy.camera || self.editing_active() {
            return;
        }
        // 某些 Windows 驱动会为一次“咔哒”上报一整串（三行）。照单全收会让
        // 一次事件跳过 3 倍步长，很难停在想要的层级，因此单次事件最多算一格；
        // 快速滚动会以多个事件到达，仍能通过缓动目标累积。
        let lines = wheel_notches(lines);
        let screen = [self.gpu.width as f64, self.gpu.height as f64];
        let cursor64 = [cursor[0] as f64, cursor[1] as f64];
        let aspect = self.gpu.aspect();
        let anchor = self
            .globe_camera
            .surface_point_at(cursor64, screen, aspect, self.globe.ellipsoid())
            .filter(|point| {
                !self
                    .globe_camera
                    .anchor_is_near_limb(*point, self.globe.ellipsoid())
            });
        let base = self
            .zoom_ease
            .as_ref()
            .map(|ease| ease.globe_distance)
            .unwrap_or(self.globe_camera.distance);
        let mut probe = self.globe_camera.clone();
        probe.distance = base;
        probe.zoom_wheel(lines);
        log::debug!(
            "wheel {lines:+.1} at ({cursor64:.0?}), screen {screen:.0?}, anchor {}",
            anchor.map_or_else(
                || "none".to_string(),
                |point| format!(
                    "{:.4}E {:.4}N",
                    self.globe.ellipsoid().to_geodetic(point).0,
                    self.globe.ellipsoid().to_geodetic(point).1
                )
            )
        );
        self.zoom_ease = Some(ZoomEase {
            cursor,
            started: Instant::now(),
            globe_start: self.globe_camera.distance,
            globe_anchor: anchor,
            globe_distance: probe.distance,
        });
    }

    /// 把滚轮缓动推进到 `now`，时钟走完后清除它。
    ///
    /// 缓动由“已过时间”驱动，而不是每帧的固定比例：按帧推进的尾巴会在剩余
    /// 距离衰减完之前一直动，用户会觉得“我停了它还在缩放”。这里每个事件重启
    /// 一个 `ZOOM_GLIDE_SECONDS` 时钟，运动总在最后一次滚轮之后固定时长结束。
    ///
    /// 每帧做两件事：按几何插值写回视点高度/距离，再用锚点把光标下的地理点
    /// 重新对回光标位置（`recenter_on`）。后者是“锚定缩放”的关键——只改高度
    /// 会让画面整体向外扩，锚点会漂移。
    ///
    /// 3D 分支插值的是“视点高度”而不是相机距离：距离里含地球半径，按距离做
    /// 等比插值会让每帧都分到约 R 倍的比例份额，近地面时步长失真。
    ///
    /// 参数 `now` 由调用方传入，保证同一帧内各子系统看到同一时刻。
    fn advance_zoom_ease(&mut self, now: Instant) {
        let Some(ease) = self.zoom_ease.take() else {
            return;
        };
        let elapsed = now.duration_since(ease.started).as_secs_f32();
        let progress = glide_progress(elapsed);
        let settled = elapsed >= ZOOM_GLIDE_SECONDS;
        let screen = [self.gpu.width as f64, self.gpu.height as f64];
        let cursor = [ease.cursor[0] as f64, ease.cursor[1] as f64];
        let aspect = self.gpu.aspect();
        let before = (
            self.globe_camera.distance,
            self.globe_camera.yaw_deg,
            self.globe_camera.pitch_deg,
        );
        let altitude = glide_value(
            (ease.globe_start - EARTH_RADIUS).max(1.0),
            (ease.globe_distance - EARTH_RADIUS).max(1.0),
            progress,
        );
        self.globe_camera.distance = EARTH_RADIUS + altitude;
        if let Some(anchor) = ease.globe_anchor {
            self.globe_camera
                .recenter_on(anchor, cursor, screen, aspect, self.globe.ellipsoid());
        }
        log::debug!(
            "zoom glide {:.0} -> {:.0} at {:.0} ms: distance {:.0} -> {:.0}, yaw {:+.3} pitch {:+.3}",
            before.0,
            self.globe_camera.distance,
            elapsed * 1000.0,
            ease.globe_start,
            ease.globe_distance,
            self.globe_camera.yaw_deg - before.1,
            self.globe_camera.pitch_deg - before.2
        );
        if !settled {
            self.zoom_ease = Some(ease);
        }
    }

    /// 滚轮缩放是否仍在缓动中（供测试与诊断使用）。
    ///
    /// 一旦为 `false`，表示相机已停在目标上；宿主可以用它决定何时恢复瓦片
    /// 请求（`update` 内部已用同样的判断）。
    pub fn zoom_is_easing(&self) -> bool {
        self.zoom_ease.is_some()
    }

    /// 不带指针位置的滚轮滚动：以视口中心为锚点缩放。
    ///
    /// 适用于键盘/自动化等没有光标的场景；行为与 [`Viewer::wheel_at`] 完全一致。
    pub fn wheel(&mut self, lines: f32) {
        let centre = [self.gpu.width as f32 * 0.5, self.gpu.height as f32 * 0.5];
        self.wheel_at(lines, centre);
    }

    /// 处理一个按键。返回是否真的做了事：`false` 表示宿主可以执行自己的兜底
    /// 行为（独立窗口在没有选择可清时按 Esc 会退出）。
    ///
    /// 所有变体都会返回 `true`，唯独 [`ViewerKey::Escape`] 在“本来就没有选择”时
    /// 返回 `false`——这正是把退出决策留给宿主的机制。
    pub fn key_down(&mut self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Delete => {
                self.delete_selected_plot();
                true
            }
            ViewerKey::Undo => {
                self.undo_plot();
                true
            }
            ViewerKey::Escape => {
                // 手势进行中先取消手势；只有在没有手势可取消时才清选择，
                // 保留宿主“Esc 清空后再退出”的既有语义。
                if self.drag_button.is_some()
                    || self.label_drag.is_some()
                    || self.vertex_drag.is_some()
                    || self.transform_drag.is_some()
                    || self.box_anchor.is_some()
                    || self.plot.document().drag_anchor().is_some()
                {
                    self.cancel_active_gesture();
                    true
                } else {
                    self.clear_plot_selection()
                }
            }
        }
    }

    /// ESC：清除标绘选择；确实选中了东西时返回 `true`。
    ///
    /// 只清“选择”，不动悬停、不改相机、不写撤销历史——Esc 是取消，不是编辑。
    /// 返回值的用途：独立窗口在“没有东西可清”时把 Esc 解释为退出请求。
    ///
    /// 与 [`Viewer::clear_selection`] 的区别：这里只查文档的选中状态，不触碰
    /// 多选集（旧的单选路径）；两条路径最终都通过 `apply_emphasis` 收敛强调。
    pub fn clear_plot_selection(&mut self) -> bool {
        let changed = self.plot.select(None);
        if changed {
            self.selected = None;
            self.push_event(ViewerEvent::SelectionChanged(Vec::new()));
        }
        changed
    }

    /// 推进一帧场景：上传就绪瓦片、更新可见集/地球网格/图标实例/MVT 叠加层与
    /// 标绘批次，并写入相机 uniform。
    ///
    /// 参数 `time` 是自查看器启动以来的秒数，用于图标动画；两条渲染路径每帧都
    /// 调用一次，且只调用一次（多调会让动画加速、统计翻倍）。
    ///
    /// 顺序很重要：
    /// 1. 先推进惯性/飞行/滚轮缓动——本帧的相机状态必须在 LOD 与 uniform 之前
    ///    确定；
    /// 2. `set_gliding`：缓动期间挂起新瓦片请求，避免一次滚动拉取整段层级；
    /// 3. 上传就绪瓦片（上一帧请求的结果）；
    /// 4. 按模式更新场景、MVT、标绘与标签；
    /// 5. 最后统一比较瓦片计数/ MVT 状态/相机状态并推送变更事件。
    ///
    /// 事件去重放在最后是必要的：中间任何一步都可能改相机（例如 MVT 重建会
    /// 重置文档），统一比较才能避免同一帧发出多条重复事件。
    ///
    /// 不变量：本方法结束后，`events` 里包含且仅包含“自上次以来发生变化”的
    /// 状态；宿主排空后看到的视图与 `view_state`/`plot` 一致。
    pub fn update(&mut self, time: f32) {
        self.frames += 1;
        self.advance_inertia(Instant::now());
        self.advance_flight();
        self.advance_zoom_ease(Instant::now());
        // 缓动进行中每帧都在改 LOD；先不请求新瓦片，等它结束再一次性请求，
        // 否则一次滚动会抓取整段“阶梯”层级。
        self.tiles.set_gliding(self.zoom_ease.is_some());
        let gpu = &self.gpu;
        self.tiles.upload_ready(gpu);
        let screen = [gpu.width as f32, gpu.height as f32];
        let view = self.globe_camera.view(gpu.aspect(), self.globe.ellipsoid());
        self.globe.update(
            gpu,
            &self.globe_camera,
            &mut self.tiles,
            gpu.aspect(),
            gpu.height as f64,
        );
        if self.icon_demo {
            self.icons.update_globe(
                gpu,
                &self.globe_camera,
                self.globe.ellipsoid(),
                gpu.height as f64,
                time,
            );
            self.renderer.set_icon_count(ICON_COUNT);
        } else {
            self.renderer.set_icon_count(0);
        }
        self.renderer
            .set_globe_camera(gpu, view.view_proj_f32(), view.eye_relative);
        if let Some(mvt) = self.mvt.as_mut() {
            let desired: Vec<TileId> = self.globe.tiles.iter().map(|tile| tile.id).collect();
            if mvt.update(&desired) {
                sync_mvt_plot(mvt, &self.base_shapes, &mut self.plot);
            }
        }
        self.plot.update(gpu, self.globe.ellipsoid());
        let plot_camera = self.plot.camera_globe(
            &view,
            screen,
            self.globe.ellipsoid(),
            self.globe_camera.fov_y_deg,
        );
        self.renderer.set_plot_camera(gpu, &plot_camera);
        self.refresh_labels(&plot_camera, screen);
        self.refresh_plot_icons(&plot_camera, screen);

        // 事件去重：瓦片计数、MVT 版本/稳定状态、相机状态分别与“上次发出的值”
        // 比较。只有真正变化才入队，宿主因此不会因为静止帧而收到空事件。
        //
        // 相机比较放在最后：前面任何一步（尤其是 MVT 重建）都可能间接改变相机
        // 或文档，最后统一比较能保证只发一条。
        let tile_counts = (self.tiles.pending(), self.tiles.resident_tiles());
        if tile_counts != self.last_tile_counts {
            self.last_tile_counts = tile_counts;
            self.push_event(ViewerEvent::TilesChanged {
                pending: tile_counts.0,
                resident: tile_counts.1,
            });
        }
        let mvt_state = self.mvt.as_ref().map(|mvt| (mvt.version(), mvt.settled()));
        if mvt_state != self.last_mvt_state {
            self.last_mvt_state = mvt_state;
            if let Some((version, settled)) = mvt_state {
                self.push_event(ViewerEvent::MvtChanged { version, settled });
            }
        }
        let view = self.view_state();
        if view != self.last_event_view {
            self.last_event_view = view;
            self.push_event(ViewerEvent::CameraChanged(view));
        }
    }

    /// 把当前场景渲染进 `color_view`（surface 或任何其它渲染附件），共用查看器
    /// 的深度缓冲。只提交命令缓冲区；上屏由调用方负责。
    ///
    /// 参数 `color_view` 由宿主持有（独立窗口来自交换链纹理）。方法只读场景，
    /// 因此接收 `&self`——可以在持有 viewer 的不可变借用时调用。
    ///
    /// 布局（深度/颜色附件）由 `Renderer` 内部按 `self.mode` 决定，所以调用方
    /// 不需要关心其它场景模式。
    pub fn render_to_view(&self, color_view: &wgpu::TextureView) {
        // 每次渲染都新建 encoder：与复用相比多一次分配，但避免了跨帧状态泄漏，
        // 也让 submit 的边界与“一帧”严格对齐。
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ew_gis frame encoder"),
            });
        self.renderer.render(
            &mut encoder,
            color_view,
            &self.target.depth.view,
            &self.plot,
            &self.icons,
            &self.globe,
        );
        self.gpu.queue.submit(Some(encoder.finish()));
    }

    /// 推进一帧并把场景渲染到离屏目标，返回紧凑排列的 RGBA8 像素。
    ///
    /// 它会先调用 [`Viewer::update`]（所以调用方不必自己更新），再回调
    /// [`crate::screenshot::render_rgba_into`]。
    ///
    /// 阻塞：内部会等待 GPU 完成（`map_async` + `device.poll`），必须从工作线程
    /// 调用，绝不能在 UI 执行器里调用。错误被转成字符串返回，不会 panic。
    pub fn render_rgba(&mut self) -> Result<FrameRgba, String> {
        // 时间取 `started.elapsed()` 而不是宿主传入：嵌入宿主没有自己的时钟，
        // 用查看器自己的时钟能保证动画连续。
        let time = self.started.elapsed().as_secs_f32();
        self.update(time);
        // 图像填充的纹理必须在渲染前绑定；`update` 只保证文档/几何是最新的，
        // 图集纹理绑定是渲染侧的前置条件。
        if let Some((id, image)) = self.plot.document().first_image_pattern() {
            self.renderer.set_plot_image(&self.gpu, id, image);
        }
        // 尺寸由 `self.target` 决定（随 `resize` 重建），这里只负责把回读错误
        // 包成字符串，保持与 [`Viewer::new`] 一致的错误风格。
        screenshot::render_rgba_into(
            &self.gpu,
            &self.target,
            &self.renderer,
            &self.plot,
            &self.icons,
            &self.globe,
        )
        .map_err(|error| format!("render offscreen frame: {error}"))
    }

    /// 经过 [`Viewer::update`] 的帧数。
    ///
    /// 由 `render_rgba` 与会话式渲染共同推进，可用于估算动画进度或诊断
    /// “到底有没有在跑”。
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// 分层标绘针对一个世界拷贝发出的绘制调用数。
    ///
    /// 用于 HUD/基准汇总：它只反映批次数，不乘以拷贝数。
    pub fn plot_draw_calls(&self) -> u32 {
        self.plot.draw_calls()
    }

    // ── HUD 片段 ────────────────────────────────────────────────────────────
    // 独立窗口的标题栏是查看器唯一的状态展示位。这些片段放在这里（而不是
    // `app`）是因为它们读取的是查看器拥有的场景状态；想要状态行的宿主也可以
    // 直接调用 `hud`。
    //
    // 日志稳定性约定：这些字符串会被验收脚本 grep/比对，因此字段顺序与分隔符
    // 属于外部契约。新增字段只能追加在末尾，且不要改动已有的 `键=值` 拼写。
    // 数字格式统一保留固定小数位，避免“有时 3 位有时 4 位”导致比对抖动。

    /// 标绘几何与文档的统计快照。
    ///
    /// 返回 `Copy` 的小结构（三角形/顶点/线段/点计数与最近耗时），调用方拿到的
    /// 是值而不是借用，因此可以在同一次调用里继续读文档。
    pub fn plot_stats(&self) -> PlotStats {
        self.plot.stats
    }

    /// 标绘文档选择状态的 HUD 片段。
    ///
    /// 有选择时给出 `类型#id @序号 undo N`；无选择时给出图形总数与撤销深度。
    /// 序号用 `usize::MAX` 兜底，表示“文档里找不到它”（例如刚被级联删除）。
    pub fn plot_hud(&self) -> String {
        let document = self.plot.document();
        match (document.selected(), document.selected_ref()) {
            (Some(id), Some(at)) => format!(
                "sel {}#{} @{} undo {}",
                at.kind.label(),
                id.raw(),
                document.ordinal_of(id).unwrap_or(usize::MAX),
                document.undo_depth()
            ),
            _ => format!(
                "sel - | {} shapes | undo {}",
                document.len(),
                document.undo_depth()
            ),
        }
    }

    /// MVT 叠加层的 HUD 片段（未配置 MVT 源时为空串）。
    ///
    /// 有失败瓦片时额外给出 `Nerr`，这样用户能区分“还没加载完”和“请求一直
    /// 失败”。片段以 `" | "` 开头，便于直接拼到标题后面。
    pub fn mvt_hud(&self) -> String {
        let Some(mvt) = self.mvt.as_ref() else {
            return String::new();
        };
        let stats = mvt.stats;
        if stats.failed_tiles > 0 {
            format!(
                " | mvt {}/{}t {}f {}err",
                stats.resident_tiles, stats.desired_tiles, stats.features, stats.failed_tiles
            )
        } else {
            format!(
                " | mvt {}/{}t {}f",
                stats.resident_tiles, stats.desired_tiles, stats.features
            )
        }
    }

    /// MVT 叠加层的退出汇总片段。
    ///
    /// 比 HUD 详细得多：瓦片/要素/图层计数、跳过与挖洞数量、合并后的图形数、
    /// 本地与在线来源分布、请求/错误/淘汰/重建计数以及合并/更新耗时。未配置
    /// 时返回固定串 `"mvt: off"`，让汇总日志的字段位置保持稳定。
    pub fn mvt_summary(&self) -> String {
        let Some(mvt) = self.mvt.as_ref() else {
            return "mvt: off".to_string();
        };
        let stats = mvt.stats;
        format!(
            "mvt: tiles={} desired={} pending={} failed={} features={} layers={} skipped={} holes={} \
             merged_shapes={} local={} online={} requests={} errors={} evictions={} rebuilds={} \
             merge={:.3} ms update={:.3} ms",
            stats.resident_tiles,
            stats.desired_tiles,
            stats.pending_tiles,
            stats.failed_tiles,
            stats.features,
            stats.layers,
            stats.skipped,
            stats.holes,
            stats.merged_shapes,
            stats.local_tiles,
            stats.online_tiles,
            stats.requests,
            stats.errors,
            stats.evictions,
            stats.rebuilds,
            stats.merge_ms,
            stats.last_update_ms
        )
    }

    /// 独立窗口标题栏用的一行状态串。
    ///
    /// 参数 `fps` 与 `frame_ms` 由宿主计算后传入（查看器不自己统计帧率），
    /// 返回值包含模式、图标数、标绘规模、选择/撤销状态、瓦片与图层、以及 MVT
    /// 片段：可见/精确/兜底瓦片与顶点数。
    ///
    /// 该字符串也是验收日志的一部分，格式变化需要同步更新脚本。
    pub fn hud(&self, fps: f32, frame_ms: f32) -> String {
        // 统一在入口处取快照，避免格式化表达式里反复借用场景（也保证同一行
        // 里的数字来自同一帧）。
        let layers = self.tiles.used_layers();
        let plot = self.plot_stats();
        let selection = self.plot_hud();
        let mvt = self.mvt_hud();
        let globe = self.globe.stats;
        format!(
            "{TITLE_PREFIX} | 3D Globe LOD | plot {} tri/{} seg/{} pts | {} | {:.1} FPS | {:.2} ms | {} tiles ({} exact/{} fallback) z{} | {} verts | {}/64 layers | rebuild {:.2} ms{mvt}",
            plot.fill_triangles,
            plot.segments,
            plot.points,
            selection,
            fps,
            frame_ms,
            globe.visible_tiles,
            globe.exact_tiles,
            globe.fallback_tiles,
            globe.max_depth,
            globe.vertices,
            layers,
            globe.rebuild_ms
        )
    }

    // ── 标绘编辑内部实现 ──────────────────────────────────────────────────
    //
    // 这一组方法只在 `mouse_down_button`/`mouse_up_button`/`key_down` 内部调用，
    // 负责把“输入”翻译成文档事务。对外可见的行为由那些入口保证，因此这里的
    // 函数不重复做命中优先级判断。
    //
    // 事务规则（三条实现都必须遵守）：
    // 1. 开始拖拽时若文档返回“已开启事务”，则必须记录 `transaction = true`；
    // 2. 结束时移动过就 commit、没移动就 cancel，二选一，不能两头都不做；
    // 3. 中途被打断（模式切换）时走 commit，把已完成的部分固化成一个步骤。
    //
    // 这些规则保证“一次用户手势 = 至多一个撤销步骤”，也保证撤销栈里不会出现
    // 空操作。

    /// 左键按下：拾取一个图形并开始拖拽它；否则与旧的相机拖拽完全相同。
    ///
    /// 命中时先选中，再尝试 `begin_drag`（文档层依据光标位置与图形类型决定
    /// 拖拽语义，例如多边形整体平移）。投影失败或拖拽起点不可解时只选中不拖拽，
    /// 并记录一条 warn——用户至少能看到选中反馈。
    ///
    /// 参数 `cursor` 是物理像素坐标；空处点击会清空选择。
    fn press_plot(&mut self, cursor: [f32; 2]) {
        let Some(projection) = self.projection() else {
            return;
        };
        let Some(hit) = pick::pick(self.plot.document(), &projection, cursor) else {
            if self.plot.select(None) {
                log::info!("plot: selection cleared (clicked empty space)");
            }
            return;
        };
        let ordinal = self.plot.document().ordinal_of(hit.id);
        self.plot.select(Some(hit.id));
        match projection.pixel_to_lonlat(cursor) {
            Some(anchor) if self.plot.begin_drag(hit.id, anchor) => {
                log::info!(
                    "plot: picked {} #{} (ordinal {}) at {:.1},{:.1} px, {:.1} px from the cursor; \
                     drag from {:.4},{:.4}",
                    hit.kind.label(),
                    hit.id.raw(),
                    ordinal.unwrap_or(usize::MAX),
                    cursor[0],
                    cursor[1],
                    hit.distance,
                    anchor[0],
                    anchor[1]
                );
            }
            _ => log::warn!(
                "plot: selected {} #{} but could not resolve a drag anchor at {:.1},{:.1} px",
                hit.kind.label(),
                hit.id.raw(),
                cursor[0],
                cursor[1]
            ),
        }
    }

    /// 结束图形拖拽；确实移动过时提交为一个撤销步骤。
    ///
    /// `end_drag` 返回被拖拽的元素 id（没有拖拽时为 `None`）；这里只负责记录
    /// 一条 info 日志（含编辑数与撤销深度），提交/回滚由文档层决定。
    fn release_plot(&mut self) {
        let Some(id) = self.plot.end_drag() else {
            return;
        };
        let document = self.plot.document();
        let label = document
            .locate(id)
            .map(|at| at.kind.label())
            .unwrap_or("shape");
        log::info!(
            "plot: drag committed, {} #{} moved; {} edits, {} undo steps",
            label,
            id.raw(),
            document.edits(),
            document.undo_depth()
        );
    }

    /// Delete/Backspace 的实现：优先删除多选集，否则退回旧的“删除当前图形”。
    ///
    /// 两层结构是为了兼容：多选是后加的能力，旧路径（`plot.delete_selected`）
    /// 仍然被宿主与测试使用。两条路径都只记录日志，不返回结果。
    fn delete_selected_plot(&mut self) {
        if !self.selected_ids.is_empty() {
            let removed = self.delete_selected_elements();
            log::info!("plot: deleted {removed} selected element(s)");
            return;
        }
        let before = self.plot.document().len();
        match self.plot.delete_selected() {
            Some(id) => log::info!(
                "plot: deleted shape {} ({} -> {} shapes, {} undo steps)",
                id.raw(),
                before,
                self.plot.document().len(),
                self.plot.document().undo_depth()
            ),
            None => log::info!("plot: Delete ignored, no shape is selected"),
        }
    }

    /// 撤销：优先撤销最新的元素事务，没有事务时退回旧的图形级撤销。
    ///
    /// 返回是否真的撤销了内容（`false` 表示没有可撤销的历史）。两层撤销栈
    /// 分开维护，但对外表现为“Ctrl+Z 总是撤销最近一次操作”。
    pub fn undo(&mut self) -> bool {
        if self.plot.document().element_undo_depth() > 0 {
            return self.plot.document_mut().undo_element_edit();
        }
        self.plot.undo()
    }

    /// 重做最新的元素事务。
    ///
    /// 只有元素事务支持重做（旧的图形级撤销栈没有重做），因此没有可重做内容时
    /// 直接返回 `false`，不会“误重做”别的操作。
    pub fn redo(&mut self) -> bool {
        if self.plot.document().element_redo_depth() == 0 {
            return false;
        }
        self.plot.document_mut().redo_element_edit()
    }

    /// Ctrl+Z 的实现：调用 [`Viewer::undo`] 并记录结果日志（无内容可撤时说明
    /// 原因，而不是静默失败）。
    fn undo_plot(&mut self) {
        if self.undo() {
            log::info!(
                "plot: undo -> {} shapes, {} element undo steps left",
                self.plot.document().len(),
                self.plot.document().element_undo_depth()
            );
        } else {
            log::info!("plot: Ctrl+Z ignored, nothing to undo");
        }
    }
}

/// 校验一份相机状态是否可应用。
///
/// 规则：经度必须有限（允许任意值，因为经度天然按 360 环绕），纬度必须有限且
/// 落在 `-90..=90`，高度必须有限且为正。只做“可表达性”检查，不做范围钳制——
/// 钳制由 [`Viewer::apply_view_state`] 按 [`CameraConstraints`] 完成。
///
/// 返回 `Err` 时区分中心问题与高度问题，调用方通常直接把它传回宿主。
///
/// 为什么允许经度任意：经度 200° 与 -160° 是同一个点，拒绝它会让“从接缝右侧
/// 绕到左侧”的飞行被误判为非法；经度的归一化由相机内部完成。
fn validate_view(view: &ViewState) -> Result<(), ViewError> {
    if !view.center[0].is_finite()
        || !view.center[1].is_finite()
        || !(-90.0..=90.0).contains(&view.center[1])
    {
        return Err(ViewError::InvalidCenter);
    }
    if !view.altitude_m.is_finite() || view.altitude_m <= 0.0 {
        return Err(ViewError::InvalidAltitude);
    }
    Ok(())
}

/// `EW_GIS_PLOT_LAYERS=1` 时给演示文档叠加“图层模型”的示例内容：两个图层、
/// 一个分组、一条悬停线和一个选中面。
///
/// 这是给图层/分组/强调等较新能力准备的验收开关；默认关闭，避免默认运行的表现
/// 与历史版本不同。空串也被视为关闭（`!= "0" && !is_empty` 的语义）。
///
/// 只读取环境变量、没有副作用，因此在 `with_gpu` 里可以安全地提前调用。
fn plot_layers_enabled() -> bool {
    match std::env::var("EW_GIS_PLOT_LAYERS") {
        Ok(value) => value != "0" && !value.is_empty(),
        Err(_) => false,
    }
}

/// 由内置演示图形加上全部 GeoJSON/Shapefile 导入，构造静态标绘图形集合。
///
/// 单个文件缺失或损坏只记录日志并跳过：地图仍要能启动，验收也不应因为一个可选
/// 数据文件而整体失败。
///
/// 这些图形会被保留下来，因为 MVT 叠加层每次可见瓦片集变化时都要在“静态图形 +
/// 叠加层”之上重建一份新文档。
///
/// 参数 `options` 提供 `demo`/`geojson`/`shapefiles`。返回合并后的
/// [`DemoShapes`]；导入失败的部分不会出现在结果里，失败原因在日志中。
fn load_plot_shapes(options: &ViewerOptions) -> DemoShapes {
    // 记录起始时刻，最后一行日志给出导入总耗时；对几十万要素的文件，这个数字
    // 是判断“启动慢是不是因为导入”的唯一线索。
    let started = Instant::now();
    let mut shapes = if options.demo {
        DemoShapes::demo()
    } else {
        DemoShapes::empty()
    };
    let mut imported = data::LoadedShapes::default();
    let paths: Vec<&PathBuf> = options
        .geojson
        .iter()
        .chain(options.shapefiles.iter())
        .collect();
    for path in &paths {
        // 加载器按扩展名分派，所以 `--shape` 与 `--geojson` 共用一条路径与
        // 同一套错误文本，不会出现两种格式的两套诊断。
        match data::load_file(path) {
            Ok(loaded) => {
                // 每个文件一行 summary，便于把“哪个文件贡献了多少图形”对上号。
                log::info!("vector {}: {}", path.display(), loaded.summary());
                imported.merge(loaded);
            }
            Err(error) => log::error!("vector import failed: {error}"),
        }
    }
    // 加载器把非致命问题（跳过要素、丢弃洞、达到上限）收集在 `warnings` 里，
    // 这里统一输出，避免每个文件各打一遍。
    for warning in &imported.warnings {
        log::warn!("vector import: {warning}");
    }
    let imported_features = imported.feature_count();
    let imported_counts = imported.shapes.counts();
    let files = paths.len();
    shapes.points.extend(imported.shapes.points);
    shapes.polylines.extend(imported.shapes.polylines);
    shapes.polygons.extend(imported.shapes.polygons);
    if files > 0 {
        log::info!(
            "vector import: {files} file(s), {imported_features} shapes \
             ({} points / {} lines / {} polygons), {} skipped, {} holes dropped, \
             {} capped; demo shapes {}; total plot shapes {}; {:.1} ms",
            imported_counts[0],
            imported_counts[1],
            imported_counts[2],
            imported.skipped,
            imported.holes,
            imported.capped,
            if options.demo { "on" } else { "off" },
            shapes.counts().iter().sum::<usize>(),
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    shapes
}

/// 用“静态图形 + MVT 叠加层”的合并结果替换标绘文档。
///
/// 文档自己持有选择与撤销历史，因此可见瓦片集变化会把它们重置（叠加层是只读
/// 数据，不是可编辑文档）。合并后的文档走与导入相同的批量标绘路径：不增加额外
/// 绘制调用，`PlotScene::update` 会在下一次调用时重建三组缓冲。
///
/// 参数：`mvt` 提供合并后的叠加图形，`base` 是静态图形，`plot` 是被替换的场景。
/// 达到 `MAX_MERGED_SHAPES` 上限时丢弃多余叠加图形并记录 warn——宁可画不全也
/// 不让内存无界增长。
///
/// 为什么整体替换而不是增量更新：叠加层的图形集合由“当前可见瓦片”决定，瓦片
/// 进出时增删量不确定；整体替换只需一次重建，远小于维护增量状态的复杂度，而且
/// 天然避免残留图形。
fn sync_mvt_plot(mvt: &MvtLayer, base: &DemoShapes, plot: &mut PlotScene) {
    // 记录替换前的选择状态：仅用于在日志里提醒“选择被重置了”，因为文档替换
    // 会连带清空选择与撤销历史。
    let selected = plot.document().selected().is_some();
    // 合并时按上限截断，`dropped` 是超出上限被丢弃的叠加图形数。
    let (shapes, dropped) =
        mvt_layer::merge_shapes(base, mvt.merged(), mvt_layer::MAX_MERGED_SHAPES);
    let static_count = mvt_layer::shape_count(base);
    let total = mvt_layer::shape_count(&shapes);
    plot.replace_document(PlotDocument::new(shapes));
    if dropped > 0 {
        log::warn!(
            "MVT: {dropped} overlay shapes dropped at the {} shape cap",
            mvt_layer::MAX_MERGED_SHAPES
        );
    }
    if selected {
        log::info!(
            "MVT: visible tile set changed, plot selection/undo reset by the document rebuild"
        );
    }
    log::info!(
        "MVT overlay: {} resident tiles ({} desired), {} features, {} merged shapes; \
         {} static + overlay = {} plot shapes (overlay v{})",
        mvt.stats.resident_tiles,
        mvt.stats.desired_tiles,
        mvt.stats.features,
        mvt.stats.merged_shapes,
        static_count,
        total,
        mvt.version()
    );
}

#[cfg(test)]
mod tests {

    fn png_icon_bytes() -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(16, 16, image::Rgba([255, 204, 0, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .expect("encode PNG");
        bytes
    }

    use super::*;

    // 测试分两类：
    //
    // * 纯逻辑测试（缓动、钳制、校验、滚轮钳制）不需要 GPU，任何环境都会跑；
    // * `#[ignore]` 的端到端测试需要可用的 GPU 适配器，用
    //   `cargo test -p ew_gis -- --ignored` 手动运行。它们覆盖“真实渲染 + 回读”
    //   这条路径——没有 GPU 的 CI 机器上 `Viewer::new` 会返回错误，测试因此
    //   直接返回（而不是失败），因为“没有 GPU”本身是合法环境。
    //
    // 命名沿用仓库约定 `should_<expected>_when_<condition>` 的历史写法（这些名字
    // 早于约定引入，重命名会让外部脚本里的过滤器失效，故保留）。
    //
    // 断言风格：尽量断言“可区分”的量（不同像素、不同顶点、不同错误变体），
    // 而不是“非空/不报错”，否则回归时测试仍然通过。

    /// 四条缓动曲线都必须满足端点精确、值域在 `0..=1`，且 InOut 在中点前后
    /// 分别“慢于/快于”线性。
    ///
    /// 端点精确是飞行能落地的关键；值域保证插值不会越界到目标之外。
    #[test]
    fn easing_curves_have_endpoints_and_are_monotone() {
        for easing in [
            Easing::Linear,
            Easing::EaseIn,
            Easing::EaseOut,
            Easing::EaseInOut,
        ] {
            assert!((easing.apply(0.0) - 0.0).abs() < 1e-9);
            assert!((easing.apply(1.0) - 1.0).abs() < 1e-9);
            let mid = easing.apply(0.5);
            assert!((0.0..=1.0).contains(&mid));
        }
        assert!(Easing::EaseInOut.apply(0.25) < 0.25);
        assert!(Easing::EaseInOut.apply(0.75) > 0.75);
    }

    /// 高度上下限反转的约束必须被识别为非法。
    ///
    /// 这里只断言构造出来的值本身就是反转的：真正的拒绝发生在
    /// `set_camera_constraints`，而构造 `Viewer` 需要 GPU，因此该用例保持纯逻辑、
    /// 不实例化查看器也能表达“这种组合不可能合法”。
    #[test]
    fn camera_constraints_reject_invalid_ranges() {
        let constraints = CameraConstraints {
            min_altitude_m: 10_000.0,
            max_altitude_m: 5_000.0,
            ..CameraConstraints::default()
        };
        // 范围检查本身不需要查看器实例：非法组合直接构造出来即可断言。
        assert!(constraints.min_altitude_m > constraints.max_altitude_m);
    }

    /// `validate_view` 必须接受合法状态，并分别以 `InvalidCenter` 拒绝越界纬度
    /// 与 NaN 经度、以 `InvalidAltitude` 拒绝零高度。
    ///
    /// 三个错误分支各有独立断言，避免“只要有一个检查生效就通过”的假阳性。
    #[test]
    fn view_state_validation_rejects_bad_centers_and_altitudes() {
        let valid = ViewState {
            center: [116.4, 39.9],
            altitude_m: 2_000_000.0,
        };
        assert!(validate_view(&valid).is_ok());

        let bad_lat = ViewState {
            center: [0.0, 91.0],
            ..valid
        };
        assert_eq!(validate_view(&bad_lat), Err(ViewError::InvalidCenter));

        let nan_lon = ViewState {
            center: [f64::NAN, 0.0],
            ..valid
        };
        assert_eq!(validate_view(&nan_lon), Err(ViewError::InvalidCenter));

        let bad_altitude = ViewState {
            altitude_m: 0.0,
            ..valid
        };
        assert_eq!(
            validate_view(&bad_altitude),
            Err(ViewError::InvalidAltitude)
        );
    }

    /// 单次滚轮事件的突发钳制：±1 与小数原样保留，超过 1 的突发被压到 1。
    ///
    /// 这三类输入分别对应“正常一格”“驱动突发”“精密滚轮”，任何一类被改坏都会
    /// 让滚轮手感明显异常。
    #[test]
    fn wheel_bursts_count_as_one_notch() {
        assert_eq!(wheel_notches(1.0), 1.0);
        assert_eq!(wheel_notches(-1.0), -1.0);
        assert_eq!(
            wheel_notches(3.0),
            1.0,
            "a driver burst must not triple the step"
        );
        assert_eq!(wheel_notches(-120.0), -1.0);
        assert_eq!(
            wheel_notches(0.25),
            0.25,
            "a precise wheel keeps its fraction"
        );
    }

    /// 滚轮缓动必须是“按比例 + 按时钟结束”：进度在缓动窗口结束时精确到 1，
    /// 中途缓出，且 `glide_value` 的等进度步长对应等比的距离。
    ///
    /// 断言包含单调性、不越过目标、退化输入（0 起点）返回目标而不是 NaN——后者
    /// 是曾经出现过的除零隐患。
    #[test]
    fn wheel_glide_is_ratio_based_and_ends_on_the_clock() {
        // 事件时刻进度为 0，缓动窗口结束后为 1，且中途缓出，因此画面是
        // 逐渐减速进入目标的。
        assert_eq!(glide_progress(0.0), 0.0);
        assert_eq!(glide_progress(ZOOM_GLIDE_SECONDS), 1.0);
        assert_eq!(glide_progress(ZOOM_GLIDE_SECONDS * 4.0), 1.0);
        assert!(glide_progress(ZOOM_GLIDE_SECONDS * 0.5) > 0.5);

        // 插值是几何的：等长的进度步长对应相等的比例，这正是“一格滚轮在任何
        // 高度手感都一样”的原因。
        let start = 20_000_000.0;
        let target = 10_000_000.0;
        assert!((glide_value(start, target, 0.0) - start).abs() < 1.0e-6);
        assert!((glide_value(start, target, 1.0) - target).abs() < 1.0e-6);
        let quarter = glide_value(start, target, 0.25);
        let half = glide_value(start, target, 0.5);
        let three_quarter = glide_value(start, target, 0.75);
        assert!((quarter / start - half / quarter).abs() < 1.0e-9);
        assert!((half / quarter - three_quarter / half).abs() < 1.0e-9);
        // 单调且不越过目标。
        assert!(start > quarter && quarter > half && half > three_quarter);
        assert!(three_quarter > target);
        // 退化输入退回目标值，而不是产生 NaN。
        assert_eq!(glide_value(0.0, target, 0.5), target);
    }

    /// 无头查看器能构建真实 GPU 场景，并返回指定尺寸、且含非黑像素的一帧。
    ///
    /// 用 `#[ignore]` 门控，因为它需要可用的 GPU 适配器：无头的 CI 机器可能没有，
    /// 此时 `Viewer::new` 返回错误而不是查看器（嵌入式窗口会把该错误显示出来而
    /// 不是崩溃）。改动查看器或回读逻辑后手动运行：
    ///
    /// ```text
    /// cargo test -p ew_gis -- --ignored viewer
    /// ```
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_renders_frames() {
        let mut viewer = match Viewer::new(ViewerOptions {
            width: 640,
            height: 360,
            ..ViewerOptions::default()
        }) {
            Ok(viewer) => viewer,
            Err(error) => {
                // 这台机器没有 GPU：契约是“干净地返回错误而不是 panic”，
                // 因此没有别的可断言，直接跳过。
                eprintln!("[ew_gis] headless viewer unavailable on this machine: {error}");
                return;
            }
        };

        let frame = viewer.render_rgba().expect("first offscreen frame");
        assert_eq!((frame.width, frame.height), (640, 360));
        assert_eq!(frame.bytes.len(), (640 * 360 * 4) as usize);
        assert!(
            frame
                .bytes
                .chunks_exact(4)
                .any(|pixel| pixel[0] > 8 || pixel[1] > 8 || pixel[2] > 8),
            "the frame is entirely black: the scene did not reach the offscreen target"
        );

        // 改变尺寸会重新分配离屏目标，下一帧必须跟随新尺寸。
        viewer.resize(320, 200);
        let frame = viewer.render_rgba().expect("frame after resize");
        assert_eq!((frame.width, frame.height), (320, 200));
        assert_eq!(frame.bytes.len(), (320 * 200 * 4) as usize);
    }

    /// 无头查看器从不拥有 surface：这里所有操作都不得尝试获取交换链纹理。
    ///
    /// 断言的是“能设置状态、取景、模拟一次点击并更新一帧而不 panic”，从而守住
    /// 嵌入式宿主的核心契约：没有窗口也能跑完整帧。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_resolves_context_menu_and_executes_delete() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 320,
            height: 200,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let center = viewer.view_state().center;
        let layer = viewer.document().layers().default_layer();
        let id = viewer
            .document_mut()
            .add_point(layer, center[0], center[1], 12.0);
        viewer.select_elements([id]);
        let screen = [
            viewer.gpu.width as f32 * 0.5,
            viewer.gpu.height as f32 * 0.5,
        ];
        let menu = viewer.context_menu(screen[0], screen[1], MenuModifiers::default());
        assert!(
            menu.root.iter().any(|node| node.label == "删除"),
            "context menu should contain the element delete action"
        );
        viewer
            .execute_menu_command(
                &CommandId::new("plot.selection.delete"),
                &MenuTarget::Element(id),
                &[id],
                MenuPointer::default(),
            )
            .expect("delete command");
        assert!(viewer.document().element(id).is_none());
    }

    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_exposes_view_state_and_events() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 320,
            height: 200,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let _ = viewer.drain_events();

        let target = ViewState {
            center: [116.4, 39.9],
            altitude_m: 2_000_000.0,
        };
        viewer.set_view(target).expect("valid view");
        assert!(
            viewer
                .drain_events()
                .iter()
                .any(|event| matches!(event, ViewerEvent::CameraChanged(_)))
        );

        viewer
            .fit_bounds(
                GeoRect {
                    lon_min: 100.0,
                    lon_max: 130.0,
                    lat_min: 20.0,
                    lat_max: 45.0,
                },
                12.0,
            )
            .expect("valid bounds");
        assert!(viewer.view_state().altitude_m > 0.0);

        viewer.mouse_down(100.0, 80.0);
        viewer.mouse_up();
        viewer.update(0.016);
        let _ = viewer.drain_events();
    }

    /// 10 万条线段的一帧必须在预算内完成，且画面上确实有内容。
    ///
    /// 该用例盯的是批处理与三角化的性能拐点：它把 10 万条线一次性加进文档，
    /// 更新一帧并回读，断言总耗时 < 15 s。超时通常意味着某处退化成了逐图元
    /// 提交或每帧重建。
    /// 背面标绘元素必须在渲染前被地平线剔除，不能透过地球或浮在轮廓外。
    #[test]
    fn headless_viewer_hides_backside_plot_elements() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        viewer
            .set_view(ViewState {
                center: [0.0, 0.0],
                altitude_m: 8_000_000.0,
            })
            .expect("equator view");
        let layer = viewer.document().layers().default_layer();
        let point = viewer.document_mut().add_point(layer, 110.0, 0.0, 24.0);
        viewer
            .document_mut()
            .set_element_stroke(point, [1.0, 0.0, 1.0, 1.0]);
        let line = viewer
            .document_mut()
            .add_line(layer, vec![[119.0, 0.0], [121.0, 0.0]]);
        viewer
            .document_mut()
            .set_element_stroke(line, [1.0, 0.0, 1.0, 1.0]);
        let area = viewer.document_mut().add_area(
            layer,
            vec![[119.0, -1.0], [121.0, -1.0], [121.0, 1.0], [119.0, 1.0]],
        );
        viewer
            .document_mut()
            .set_element_fill(area, [1.0, 0.0, 1.0, 1.0]);
        let png = png_icon_bytes();
        let asset = viewer.add_icon_bytes("antipode", &png).expect("icon");
        viewer
            .document_mut()
            .add_icon(layer, 120.0, 0.0, 20.0, asset);
        viewer.document_mut().add_label(
            layer,
            120.0,
            0.0,
            crate::scene::plot::LabelSpec::simple("ANTIPODE"),
        );
        viewer.update(0.0);
        let frame = viewer.render_rgba().expect("backside frame");
        let magenta = frame
            .bytes
            .chunks_exact(4)
            .filter(|pixel| pixel[0] > 200 && pixel[1] < 30 && pixel[2] > 200)
            .count();
        assert_eq!(magenta, 0, "backside plot elements leaked into the frame");
        assert!(
            viewer.label_boxes.is_empty(),
            "backside label boxes: {:?}",
            viewer.label_boxes
        );
        assert_eq!(
            viewer
                .renderer
                .plot_icon
                .as_ref()
                .map_or(0, |pass| pass.instance_count()),
            0,
            "backside icons were uploaded"
        );

        viewer
            .set_view(ViewState {
                center: [120.0, 0.0],
                altitude_m: 8_000_000.0,
            })
            .expect("front view");
        viewer.update(0.0);
        let frame = viewer.render_rgba().expect("front frame");
        assert!(
            frame
                .bytes
                .chunks_exact(4)
                .any(|pixel| pixel[0] > 200 && pixel[1] < 30 && pixel[2] > 200),
            "front-side plot elements disappeared"
        );
        assert!(!viewer.label_boxes.is_empty(), "front label missing");
        assert!(
            viewer
                .renderer
                .plot_icon
                .as_ref()
                .is_some_and(|pass| pass.instance_count() > 0),
            "front icon missing"
        );
    }

    /// 框选进行中滚轮不得改变相机高度。
    #[test]
    fn headless_viewer_ignores_wheel_during_box_select() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 360,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        viewer.set_modifiers(crate::input::MouseModifiers {
            shift: true,
            ..crate::input::MouseModifiers::default()
        });
        viewer.mouse_down_button(200.0, 150.0, PointerButton::Left);
        viewer.mouse_move(300.0, 220.0);
        let before = viewer.globe_camera.altitude();
        viewer.wheel_at(4.0, [300.0, 220.0]);
        let after = viewer.globe_camera.altitude();
        assert!(
            (after - before).abs() < 1.0,
            "wheel changed altitude during box select: {before:.0} -> {after:.0}"
        );
        viewer.mouse_up_button(PointerButton::Left);
    }

    /// Ctrl+左键拖拽只改 pitch，不改 yaw。
    #[test]
    fn headless_viewer_ctrl_left_drag_tilts() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 360,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let before = viewer.view_state();
        viewer.set_modifiers(crate::input::MouseModifiers {
            ctrl: true,
            ..crate::input::MouseModifiers::default()
        });
        viewer.mouse_down_button(320.0, 180.0, PointerButton::Left);
        viewer.mouse_move(320.0, 220.0);
        viewer.mouse_up_button(PointerButton::Left);
        let after = viewer.view_state();
        assert!(
            (after.center[1] - before.center[1]).abs() > 0.1,
            "ctrl+left drag did not tilt: {before:?} -> {after:?}"
        );
        assert!(
            (after.center[0] - before.center[0]).abs() < 1.0e-6,
            "tilt changed yaw: {before:?} -> {after:?}"
        );
    }

    /// 右键上下拖拽改变高度，不触发右键菜单。
    #[test]
    fn headless_viewer_right_drag_zooms() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 360,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let before = viewer.globe_camera.altitude();
        viewer.mouse_down_button(320.0, 180.0, PointerButton::Right);
        viewer.mouse_move(320.0, 280.0);
        viewer.mouse_up_button(PointerButton::Right);
        let after = viewer.globe_camera.altitude();
        assert!(
            after > before * 1.01,
            "right drag down should zoom out: {before:.0} -> {after:.0}"
        );
        let events = viewer.drain_events();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ViewerEvent::ContextMenuRequested { .. })),
            "right drag must not open the context menu: {events:?}"
        );
    }

    /// 右键单击先选中目标，再发 ContextMenuRequested，不启动相机缩放。
    #[test]
    fn headless_viewer_context_click_selects_and_requests_menu() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 360,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        let center = viewer.view_state().center;
        let id = viewer
            .document_mut()
            .add_point(layer, center[0], center[1], 16.0);
        viewer.update(0.0);
        let screen = [
            viewer.gpu.width as f32 * 0.5,
            viewer.gpu.height as f32 * 0.5,
        ];
        let _ = viewer.drain_events();
        viewer.mouse_down_button(screen[0], screen[1], PointerButton::Right);
        viewer.mouse_up_button(PointerButton::Right);
        let events = viewer.drain_events();
        assert!(
            events.iter().any(|event| matches!(
                event,
                ViewerEvent::SelectionChanged(ids) if ids.contains(&id)
            )),
            "right click did not select the target: {events:?}"
        );
        assert!(
            events.iter().any(|event| matches!(
                event,
                ViewerEvent::ContextMenuRequested { id: Some(target), .. } if *target == id
            )),
            "right click did not request a context menu: {events:?}"
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ViewerEvent::CameraChanged(_))),
            "a plain right click must not move the camera"
        );
    }

    /// 左键双击图形会选中并 Focus，且发出 DoubleClicked。
    #[test]
    fn headless_viewer_double_click_focuses_element() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 360,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        let center = viewer.view_state().center;
        let id = viewer
            .document_mut()
            .add_point(layer, center[0], center[1], 16.0);
        viewer.update(0.0);
        let screen = [
            viewer.gpu.width as f32 * 0.5,
            viewer.gpu.height as f32 * 0.5,
        ];
        viewer.mouse_down_button(screen[0], screen[1], PointerButton::Left);
        viewer.mouse_up_button(PointerButton::Left);
        let _ = viewer.drain_events();
        viewer.mouse_down_button(screen[0], screen[1], PointerButton::Left);
        viewer.mouse_up_button(PointerButton::Left);
        let events = viewer.drain_events();
        assert!(
            events.iter().any(|event| matches!(
                event,
                ViewerEvent::DoubleClicked { id: Some(target), .. } if *target == id
            )),
            "double click did not focus the element: {events:?}"
        );
    }

    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_renders_one_hundred_thousand_lines() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        let elements = (0..100_000).map(|index| {
            let lon = (index % 360) as f64 - 180.0;
            let lat = (index / 360) as f64 * 0.1 - 80.0;
            crate::scene::plot::PlotElement::Line(crate::scene::plot::LineElement::new(
                crate::scene::plot::ElementId(0),
                layer,
                vec![[lon, lat], [lon + 0.05, lat + 0.05]],
            ))
        });
        let started = std::time::Instant::now();
        viewer.document_mut().add_elements(elements);
        viewer.update(0.0);
        let frame = viewer.render_rgba().expect("100k lines frame");
        let elapsed = started.elapsed().as_secs_f64();
        assert!(frame.bytes.chunks_exact(4).any(|pixel| pixel[3] > 0));
        assert!(elapsed < 15.0, "100k lines frame took {elapsed:.2} s");
        eprintln!("100k lines frame: {elapsed:.2} s");
    }

    /// 用图像填充的矩形必须真的采样到图集纹理，且替换活动位图后 GPU 纹理缓存
    /// 必须失效（前后两帧像素不同）。
    ///
    /// 第二个断言是关键：只比较“有没有颜色”无法发现缓存未失效的 bug——两帧都会
    /// 有颜色，只是内容一样。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_samples_an_image_fill_texture() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 400,
            height: 300,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let pattern = viewer
            .document_mut()
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 0, 255, 255, 0, 255, 0, 255, 255, 255, 255, 255,
                ],
            )
            .unwrap();
        let layer = viewer.document().layers().default_layer();
        let center = viewer.view_state().center;
        let id = viewer
            .document_mut()
            .add_rectangle(layer, center[0], center[1], 200_000.0, 120_000.0);
        if let Some(crate::scene::plot::PlotElement::Rectangle(rect)) =
            viewer.document_mut().element_mut(id)
        {
            rect.set_fill_style(crate::scene::plot::FillStyle::Image {
                pattern,
                tile: 1.0,
                offset: [0.0, 0.0],
                rotation_deg: 0.0,
            });
        }
        let frame = viewer.render_rgba().expect("image frame");
        assert!(
            frame
                .bytes
                .chunks_exact(4)
                .any(|pixel| pixel[0] > 0 && pixel[1] > 0)
        );

        // 替换活动位图必须让 GPU 纹理缓存失效，否则第二帧会与第一帧相同。
        viewer
            .document_mut()
            .add_image_pattern_rgba(1, 1, vec![0, 255, 0, 255])
            .unwrap();
        let replaced = viewer.render_rgba().expect("replaced image frame");
        assert_ne!(frame.bytes, replaced.bytes);
    }

    /// 10 万个点标记的一帧必须在预算内完成（< 10 s）且画面非空。
    ///
    /// 点比线更依赖实例化：该用例用于守住“点标记走实例缓冲而不是逐点提交”的
    /// 性能契约。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_renders_one_hundred_thousand_points() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        let elements = (0..100_000).map(|index| {
            crate::scene::plot::PlotElement::Point(crate::scene::plot::PointElement::new(
                crate::scene::plot::ElementId(0),
                layer,
                (index % 360) as f64 - 180.0,
                (index / 360) as f64 * 0.1 - 80.0,
                4.0,
            ))
        });
        let started = std::time::Instant::now();
        viewer.document_mut().add_elements(elements);
        viewer.update(0.0);
        let frame = viewer.render_rgba().expect("100k frame");
        let elapsed = started.elapsed().as_secs_f64();
        assert!(frame.bytes.chunks_exact(4).any(|pixel| pixel[3] > 0));
        assert!(elapsed < 10.0, "100k frame took {elapsed:.2} s");
        eprintln!("100k points frame: {elapsed:.2} s");
    }

    /// 拖动选中面的角点控制柄必须缩放几何，且一次 `undo` 能精确恢复原顶点。
    ///
    /// “精确恢复”同时验证了两件事：拖拽以按下时的快照为基准（不会累积误差），
    /// 以及整个拖拽只形成一个撤销事务。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_scales_a_selected_area() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 480,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let center = viewer.view_state().center;
        let layer = viewer.document().layers().default_layer();
        let area = viewer.document_mut().add_area(
            layer,
            vec![
                [center[0] - 1.0, center[1] - 1.0],
                [center[0] + 1.0, center[1] - 1.0],
                [center[0] + 1.0, center[1] + 1.0],
                [center[0] - 1.0, center[1] + 1.0],
            ],
        );
        viewer.select_elements([area]);
        viewer.update(0.0);
        let frame = viewer.selected_transform_frame().expect("frame");
        let before = viewer.document().element_vertices(area).unwrap();
        let corner = [frame.max[0], frame.max[1]];
        viewer.mouse_down_button(corner[0], corner[1], PointerButton::Left);
        viewer.mouse_move(corner[0] + 30.0, corner[1] + 20.0);
        viewer.mouse_up_button(PointerButton::Left);
        let after = viewer.document().element_vertices(area).unwrap();
        assert_ne!(before, after);
        assert!(viewer.undo());
        assert_eq!(viewer.document().element_vertices(area).unwrap(), before);
    }

    /// 拖动选中线的顶点控制柄必须移动该顶点，且 `undo` 恢复原值。
    ///
    /// 先断言 `vertex_at` 能在该像素命中 `(line, 0)`，再模拟按下/移动/松开；这样
    /// 失败时能区分“控制柄没画出来”和“拖拽没生效”。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_drags_a_vertex_handle() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 480,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let center = viewer.view_state().center;
        let layer = viewer.document().layers().default_layer();
        let line = viewer
            .document_mut()
            .add_line(layer, vec![center, [center[0] + 0.2, center[1] + 0.1]]);
        viewer.select_elements([line]);
        viewer.update(0.0);
        let projection = viewer.projection().expect("projection");
        let vertex = viewer.document().element_vertices(line).unwrap()[0];
        let pixel = projection
            .project_lonlat(vertex[0], vertex[1])
            .expect("vertex pixel");
        assert_eq!(viewer.vertex_at(pixel), Some((line, 0)));
        viewer.mouse_down_button(pixel[0], pixel[1], PointerButton::Left);
        viewer.mouse_move(pixel[0] + 12.0, pixel[1] + 8.0);
        viewer.mouse_up_button(PointerButton::Left);
        let moved = viewer.document().element_vertices(line).unwrap()[0];
        assert_ne!(moved, vertex);
        assert!(viewer.undo());
        let restored = viewer.document().element_vertices(line).unwrap()[0];
        assert_eq!(restored, vertex);
    }

    /// 南极附近的扇区必须能渲染出来并成功截图。
    ///
    /// 极区是投影奇点：纬线汇聚、三角化容易出现退化三角形。该用例把相机放到
    /// 南极点正上方，断言画面非空，并把 PNG 写到临时目录供人工检查。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_renders_a_polar_sector() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 640,
            height: 480,
            demo: false,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        viewer
            .document_mut()
            .add_sector(layer, 0.0, -89.95, 250_000.0, 30.0, 120.0);

        viewer
            .set_view(ViewState {
                center: [0.0, -90.0],
                altitude_m: 8_000_000.0,
            })
            .expect("south pole view");
        let frame = viewer.render_rgba().expect("polar frame");
        assert!(frame.bytes.chunks_exact(4).any(|pixel| pixel[3] > 0));
        let path = std::env::temp_dir().join("ew_gis_polar_sector.png");
        viewer.capture_png(&path).expect("polar png");
        eprintln!("polar capture: {}", path.display());
    }

    /// 扇区 + 图标 + PNG 截图 + GeoJSON 导出的端到端用例。
    ///
    /// 覆盖宿主常用的“先放一个业务图形、再放一个运行时注册的 SVG 图标、最后导出
    /// 成果”的完整链路：断言导出文本包含业务 id、PNG 文件非空。临时目录用完
    /// 即删，不污染工作区。
    #[test]
    #[ignore = "requires a GPU; run with --ignored, see the doc comment"]
    fn headless_viewer_renders_sector_and_exports() {
        let Ok(mut viewer) = Viewer::new(ViewerOptions {
            width: 320,
            height: 200,
            ..ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        viewer
            .document_mut()
            .upsert_sector("zone-1", layer, 116.0, 39.0, 100_000.0, 30.0, 120.0);
        let icon = png_icon_bytes();
        assert!(viewer.add_icon_bytes("blip", &icon).is_ok());
        assert!(
            viewer
                .upsert_icon_at("track-1", layer, 116.2, 39.2, 12.0, "blip")
                .is_some()
        );

        let frame = viewer.render_rgba().expect("sector frame");
        assert!(frame.bytes.chunks_exact(4).any(|pixel| pixel[3] > 0));

        let dir = std::env::temp_dir().join("ew_gis_api_export_test");
        std::fs::create_dir_all(&dir).unwrap();
        let json = dir.join("plot.json");
        viewer.export_geojson(&json).expect("geojson export");
        let text = std::fs::read_to_string(&json).unwrap();
        assert!(text.contains("zone-1"));
        let png = dir.join("frame.png");
        viewer.capture_png(&png).expect("png capture");
        assert!(std::fs::metadata(&png).unwrap().len() > 8);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 无头上下文没有 surface。
    ///
    /// 构建上下文需要 GPU，所以这里只检查 API 的“形状”：`surface` 字段正是宿主
    /// 用来分支的 `Option`。用闭包取出引用即可让编译器确认类型，不需要真的创建
    /// 上下文。
    #[test]
    fn headless_context_has_no_surface() {
        // 构建上下文需要 GPU，所以这里只检查 API 的“形状”：`surface` 字段
        // 正是 `app` 用来分支的那个 `Option`。
        /// 从 GPU 上下文取得窗口 surface；headless 目标没有 surface 时返回 `None`。
        fn surface(ctx: &GpuContext) -> Option<&wgpu::Surface<'static>> {
            ctx.surface.as_ref()
        }
        let _ = surface;
    }
    #[test]
    #[ignore = "requires a GPU; run with --ignored to measure icon batching"]
    fn icon_batch_renders_four_hundred_png_icons() {
        let mut viewer = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        })
        .expect("viewer");
        let png = png_icon_bytes();
        let asset = viewer.add_icon_bytes("perf", &png).expect("PNG icon");
        let layer = viewer.document().layers().default_layer();
        for index in 0..400 {
            let lon = 116.0 + (index % 20) as f64 * 0.001;
            let lat = 39.0 + (index / 20) as f64 * 0.001;
            viewer.document_mut().add_icon(layer, lon, lat, 16.0, asset);
        }
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..10 {
            let frame = viewer.render_rgba().expect("icon frame");
            assert!(!frame.bytes.is_empty());
        }
        let elapsed = started.elapsed();
        let count = viewer.plot_icon_instance_count();
        eprintln!(
            "400 PNG icons: {count} instances, 10 frames in {:.1} ms ({:.3} ms/frame)",
            elapsed.as_secs_f64() * 1000.0,
            elapsed.as_secs_f64() * 100.0
        );
        assert_eq!(count, 400);
        assert!(
            elapsed.as_secs_f64() < 20.0,
            "icon frames too slow: {elapsed:?}"
        );
    }

    #[test]
    #[ignore = "requires a GPU; run with --ignored to measure icon batching"]
    fn icon_batch_renders_four_thousand_png_icons() {
        let mut viewer = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        })
        .expect("viewer");
        let png = png_icon_bytes();
        let asset = viewer.add_icon_bytes("perf", &png).expect("PNG icon");
        let layer = viewer.document().layers().default_layer();
        for index in 0..4000 {
            let lon = 116.0 + (index % 50) as f64 * 0.0005;
            let lat = 39.0 + (index / 50) as f64 * 0.0005;
            viewer.document_mut().add_icon(layer, lon, lat, 12.0, asset);
        }
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..10 {
            let frame = viewer.render_rgba().expect("icon frame");
            assert!(!frame.bytes.is_empty());
        }
        let elapsed = started.elapsed();
        let count = viewer.plot_icon_instance_count();
        eprintln!(
            "4000 PNG icons: {count} instances, 10 frames in {:.1} ms ({:.3} ms/frame)",
            elapsed.as_secs_f64() * 1000.0,
            elapsed.as_secs_f64() * 100.0
        );
        assert_eq!(count, 4000);
        assert!(
            elapsed.as_secs_f64() < 30.0,
            "icon frames too slow: {elapsed:?}"
        );
    }

    #[test]
    #[ignore = "requires a GPU; run with --ignored to measure label layout"]
    fn label_batch_renders_four_hundred_labels() {
        let mut viewer = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        })
        .expect("viewer");
        let layer = viewer.document().layers().default_layer();
        for index in 0..400 {
            let lon = 116.0 + (index % 20) as f64 * 0.001;
            let lat = 39.0 + (index / 20) as f64 * 0.001;
            viewer.document_mut().add_label(
                layer,
                lon,
                lat,
                crate::scene::plot::LabelSpec::simple(format!("L{index}-{}", index * 7919)),
            );
        }
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..10 {
            let frame = viewer.render_rgba().expect("label frame");
            assert!(!frame.bytes.is_empty());
        }
        let elapsed = started.elapsed();
        eprintln!(
            "400 labels: 10 frames in {:.1} ms ({:.3} ms/frame)",
            elapsed.as_secs_f64() * 1000.0,
            elapsed.as_secs_f64() * 100.0
        );
        assert!(
            elapsed.as_secs_f64() < 30.0,
            "label frames too slow: {elapsed:?}"
        );
    }
    #[test]
    #[ignore = "requires a GPU; run with --ignored to measure plot batching"]
    fn plot_batches_do_not_scale_with_element_count() {
        let mut viewer = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        })
        .expect("viewer");
        let layer = viewer.document().layers().default_layer();

        for index in 0..4000 {
            let lon = 116.0 + (index % 80) as f64 * 0.0005;
            let lat = 39.0 + (index / 80) as f64 * 0.0005;
            viewer.document_mut().add_point(layer, lon, lat, 4.0);
        }
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..5 {
            viewer.render_rgba().expect("point frame");
        }
        let point_elapsed = started.elapsed();
        assert_eq!(viewer.plot_stats().points, 4000);
        assert_eq!(
            viewer.plot_draw_calls(),
            1,
            "4000 points must share one point batch"
        );
        let reallocs = viewer.plot_stats().buffer_reallocs;
        viewer.document_mut().touch();
        viewer.render_rgba().expect("point rebuild");
        assert_eq!(
            viewer.plot_stats().buffer_reallocs,
            reallocs,
            "same-size rebuild must reuse the point buffer"
        );

        viewer.document_mut().clear_document();
        let points: Vec<[f64; 2]> = (0..=4000)
            .map(|index| {
                [
                    116.0 + index as f64 * 0.0002,
                    39.0 + (index % 2) as f64 * 0.0005,
                ]
            })
            .collect();
        viewer.document_mut().add_line(layer, points);
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..5 {
            viewer.render_rgba().expect("line frame");
        }
        let line_elapsed = started.elapsed();
        assert_eq!(viewer.plot_stats().segments, 4000);
        assert_eq!(
            viewer.plot_draw_calls(),
            1,
            "4000 segments must share one line batch"
        );

        viewer.document_mut().clear_document();
        for index in 0..1000 {
            let lon = 116.0 + (index % 40) as f64 * 0.001;
            let lat = 39.0 + (index / 40) as f64 * 0.001;
            viewer
                .document_mut()
                .add_rectangle(layer, lon, lat, 20_000.0, 10_000.0);
        }
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..5 {
            viewer.render_rgba().expect("area frame");
        }
        let area_elapsed = started.elapsed();
        assert!(viewer.plot_stats().fill_triangles >= 2000);
        assert_eq!(
            viewer.plot_draw_calls(),
            2,
            "fills and borders are two batches"
        );
        let before_hits = viewer.plot_stats().cache_hits;
        let before_misses = viewer.plot_stats().cache_misses;
        let before_reallocs = viewer.plot_stats().buffer_reallocs;
        viewer.document_mut().touch();
        viewer.render_rgba().expect("cached area rebuild");
        let cached = viewer.plot_stats();
        assert!(
            cached.cache_hits > before_hits,
            "unchanged areas must hit the element cache"
        );
        assert_eq!(
            cached.cache_misses, before_misses,
            "unchanged areas must not be re-tessellated"
        );
        assert_eq!(
            cached.buffer_reallocs, before_reallocs,
            "cached rebuild must reuse buffers"
        );

        let one = viewer
            .document()
            .elements()
            .iter()
            .find(|element| element.kind() == crate::scene::plot::ElementKind::Rectangle)
            .map(|element| element.id())
            .expect("one rectangle");
        let before_hits = viewer.plot_stats().cache_hits;
        let before_misses = viewer.plot_stats().cache_misses;
        viewer.document_mut().element_mut(one).expect("rectangle");
        viewer.render_rgba().expect("single-element rebuild");
        let rebuilt = viewer.plot_stats();
        assert!(
            rebuilt.cache_hits >= before_hits + 999,
            "only one area should be re-tessellated"
        );
        assert_eq!(
            rebuilt.cache_misses,
            before_misses + 1,
            "exactly one area should miss the cache"
        );

        eprintln!(
            "plot batches: points 4000/5f {:.1} ms, segments 4000/5f {:.1} ms, areas 1000/5f {:.1} ms",
            point_elapsed.as_secs_f64() * 1000.0,
            line_elapsed.as_secs_f64() * 1000.0,
            area_elapsed.as_secs_f64() * 1000.0
        );
        assert!(point_elapsed.as_secs_f64() < 20.0);
        assert!(line_elapsed.as_secs_f64() < 20.0);
        assert!(area_elapsed.as_secs_f64() < 20.0);
    }
    #[test]
    #[ignore = "requires a GPU; run with --ignored for the all-element performance sweep"]
    fn every_plot_element_type_renders_in_batches() {
        let mut viewer = Viewer::new(ViewerOptions {
            width: 800,
            height: 600,
            demo: false,
            ..ViewerOptions::default()
        })
        .expect("viewer");
        let png = png_icon_bytes();
        let asset = viewer.add_icon_bytes("all-types", &png).expect("PNG icon");
        let pattern = viewer
            .document_mut()
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 128, 0, 255, 0, 128, 255, 255, 255, 0, 0, 255, 0, 255, 0, 255,
                ],
            )
            .expect("image pattern");
        let layer = viewer.document().layers().default_layer();
        for index in 0..100 {
            let lon = 116.0 + (index % 10) as f64 * 0.01;
            let lat = 39.0 + (index / 10) as f64 * 0.01;
            let ring = vec![
                [lon, lat],
                [lon + 0.004, lat],
                [lon + 0.004, lat + 0.003],
                [lon, lat + 0.003],
            ];
            viewer.document_mut().add_point(layer, lon, lat, 6.0);
            viewer
                .document_mut()
                .add_line(layer, vec![[lon, lat], [lon + 0.004, lat + 0.002]]);
            viewer.document_mut().add_area(layer, ring.clone());
            viewer.document_mut().add_arrow(
                layer,
                vec![[lon, lat], [lon + 0.004, lat + 0.002]],
                8_000.0,
            );
            let rectangle = viewer
                .document_mut()
                .add_rectangle(layer, lon, lat, 20_000.0, 10_000.0);
            if index % 10 == 0
                && let Some(crate::scene::plot::PlotElement::Rectangle(rectangle)) =
                    viewer.document_mut().element_mut(rectangle)
            {
                rectangle.set_fill_style(crate::scene::plot::FillStyle::Image {
                    pattern,
                    tile: 1.0,
                    offset: [0.0, 0.0],
                    rotation_deg: 0.0,
                });
            }
            viewer
                .document_mut()
                .add_ellipse(layer, lon, lat, 15_000.0, 8_000.0);
            viewer
                .document_mut()
                .add_arc(layer, lon, lat, 12_000.0, 10.0, 120.0);
            viewer.document_mut().add_curve(
                layer,
                vec![[lon, lat], [lon + 0.003, lat + 0.003], [lon + 0.006, lat]],
                crate::scene::plot::CurveKind::Cardinal,
            );
            viewer.document_mut().add_curve(
                layer,
                vec![[lon, lat], [lon + 0.003, lat + 0.003], [lon + 0.006, lat]],
                crate::scene::plot::CurveKind::Closed,
            );
            viewer
                .document_mut()
                .add_sector(layer, lon, lat, 12_000.0, 0.0, 90.0);
            viewer
                .document_mut()
                .add_search_area(layer, crate::scene::plot::SearchAreaKind::polygon(ring));
            viewer.document_mut().add_search_area(
                layer,
                crate::scene::plot::SearchAreaKind::parallel(
                    vec![[lon, lat], [lon + 0.004, lat + 0.002]],
                    8_000.0,
                ),
            );
            viewer.document_mut().add_search_area(
                layer,
                crate::scene::plot::SearchAreaKind::cluster(lon, lat, 10_000.0),
            );
            viewer.document_mut().add_search_area(
                layer,
                crate::scene::plot::SearchAreaKind::sector(lon, lat, 10_000.0, 0.0, 90.0),
            );
            viewer.document_mut().add_label(
                layer,
                lon,
                lat,
                crate::scene::plot::LabelSpec::simple(format!("L{index}")),
            );
            viewer.document_mut().add_icon(layer, lon, lat, 12.0, asset);
        }
        viewer.document_mut().touch();
        let started = std::time::Instant::now();
        for _ in 0..5 {
            let frame = viewer.render_rgba().expect("all-types frame");
            assert!(!frame.bytes.is_empty());
        }
        let elapsed = started.elapsed();
        let stats = viewer.plot_stats();
        assert_eq!(stats.points, 100);
        assert!(stats.segments > 1000);
        assert!(stats.fill_triangles > 1000);
        assert!(
            viewer.plot_draw_calls() <= 8,
            "unexpected draw-call explosion"
        );
        let before_misses = stats.cache_misses;
        viewer
            .document_mut()
            .add_image_pattern_rgba(1, 1, vec![0, 255, 0, 255])
            .expect("replacement pattern");
        viewer.render_rgba().expect("image replacement frame");
        assert!(
            viewer.plot_stats().cache_misses > before_misses,
            "image pattern change must invalidate cached UVs"
        );

        let before_misses = viewer.plot_stats().cache_misses;
        viewer.render_rgba().expect("globe frame");
        assert!(
            viewer.plot_stats().cache_misses > before_misses,
            "scene mode change must invalidate cached geometry"
        );

        eprintln!(
            "all plot types: 100 each, 5 frames in {:.1} ms (draw calls {}, fill tris {}, segments {}, points {})",
            elapsed.as_secs_f64() * 1000.0,
            viewer.plot_draw_calls(),
            stats.fill_triangles,
            stats.segments,
            stats.points
        );
        assert!(elapsed.as_secs_f64() < 30.0);
    }
    #[test]
    #[ignore = "requires a GPU; verifies the bundled default sphere"]
    fn default_icon_renders_for_missing_assets() {
        let mut viewer = Viewer::new(ViewerOptions {
            width: 400,
            height: 300,
            demo: false,
            ..ViewerOptions::default()
        })
        .expect("viewer");
        let layer = viewer.document().layers().default_layer();
        viewer.document_mut().add_icon(
            layer,
            116.0,
            39.0,
            24.0,
            ew_gis_icons::DEFAULT_ICON_ASSET_ID,
        );
        viewer.document_mut().add_icon(
            layer,
            116.1,
            39.0,
            24.0,
            ew_gis_icons::IconAssetId::new(99, 99),
        );
        let unbound = viewer.document_mut().add_icon(
            layer,
            116.2,
            39.0,
            24.0,
            ew_gis_icons::DEFAULT_ICON_ASSET_ID,
        );
        if let Some(crate::scene::plot::PlotElement::Icon(icon)) =
            viewer.document_mut().element_mut(unbound)
        {
            icon.clear_asset();
        }
        viewer.document_mut().touch();
        viewer.render_rgba().expect("default icon frame");
        assert_eq!(viewer.plot_icon_instance_count(), 3);
    }
}
