//! winit 0.30 应用宿主：帧循环、输入路由、HUD，以及截图/基准测试的退出策略。
//!
//! 场景、相机、渲染器与输入状态都属于库中的 [`Viewer`]；本模块只是包在它外面的
//! 一扇窗口。所有场景更新和渲染都经过 viewer，所以嵌入式 Zed GPUI 窗口（使用同一
//! 个 viewer，但没有 surface）不会和这个宿主产生行为分叉。
//!
//! 生命周期：
//!
//! 1. [`Config::from_args_and_env`] 解析命令行与环境变量，得到不可变的配置；
//! 2. `winit` 触发 `resumed` → [`App::initialize`] 创建窗口、GPU 上下文与
//!    viewer（此前的 `window_event` 一律被忽略，因为还没有 viewer 可以转发）；
//! 3. 每个 `RedrawRequested` 调用 [`App::draw_frame`]：脚本输入 → `viewer.update`
//!    → 渲染上屏 → 截图判定 → HUD/日志 → 请求下一帧；
//! 4. 退出条件（帧数用尽、截图完成、Esc、关闭窗口）统一走 `log_summary` 打出
//!    性能汇总后再 `exit`，保证基准输出总是完整的一行。
//!
//! 该模块刻意不实现业务逻辑：拾取、拖拽、相机求解都在 viewer 里，宿主只负责
//! 把窗口事件翻译成 viewer 调用，并把结果翻译成标题栏、日志和截图。
//!
//! # 帧循环状态机
//!
//! ```text
//! resumed ──► initialize ──► request_redraw
//!                              │
//!                              ▼
//!                       RedrawRequested ──► draw_frame
//!                                              │
//!         ┌────────────────────────────────────┘
//!         ▼
//!  toggle_at / run_plot_script / viewer.update
//!         ▼
//!  get_current_texture ──失败──► 本帧放弃（下一帧重试）
//!         ▼
//!  render_to_view ──► pre_present_notify ──► present
//!         ▼
//!  screenshot 门控 ──► exit 条件 ──► HUD/日志 ──► request_redraw
//! ```
//!
//! # 输入路由
//!
//! | 输入 | 宿主处理 | viewer 调用 |
//! | ---- | -------- | ----------- |
//! | 左键按下/移动/松开 | 缓存光标，转发按键 | 拾取/拖拽/框选/平移/环绕 |
//! | 中键拖拽 | 同上 | 改变视点高度 |
//! | 右键 | 转发（保留） | 目前不移动相机 |
//! | 滚轮 | 线/像素增量 → 格 | 锚定光标的缓动缩放 |
//! | Tab/1/2/Delete/Ctrl+Z/Esc | 物理键位映射 | 模式、删除、撤销、清选择 |
//!
//! 输入事件只“触发”，不直接渲染：每个分支末尾都 `request_redraw`，真正的一帧
//! 仍然从 `draw_frame` 开始，保证一次绘制只看到一致的场景状态。
//!
//! # 截图时序
//!
//! 截图不是“收到请求就截”，而是等到三个条件同时满足：帧数达到下限（
//! `--frames`，默认 3）、可见精确瓦片就绪（MVT 启用时还包括矢量瓦片稳定）、
//! 或者已启动满 12 秒（兜底）。这样 PNG 里是稳定画面而不是 layer-0 兜底图，
//! 同时坏掉的瓦片源也不会让进程永远不退出。
//!
//! # 为什么宿主不持有渲染器
//!
//! 渲染器、图集、相机都归 [`Viewer`] 所有，宿主只持有一个 `Option<Viewer>`。
//! 这样嵌入式宿主（无窗口、无 surface）复用完全相同的代码路径，行为不会因为
//! “是不是独立程序”而分叉；本模块新增的能力必须先能在 viewer 上表达。
//!
//! # 边界条件与已知限制
//!
//! * **HiDPI**：所有输入坐标与脚本坐标都是物理像素。`ScaleFactorChanged` 后
//!   重新读取 `inner_size`，因此缩放变化不会让拾取偏移；但脚本里写死的像素值
//!   在 150%/200% 缩放下指向的位置会变，验收应优先用 `--click-plot`。
//! * **最小化**：`Resized(0,0)` 被忽略，`Occluded`/`Timeout` 只是跳过本帧，
//!   都不会推进截图或退出判定，所以最小化不会意外结束运行。
//! * **surface 丢失**：`Outdated`/`Lost` 会重建 surface 并放弃当前帧；下一帧
//!   重新取纹理，不需要重启。
//! * **鼠标事件缺位置**：`MouseInput` 不带坐标，按下时读宿主缓存；缓存为空
//!   （窗口刚获得焦点就按下）则该次按下被丢弃。
//! * **键盘自动重复**：`repeat == true` 的事件被忽略，避免按住键造成多次状态
//!   切换；代价是不支持“按住连续缩放”这类交互（滚轮负责连续缩放）。
//! * **IME/输入法**：本宿主不接收文本输入，因此不处理 `Ime` 事件。
//! * **截图的阻塞性**：离屏回读会等待 GPU 完成，截图那一帧的耗时不计入 FPS
//!   统计（截图后立即退出），但会体现在总耗时里。
//! * **多窗口**：`window_event` 只处理自己窗口的 id，其它窗口的事件被丢弃；
//!   当前宿主只创建一个窗口。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::render::Renderer;
use crate::scene::SceneMode;
use crate::scene::icons::ICON_COUNT;
use crate::scene::mvt_layer;
use crate::scene::pick::{self, ScreenProjection};
use crate::screenshot;
use crate::tiles::provider::{ImageryOptions, ImageryTag, TileSource};
use crate::viewer::{PointerButton, Viewer, ViewerKey, ViewerOptions};

/// 窗口标题前缀。HUD 每 500 ms 用 `"{前缀} | ..."` 重写整个标题，因此所有状态
/// 展示都从同一处前缀开始，避免不同代码路径写出互相矛盾的标题。
const TITLE_PREFIX: &str = "EW GIS";

/// 独立宿主的运行配置：命令行参数、环境变量与内置默认值的合并结果。
///
/// 构造后就不会再被修改（`App` 只读），所以一次运行的行为完全由它决定，
/// 便于把验收命令原样复现。字段分四类：
///
/// * 窗口/帧数/场景模式：决定开窗尺寸、渲染帧数与初始 2D/3D；
/// * 影像与瓦片提供方：在线/离线/程序化、代理、MVT、图标资源；
/// * 脚本化验收动作：在固定帧上模拟输入，走的是真实事件处理路径；
/// * 导出：截图路径。
///
/// 绝大多数脚本化字段的语义都是“在第 [`Config::plot_at`] 帧执行”，偏离该约定
/// 的字段会单独说明。
#[derive(Clone, Debug)]
pub struct Config {
    /// 请求的窗口宽度（物理像素），会被抬到至少 320。
    pub width: u32,
    /// 请求的窗口高度（物理像素），会被抬到至少 240。
    pub height: u32,
    /// 渲染多少帧后自动退出；0 表示一直运行到窗口关闭。
    pub frames: u64,
    /// 初始场景模式（2D 平面或 3D 地球），Tab 可在运行时切换。
    pub mode: SceneMode,
    /// 非 `None` 时在满足就绪条件后离屏渲染一帧 PNG 到该路径。
    pub screenshot: Option<PathBuf>,
    /// 瓦片来源的网络策略；`None` 表示由提供方配置自行决定（默认为 auto）。
    pub tile_source: Option<TileSource>,
    /// 影像提供方覆盖项，来自命令行。环境变量的值先由
    /// `ProviderConfig::from_env` 应用；这里的值优先级更高。
    pub imagery: ImageryOptions,
    /// 瓦片抓取用的 HTTP 代理（`--proxy`）；`None` 保留
    /// `ProviderConfig::from_env` 探测到的代理。
    pub proxy: Option<String>,
    /// 启动时导入的 Shapefile（`--shape`，可重复）。
    pub shapefiles: Vec<PathBuf>,
    /// 启动时导入的 GeoJSON 文件（`--geojson`，可重复）。
    pub geojson: Vec<PathBuf>,
    /// 抑制内置演示图形（`--no-demo`）。
    pub no_demo: bool,
    /// 无头验收用：在第 N 帧执行一次等价于 Tab 的模式切换。
    pub toggle_at: u64,
    /// 打印用法并直接退出，不创建窗口。
    pub print_help: bool,
    /// 脚本化按下位置，物理像素（走真实输入路径）。
    pub click_at: Option<[f64; 2]>,
    /// 在指定文档序号的图形投影中心处按下。
    pub click_plot: Option<usize>,
    /// 脚本化绝对松开位置（与按下位置不同即构成拖拽）。
    pub drag_to: Option<[f64; 2]>,
    /// 脚本化松开位置相对按下位置的偏移量。
    pub drag_by: Option<[f64; 2]>,
    /// 脚本化中键高度拖拽，单位像素（正值向下拖动并抬高视点）。它同样经过
    /// 真实的按下/移动/松开处理。
    pub height_drag: Option<f64>,
    /// 按文档序号选中一个图形，然后不用鼠标直接编辑它。
    pub select_plot: Option<usize>,
    /// 把选中集平移指定像素数（文档级编辑，不经过拾取）。
    pub move_plot: Option<[f64; 2]>,
    /// 删除当前选中集。
    pub delete_plot: bool,
    /// 撤销最近一次编辑。
    pub undo_plot: bool,
    /// 只记录在该像素处拾取会命中什么，不改变任何状态。
    pub pick_probe: Option<[f64; 2]>,
    /// 脚本化标绘动作在第几帧执行（默认第 2 帧）。
    pub plot_at: u64,
    /// 脚本化滚轮缩放，单位为滚轮格数（正值放大）。
    pub zoom: i32,
    /// 脚本化滚轮缩放的锚点像素（`--zoom-at X,Y`）。
    pub zoom_at: Option<[f64; 2]>,
    /// 通过缓动交互路径驱动的脚本化滚轮格数（`--wheel LINES`）；与 `zoom`
    /// 不同，它会在若干帧内平滑滑动。
    pub wheel: Option<f32>,
    /// 脚本化滚轮的锚点像素（`--wheel-at X,Y`）。
    pub wheel_at: Option<[f64; 2]>,
    /// 脚本化的初始相机中心，单位为度（经度、纬度）。
    pub center: Option<[f64; 2]>,
    /// 脚本化点击选中某个标绘元素（`--select-at X,Y`）。
    pub select_at: Option<[f64; 2]>,
    /// 脚本化 Shift 框选，单位像素（`--box-select X0,Y0,X1,Y1`）。
    pub box_select: Option<[f32; 4]>,
    /// 脚本化 Shift 拖拽并让选框留在屏幕上（`--box-drag X0,Y0,X1,Y1`），
    /// 供验收截图使用。
    pub box_drag: Option<[f32; 4]>,
    /// 脚本化悬停探测（`--hover-at X,Y`）：把光标移到该处并记录被强调的元素。
    pub hover_at: Option<[f64; 2]>,
    /// MVT 矢量瓦片 URL 模板（`--mvt-url` / `EW_GIS_MVT_URL`）。
    pub mvt_url: Option<String>,
    /// MVT 本地瓦片根目录（`--mvt-dir` / `EW_GIS_MVT_DIR`）。
    pub mvt_dir: Option<PathBuf>,
    /// 常驻/可见 MVT 瓦片数上限（`--mvt-max-tiles`）。
    pub mvt_max_tiles: usize,
    /// 图标资源（`--icon NAME=PATH`，可重复），按加载顺序排列。
    pub icons: Vec<(String, String)>,
    /// 按文件名主干加载 `.png`/`.svg` 图标的目录（`--icon-dir`）。
    pub icon_dir: Option<String>,
}

/// 内置默认配置：1600x900、2D、不限制帧数、在线瓦片、演示图形开启。
///
/// 这些值刻意与 `--help` 中写的一致；脚本化动作默认全部关闭，`plot_at` 取 2，
/// 因为第 1 帧还没有可用的相机投影/瓦片，太早执行拾取只能拿到空结果。
impl Default for Config {
    /// 逐字段构造默认值；`mvt_max_tiles` 跟随 `mvt_layer` 的常量，避免两处
    /// 默认值漂移。
    fn default() -> Self {
        Self {
            width: 1600,
            height: 900,
            frames: 0,
            mode: SceneMode::Plane,
            screenshot: None,
            tile_source: None,
            imagery: ImageryOptions::default(),
            proxy: None,
            shapefiles: Vec::new(),
            geojson: Vec::new(),
            no_demo: false,
            toggle_at: 0,
            print_help: false,
            click_at: None,
            click_plot: None,
            drag_to: None,
            drag_by: None,
            height_drag: None,
            select_plot: None,
            move_plot: None,
            delete_plot: false,
            undo_plot: false,
            pick_probe: None,
            plot_at: 2,
            zoom: 0,
            zoom_at: None,
            wheel: None,
            wheel_at: None,
            center: None,
            select_at: None,
            box_select: None,
            box_drag: None,
            hover_at: None,
            mvt_url: None,
            mvt_dir: None,
            mvt_max_tiles: mvt_layer::DEFAULT_MAX_TILES,
            icons: Vec::new(),
            icon_dir: None,
        }
    }
}

/// 配置的派生查询：脚本化动作是否会驱动指针手势。
///
/// # 解析器不变量
///
/// 命令行解析全部手写（不引入 clap），因为验收要能容忍未知参数、要支持
/// `--flag=value` 与 `--flag value` 两种拼写、还要让“取值解析失败”退化成
/// “保持默认”而不是退出。三条不变量：
///
/// 1. `index` 永远指向“当前正在看的实参”，取值型分支自己把它 +1；
/// 2. 任何分支结束时循环体统一 `index += 1`，所以不会死循环；
/// 3. 解析失败不改变已确认的字段，也不 panic；
///
/// 环境变量再在解析结束后补齐“命令行没提到”的字段（截图/模式/帧数除外，
/// 见 `from_args_and_env` 的说明）。
impl Config {
    /// 是否配置了指针手势（需要若干帧才能完成）。
    ///
    /// 只有“按下—移动—松开”这一整串动作算手势；文档级编辑（选中、移动、删除、
    /// 撤销）不需要额外帧，因此不在这里。`from_args_and_env` 用它来决定是否把
    /// 帧数下限抬高，避免截图在拖拽中途触发。
    fn scripted_gesture(&self) -> bool {
        self.click_at.is_some() || self.click_plot.is_some()
    }

    /// 是否配置了任何脚本化标绘动作。
    ///
    /// `run_plot_script` 每帧都会调用，这个判断是它的快速出口：默认运行（无脚本）
    /// 时不会进入任何分支，避免无谓的投影计算与日志。
    fn scripted_plot(&self) -> bool {
        self.scripted_gesture()
            || self.height_drag.is_some()
            || self.select_plot.is_some()
            || self.move_plot.is_some()
            || self.delete_plot
            || self.undo_plot
            || self.pick_probe.is_some()
            || self.wheel.is_some()
            || self.select_at.is_some()
            || self.box_select.is_some()
            || self.box_drag.is_some()
            || self.hover_at.is_some()
    }

    /// 解析命令行参数与环境变量，返回最终配置。
    ///
    /// 合并顺序（后者覆盖前者）：
    ///
    /// 1. [`Config::default`]；
    /// 2. 命令行参数，同时支持 `--flag value` 与 `--flag=value` 两种拼写；
    /// 3. 环境变量，只有命令行没有给出的字段才会被环境变量填充（截图/模式/帧数
    ///    例外：它们总是被环境变量覆盖，因为这是历史上验收脚本依赖的行为）；
    /// 4. 一致性修正：最小窗口尺寸、MVT 上限钳制、截图的帧数下限、手势所需的
    ///    额外帧。
    ///
    /// 未知参数不会报错，只记录一条 warn 并忽略——这样新增参数不会让旧的验收
    /// 脚本直接失败。MVT 的 CLI 值单独暂存，因为环境变量里的更小值不应覆盖用户
    /// 显式给出的 `--mvt-max-tiles`。
    pub fn from_args_and_env() -> Self {
        let mut config = Self::default();
        // `skip(1)` 跳过可执行文件名；`index` 由调用者推进，让“取值型”参数能
        // 吞掉下一个实参，而布尔开关只消耗自身。
        let args: Vec<String> = std::env::args().skip(1).collect();
        // MVT 上限的 CLI 值，独立暂存，这样更小的 `EW_GIS_MVT_MAX_TILES`
        // 无法覆盖显式的 `--mvt-max-tiles`。
        let mut mvt_max_tiles: Option<usize> = None;
        let mut index = 0;
        while index < args.len() {
            let arg = &args[index];
            let next = || args.get(index + 1).map(String::as_str);
            // 每个 `--flag` 分支都先看下一个 token；`--flag=value` 分支用固定
            // 长度跳过前缀。取值失败时保持原值，不产生错误。
            match arg.as_str() {
                // `--help` / `-h`：只置位帮助标志，真正的打印在 `run` 里完成，
                // 因此这里不会创建窗口或 GPU 设备。
                "--help" | "-h" => config.print_help = true,
                // `--mode 2d|3d`：初始场景模式。无法识别的值只记日志并保留
                // 当前值（默认 2D），不会让启动失败。
                "--mode" => {
                    if let Some(value) = next() {
                        config.mode = parse_mode(value).unwrap_or(config.mode);
                        index += 1;
                    }
                }
                value if value.starts_with("--mode=") => {
                    config.mode = parse_mode(&value[7..]).unwrap_or(config.mode);
                }
                // `--frames N`：渲染 N 帧后退出；0（默认）表示一直运行到关窗。
                // 解析失败时不消耗下标，下一个 token 会被当作独立参数处理。
                "--frames" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.frames = value;
                        index += 1;
                    }
                }
                value if value.starts_with("--frames=") => {
                    if let Ok(frames) = value[9..].parse() {
                        config.frames = frames;
                    }
                }
                // `--screenshot PATH`：满足“帧数下限 + 瓦片就绪”后写一张 PNG，
                // 写完即退出（见 `draw_frame` 的截图门控）。
                "--screenshot" => {
                    if let Some(value) = next() {
                        config.screenshot = Some(PathBuf::from(value));
                        index += 1;
                    }
                }
                value if value.starts_with("--screenshot=") => {
                    config.screenshot = Some(PathBuf::from(&value[13..]));
                }
                // 窗口尺寸三种写法：`--width/--height` 分别给（任一可省略），
                // `--size WxH` 一次给全。最终都会被抬到最小窗口尺寸。
                "--width" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.width = value;
                        index += 1;
                    }
                }
                "--height" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.height = value;
                        index += 1;
                    }
                }
                "--size" => {
                    if let Some(value) = next() {
                        if let Some((width, height)) = parse_size(value) {
                            config.width = width;
                            config.height = height;
                        }
                        index += 1;
                    }
                }
                // `--online` / `--offline` / `--procedural`：四个来源开关
                // 后写覆盖先写，因此命令行里最后一个生效。
                "--online" => config.tile_source = Some(TileSource::Online),
                "--offline" => config.tile_source = Some(TileSource::Offline),
                "--procedural" => config.tile_source = Some(TileSource::Procedural),
                // `--source NAME`：按名字选来源（auto|online|offline|
                // procedural），语义上覆盖上面三个开关。
                "--source" => {
                    if let Some(value) = next().and_then(TileSource::parse) {
                        config.tile_source = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--source=") => {
                    config.tile_source = TileSource::parse(&value[9..]);
                }
                // `--proxy URL`：瓦片抓取的 HTTP 代理，覆盖环境变量/系统代理
                // 的探测结果；`--` 形式允许直接写 `http://host:port`。
                "--proxy" => {
                    if let Some(value) = next() {
                        config.proxy = Some(value.to_string());
                        index += 1;
                    }
                }
                value if value.starts_with("--proxy=") => {
                    config.proxy = Some(value[8..].to_string());
                }
                // `--toggle-at N`：第 N 帧模拟一次 Tab。用于在同一个进程里验证
                // 2D→3D 切换后仍能正常渲染与截图。
                "--toggle-at" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.toggle_at = value;
                        index += 1;
                    }
                }
                value if value.starts_with("--toggle-at=") => {
                    if let Ok(frame) = value[12..].parse() {
                        config.toggle_at = frame;
                    }
                }
                // 指针手势三件套：`--click-at` 指定按下点，松开点由
                // `--drag-to`（绝对）或 `--drag-by`（相对）给出；只给按下点
                // 就是一次点击。三者都走真实的按下/移动/松开处理。
                "--click-at" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.click_at = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--click-at=") => {
                    config.click_at = parse_point(&value[11..]);
                }
                // `--drag-to DX,DY`：绝对松开点，适合“从某处拖到屏幕另一处”。
                // `--drag-by DX,DY`：相对按下点的偏移，适合与 `--click-plot`
                // 组合（图形移动后偏移量仍然有效）。两者都给时以 `--drag-to`
                // 为准（见 `script_release_pixel`）。
                "--drag-to" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.drag_to = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--drag-to=") => {
                    config.drag_to = parse_point(&value[10..]);
                }
                "--drag-by" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.drag_by = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--drag-by=") => {
                    config.drag_by = parse_point(&value[10..]);
                }
                // `--height-drag DY`：从中点按中键竖直拖动 DY 像素（正值表示
                // 向下拖，两种模式下都抬高视点）。与左键手势互不影响。
                "--height-drag" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.height_drag = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--height-drag=") => {
                    config.height_drag = value[14..].parse().ok();
                }
                // `--click-plot N`：在第 N 个图形的投影中心按下。比硬编码像素
                // 稳，地图一动坐标就跟着变；序号越界时该帧不按下。
                "--click-plot" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.click_plot = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--click-plot=") => {
                    config.click_plot = value[13..].parse().ok();
                }
                // 文档级编辑组：`--select-plot N` 按序号选中（点/线/面/扇区
                // 的扁平顺序），`--move-plot DX,DY` 平移选中集，`--delete-plot`
                // 删除，`--undo-plot` 撤销。它们不需要鼠标，因而也不需要额外帧。
                "--select-plot" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.select_plot = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--select-plot=") => {
                    config.select_plot = value[14..].parse().ok();
                }
                // `--move-plot DX,DY`：把当前选中集按屏幕像素平移。实现上先反
                // 投影出锚点再求经纬度增量，因此结果与鼠标拖拽完全一致。
                "--move-plot" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.move_plot = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--move-plot=") => {
                    config.move_plot = parse_point(&value[12..]);
                }
                // `--delete-plot` / `--undo-plot`：布尔开关，执行顺序固定为
                // “先删除后撤销”（见 `run_plot_script`）。
                "--delete-plot" => config.delete_plot = true,
                "--undo-plot" => config.undo_plot = true,
                // `--pick-probe X,Y`：只读探针，记录命中结果但不改变选择与
                // 撤销历史，因此可以在一次运行里探测多个坐标。
                "--pick-probe" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.pick_probe = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--pick-probe=") => {
                    config.pick_probe = parse_point(&value[13..]);
                }
                // `--plot-at N`：上面所有标绘脚本动作的执行帧号（默认 2）。
                // 第 1 帧的相机/瓦片尚未稳定，太早拾取只能拿到空结果。
                "--plot-at" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.plot_at = value;
                        index += 1;
                    }
                }
                value if value.starts_with("--plot-at=") => {
                    if let Ok(frame) = value[10..].parse() {
                        config.plot_at = frame;
                    }
                }
                // `--zoom N`：在首帧之前直接应用 N 格滚轮缩放（正值放大），
                // 是“一次性”缩放；`--zoom-at` 指定锚点像素（默认视口中心）。
                "--zoom" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.zoom = value;
                        index += 1;
                    }
                }
                value if value.starts_with("--zoom=") => {
                    if let Ok(zoom) = value[7..].parse() {
                        config.zoom = zoom;
                    }
                }
                // `--zoom-at` / `--wheel-at` / `--hover-at` / `--box-drag` 都是
                // 上面某个动作的锚点或变体，解析规则一致（`X,Y` 或矩形四元组）。
                "--zoom-at" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.zoom_at = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--zoom-at=") => {
                    config.zoom_at = parse_point(&value[10..]);
                }
                // `--wheel LINES`：逐帧送滚轮，走缓动交互路径（对比 `--zoom`
                // 的一次性设置）；`--wheel-at` 指定锚点。
                "--wheel" => {
                    if let Some(value) = next().and_then(|value| value.parse().ok()) {
                        config.wheel = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--wheel=") => {
                    if let Ok(lines) = value[8..].parse() {
                        config.wheel = Some(lines);
                    }
                }
                "--wheel-at" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.wheel_at = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--wheel-at=") => {
                    config.wheel_at = parse_point(&value[11..]);
                }
                // `--center LON,LAT`：脚本化初始相机中心（度）。只同步方向，
                // 不改视点高度，所以能在不改变缩放的前提下取景接缝或极区。
                "--center" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.center = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--center=") => {
                    config.center = parse_point(&value[9..]);
                }
                // `--select-at X,Y` / `--hover-at X,Y`：在指定像素做点击选择
                // 或悬停探测，用来断言“拾取规则在给定视角下命中什么”。
                "--select-at" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.select_at = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--select-at=") => {
                    config.select_at = parse_point(&value[12..]);
                }
                "--hover-at" => {
                    if let Some(value) = next().and_then(parse_point) {
                        config.hover_at = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--hover-at=") => {
                    config.hover_at = parse_point(&value[11..]);
                }
                // `--box-select X0,Y0,X1,Y1`：矩形框选（内部按四角反投影再取
                // 经纬度包围盒）；`--box-drag` 额外保留选框供截图。
                "--box-select" => {
                    if let Some(value) = next().and_then(parse_rect) {
                        config.box_select = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--box-select=") => {
                    config.box_select = parse_rect(&value[13..]);
                }
                "--box-drag" => {
                    if let Some(value) = next().and_then(parse_rect) {
                        config.box_drag = Some(value);
                        index += 1;
                    }
                }
                value if value.starts_with("--box-drag=") => {
                    config.box_drag = parse_rect(&value[11..]);
                }
                // `--no-demo`：不加内置演示图形，只显示导入数据/叠加层。
                // 用于确认几何确实来自文件而不是 demo。
                "--no-demo" => config.no_demo = true,
                // `--mvt-max-tiles N`：MVT 常驻/可见瓦片上限。先钳到 >=1，最终
                // 合并环境变量时再钳到 1..=256。
                "--mvt-max-tiles" => {
                    if let Some(value) = next().and_then(|value| value.parse::<usize>().ok()) {
                        mvt_max_tiles = Some(value.max(1));
                        index += 1;
                    }
                }
                value if value.starts_with("--mvt-max-tiles=") => {
                    if let Ok(parsed) = value[16..].parse::<usize>() {
                        mvt_max_tiles = Some(parsed.max(1));
                    }
                }
                // 提供方选项由同一个 helper 同时支持 `--flag value` 与
                // `--flag=value` 两种拼写，省掉每个选项两条 match 分支。
                // 依次尝试；`||` 短路的顺序就是文档里的检查顺序。
                //
                // 分组：
                // * `--imagery` 选择提供方种类（xyz/tms/wms/arcgis/single/local）；
                // * `--tile-url` / `--tms-url` / `--arcgis-url` / `--wms-url`
                //   给模板或端点；
                // * `--wms-*` 补充 WMS 的 layers/styles/format/version/crs；
                // * `--single-image` 用一张世界图作为 layer-0；
                // * 其余为导入与叠加层：`--shape`、`--geojson`、`--mvt-*`、
                //   `--icon*`。
                //
                // 这些值都只是“覆盖项”，真正解析与校验在 `Viewer::with_gpu`
                // 里完成，因为环境变量也可能提供同一组字段。
                other => {
                    let handled = parse_imagery_flag(&args, &mut index, &mut config.imagery.kind)
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--tile-url",
                            &mut config.imagery.tile_url,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--tms-url",
                            &mut config.imagery.tms_url,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--arcgis-url",
                            &mut config.imagery.arcgis_url,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--wms-url",
                            &mut config.imagery.wms_url,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--wms-layers",
                            &mut config.imagery.wms_layers,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--wms-styles",
                            &mut config.imagery.wms_styles,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--wms-format",
                            &mut config.imagery.wms_format,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--wms-version",
                            &mut config.imagery.wms_version,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--wms-crs",
                            &mut config.imagery.wms_crs,
                        )
                        || parse_string_flag(
                            &args,
                            &mut index,
                            "--single-image",
                            &mut config.imagery.single_image,
                        )
                        || parse_path_flag(&args, &mut index, "--shape", &mut config.shapefiles)
                        || parse_path_flag(&args, &mut index, "--geojson", &mut config.geojson)
                        || parse_string_flag(&args, &mut index, "--mvt-url", &mut config.mvt_url)
                        || parse_opt_path_flag(&args, &mut index, "--mvt-dir", &mut config.mvt_dir)
                        || parse_icon_flag(&args, &mut index, &mut config.icons)
                        || parse_string_flag(&args, &mut index, "--icon-dir", &mut config.icon_dir);
                    if !handled {
                        log::warn!("ignoring unknown argument {other:?}");
                    }
                }
            }
            index += 1;
        }

        // 这三个环境变量在历史验收脚本里总是覆盖命令行（脚本同时设置两者时以
        // 环境为准），为了保持脚本兼容性保留该顺序；其他字段则相反，CLI 优先。
        if config.icon_dir.is_none() {
            config.icon_dir = std::env::var("EW_GIS_ICON_DIR").ok();
        }
        if let Ok(path) = std::env::var("EW_GIS_SCREENSHOT") {
            if !path.trim().is_empty() {
                config.screenshot = Some(PathBuf::from(path));
            }
        }
        if let Ok(mode) = std::env::var("EW_GIS_MODE") {
            if let Some(mode) = parse_mode(&mode) {
                config.mode = mode;
            }
        }
        if let Ok(frames) = std::env::var("EW_GIS_FRAMES") {
            if let Ok(frames) = frames.parse() {
                config.frames = frames;
            }
        }
        // MVT 图层：命令行优先，其次环境变量，都没有则彻底关闭。
        if config.mvt_url.is_none() {
            config.mvt_url = std::env::var("EW_GIS_MVT_URL")
                .ok()
                .filter(|value| !value.trim().is_empty());
        }
        if config.mvt_dir.is_none() {
            config.mvt_dir = std::env::var("EW_GIS_MVT_DIR")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .map(PathBuf::from);
        }
        // 上限钳制到 1..=256：0 会让叠加层永远没有瓦片，过大的值则会一次性
        // 请求太多瓦片并拖垮验收机的带宽/内存。
        config.mvt_max_tiles = mvt_max_tiles
            .or_else(|| {
                std::env::var("EW_GIS_MVT_MAX_TILES")
                    .ok()
                    .and_then(|value| value.parse::<usize>().ok())
            })
            .unwrap_or(mvt_layer::DEFAULT_MAX_TILES)
            .clamp(1, 256);
        // 只有在命令行/环境变量确实要求时才写 tile_source，这样
        // `EW_GIS_TILE_SOURCE` / `EW_GIS_IMAGERY=local` 选择的来源不会被默认值
        // 覆盖。`auto` 本来就是提供方的默认策略。
        if config.tile_source.is_none() {
            config.tile_source = match std::env::var("EW_GIS_ONLINE").as_deref() {
                Ok("1") | Ok("true") | Ok("yes") => Some(TileSource::Online),
                Ok("0") | Ok("false") | Ok("no") => Some(TileSource::Offline),
                _ => None,
            };
        }
        // 最小窗口尺寸：再小的话 HUD 与地图都会挤在一起，而 wgpu 对 0 尺寸
        // 纹理也会报校验错误。
        config.width = config.width.max(320);
        config.height = config.height.max(240);
        if config.screenshot.is_some() && config.frames == 0 {
            // 验收命令会显式给 `--frames 3`；若没给，仍然要在短暂预热后产出一张
            // 截图，而不是无限运行。
            config.frames = 3;
        }
        if config.scripted_gesture() {
            // 手势需要按下帧、一次中间移动和松开帧，所以帧数下限是
            // `plot_at + 4`；多出的一帧保证松开之后还有一次完整渲染，截图不会
            // 在拖拽中途触发。
            config.frames = config.frames.max(config.plot_at + 4);
        }
        config
    }
}

/// 解析 `--mode` 的取值：`2d|plane|map` → 平面，`3d|globe|earth` → 地球。
///
/// 大小写不敏感并会去掉首尾空白；无法识别时返回 `None`，调用方保持原模式。
fn parse_mode(value: &str) -> Option<SceneMode> {
    match value.trim().to_ascii_lowercase().as_str() {
        "2d" | "plane" | "map" => Some(SceneMode::Plane),
        "3d" | "globe" | "earth" => Some(SceneMode::Globe),
        _ => None,
    }
}

/// 解析 `--size WxH`，返回窗口的物理像素宽高。
///
/// 分隔符接受 `x` 与 `X`；任一部分解析失败（负数、非数字、缺项）都返回 `None`，
/// 由调用方保留原有尺寸。
fn parse_size(value: &str) -> Option<(u32, u32)> {
    let (width, height) = value.split_once(['x', 'X'])?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// 把 `X,Y`（或 `XxY`）解析成像素/经纬度二元组。
///
/// 逗号分支服务于 `--click-at 100,200`，`x` 分支兼容 `--box-select` 风格的缩写；
/// 两侧允许空白。返回 `None` 时调用方保持字段为 `None`（即不执行该脚本动作），
/// 因此写错坐标只会让动作被跳过，不会让进程失败。
fn parse_point(value: &str) -> Option<[f64; 2]> {
    let (x, y) = value.split_once([',', 'x', 'X'])?;
    Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
}

/// 解析 `X0,Y0,X1,Y1`（屏幕矩形），用于 `--box-select` 与 `--box-drag`。
///
/// 只按逗号切分：矩形本来就是四个分量，若也接受 `x` 会与坐标本身混淆。分量
/// 个数不是恰好四个、或任一分量解析失败（包括 NaN 之外的非法文本）都返回
/// `None`，框选因此被整体忽略而不是退化成一个点。
fn parse_rect(value: &str) -> Option<[f32; 4]> {
    let numbers: Vec<f32> = value
        .split(',')
        .map(|part| part.trim().parse().ok())
        .collect::<Option<Vec<f32>>>()?;
    match numbers.as_slice() {
        [x0, y0, x1, y1] => Some([*x0, *y0, *x1, *y1]),
        _ => None,
    }
}

/// 消费一个字符串型提供方选项，支持 `--flag value` 与 `--flag=value` 两种写法。
///
/// 参数 `index` 是当前实参下标：以空格形式给出时会前进一格吞掉取值，等号形式
/// 则不动。返回 `true` 表示该实参已被本选项消费（无论取值是否合法），调用方
/// 因此不必再看后面的选项；返回 `false` 表示当前实参不是这个选项。
///
/// 边界条件：`--flag` 出现在末尾（没有下一个实参）时返回 `false` 且不改 `target`，
/// 这样它会被上层当作未知参数告警，而不是静默写入空值。
fn parse_string_flag(
    args: &[String],
    index: &mut usize,
    flag: &str,
    target: &mut Option<String>,
) -> bool {
    let Some(arg) = args.get(*index) else {
        return false;
    };
    if arg == flag {
        let Some(value) = args.get(*index + 1) else {
            return false;
        };
        *target = Some(value.clone());
        *index += 1;
        return true;
    }
    match arg
        .strip_prefix(flag)
        .and_then(|rest| rest.strip_prefix('='))
    {
        Some(value) => {
            *target = Some(value.to_string());
            true
        }
        None => false,
    }
}

/// 消费可重复的 `--icon NAME=PATH` 选项。
///
/// 同一次运行可以给多次，按出现顺序压入 `target`（后加载的资源覆盖同名项，
/// 因此后面的 `--icon` 可以有意覆盖前面的）。`NAME=PATH` 两侧都做 trim 并拒绝
/// 空串；格式不合法时只记一条 warn 并返回 `true`（这个实参已被识别，只是取值
/// 被丢弃），以免上层把它再当未知参数告警两次。
fn parse_icon_flag(args: &[String], index: &mut usize, target: &mut Vec<(String, String)>) -> bool {
    let mut value: Option<String> = None;
    let Some(arg) = args.get(*index) else {
        return false;
    };
    if arg == "--icon" {
        let Some(raw) = args.get(*index + 1) else {
            return false;
        };
        value = Some(raw.clone());
        *index += 1;
    } else if let Some(raw) = arg.strip_prefix("--icon=") {
        value = Some(raw.to_string());
    }
    let Some(value) = value else {
        return false;
    };
    match value.split_once('=') {
        Some((name, path)) if !name.trim().is_empty() && !path.trim().is_empty() => {
            target.push((name.trim().to_string(), path.trim().to_string()));
        }
        _ => log::warn!("--icon expects NAME=PATH, ignoring {value:?}"),
    }
    true
}

/// 消费可重复的路径选项（`--shape`、`--geojson`）。
///
/// 空白路径被识别但不会入列（返回 `true`），这样 `--shape ""` 不会产生一个必然
/// 打开失败的空路径。每个文件在启动时按扩展名分派给对应的导入器。
fn parse_path_flag(
    args: &[String],
    index: &mut usize,
    flag: &str,
    target: &mut Vec<PathBuf>,
) -> bool {
    let mut value: Option<String> = None;
    let Some(arg) = args.get(*index) else {
        return false;
    };
    if arg == flag {
        let Some(raw) = args.get(*index + 1) else {
            return false;
        };
        value = Some(raw.clone());
        *index += 1;
    } else if let Some(raw) = arg
        .strip_prefix(flag)
        .and_then(|rest| rest.strip_prefix('='))
    {
        value = Some(raw.to_string());
    }
    match value {
        Some(value) if !value.trim().is_empty() => {
            target.push(PathBuf::from(value));
            true
        }
        Some(_) => true,
        None => false,
    }
}

/// 消费单值可选路径选项（`--mvt-dir`）。
///
/// 与 [`parse_path_flag`] 的差别：这里只保留最后一个值（覆盖语义），因为 MVT
/// 本地根目录只有一个。空白值同样被识别但不生效。
fn parse_opt_path_flag(
    args: &[String],
    index: &mut usize,
    flag: &str,
    target: &mut Option<PathBuf>,
) -> bool {
    let mut value: Option<String> = None;
    let Some(arg) = args.get(*index) else {
        return false;
    };
    if arg == flag {
        let Some(raw) = args.get(*index + 1) else {
            return false;
        };
        value = Some(raw.clone());
        *index += 1;
    } else if let Some(raw) = arg
        .strip_prefix(flag)
        .and_then(|rest| rest.strip_prefix('='))
    {
        value = Some(raw.to_string());
    }
    match value {
        Some(value) if !value.trim().is_empty() => {
            *target = Some(PathBuf::from(value));
            true
        }
        Some(_) => true,
        None => false,
    }
}

/// 消费 `--imagery KIND` / `--imagery=KIND`，把影像提供方切换为指定种类。
///
/// 无法识别的取值不会让进程失败：保留当前影像并记录 warn，这样拼错一个枚举
/// 也还能用默认影像启动，验收脚本可以继续跑到截图步骤。
fn parse_imagery_flag(args: &[String], index: &mut usize, target: &mut Option<ImageryTag>) -> bool {
    let mut value: Option<String> = None;
    let Some(arg) = args.get(*index) else {
        return false;
    };
    if arg == "--imagery" {
        let Some(raw) = args.get(*index + 1) else {
            return false;
        };
        value = Some(raw.clone());
        *index += 1;
    } else if let Some(raw) = arg.strip_prefix("--imagery=") {
        value = Some(raw.to_string());
    }
    let Some(value) = value else {
        return false;
    };
    match ImageryTag::parse(&value) {
        Some(tag) => *target = Some(tag),
        None => log::warn!("unknown --imagery value {value:?}; keeping the current imagery"),
    }
    true
}

/// 独立宿主的入口：按配置打印帮助或创建事件循环并运行到退出。
///
/// # 命令行契约
///
/// 这个二进制是验收/回归的主要入口，因此它的“输入—产物—退出码”被刻意固定：
///
/// * 输入：命令行优先，环境变量补充（见 [`Config::from_args_and_env`]）；
/// * 产物：一张 `--screenshot` PNG、stdout 一行 `screenshot: <path>`、以及
///   info 级日志（就绪行、每秒状态行、退出汇总行）；
/// * 退出码：0 表示正常结束（含 `--help`、帧数用尽、截图完成、关窗）；
///   1 表示初始化失败或运行期错误（`main` 统一处理）。
///
/// 变更这些约定等于破坏脚本兼容性，必须同步改 CI 与 README。
///
/// # 参数
///
/// * `config`：已合并好的配置；本函数不会再读命令行。
///
/// # 返回
///
/// 正常路径返回 `Ok(())`；创建事件循环或运行事件循环失败时返回错误，由
/// `main` 打印并以非零码退出。
///
/// # 行为
///
/// `--help` 走的是“打印后立即返回”的分支：不创建窗口、不初始化 GPU，因此在
/// 没有显卡的机器上也能查看用法。
///
/// 正常路径使用 `ControlFlow::Poll`：winit 会尽可能快地轮询事件，配合
/// `about_to_wait` 里的持续 `request_redraw` 形成不受垂直同步节流的忙循环，
/// 基准数据才反映渲染器本身的耗时。`run_app` 在事件循环 `exit` 后返回。
pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    if config.print_help {
        // 帮助文本本身是验收契约的一部分：新增命令行开关时必须同步更新这里，
        // 否则 README、CI 脚本与实现会互相脱节。文本刻意保持纯 ASCII 对齐，
        // 因为它也会出现在日志/终端里。
        println!(
            "ew_gis stage 2\n\
             \n\
             Usage: cargo run -p ew_gis -- [options]\n\
             \n\
             Options:\n\
               --mode 2d|3d          initial scene (Tab toggles)\n\
               --frames N            exit after N rendered frames (0 = run until close)\n\
               --size WxH            window size (default 1600x900)\n\
               --width W --height H  window size\n\
               --screenshot PATH     render one offscreen PNG after warmup\n\
               --online              online imagery, the default (OSM XYZ; fallback: local, procedural)\n\
               --offline             local tiles (fallback: procedural)\n\
               --procedural          force procedural tiles\n\
               --source NAME         auto|online|offline|procedural\n\
               --proxy URL           HTTP proxy for tile fetches (default: EW_GIS_PROXY,\n\
                                     HTTPS_PROXY, or the Windows per-user proxy)\n\
               --imagery KIND        xyz|tms|wms|arcgis|single|local (default xyz)\n\
               --tile-url TEMPLATE   XYZ template, {{z}}{{x}}{{y}}{{s}}\n\
               --tms-url TEMPLATE    TMS template, y is flipped automatically\n\
               --arcgis-url BASE     ArcGIS MapServer base; tiles are base/tile/z/y/x\n\
               --wms-url URL         WMS endpoint (GetMap per tile)\n\
               --wms-layers LIST     WMS LAYERS (required when --imagery wms)\n\
               --wms-styles LIST     WMS STYLES (default empty)\n\
               --wms-format FMT      WMS FORMAT (default image/png)\n\
               --wms-version V       WMS VERSION (default 1.3.0; 1.1.1 uses SRS)\n\
               --wms-crs CRS         WMS CRS (default EPSG:3857)\n\
               --single-image PATH   one world image used as the layer-0 base map\n\
               --shape PATH.shp      import a shapefile (repeatable)\n\
               --geojson PATH        import a GeoJSON file (repeatable)\n\
               --no-demo             do not add the built-in demo shapes\n\
               --mvt-url TEMPLATE    MVT vector tiles, {{z}}/{{x}}/{{y}}.mvt URL template\n\
               --mvt-dir PATH        MVT tile root on disk, PATH/{{z}}/{{x}}/{{y}}.mvt\n\
               --mvt-max-tiles N     resident/visible MVT tile cap (default 64)\n\
               --toggle-at N         headless test: perform the Tab toggle at frame N\n\
             \n\
             Vector plot selection/editing (scripted, for screenshots and regression):\n\
               --click-at X,Y        press the left button at this pixel (real pick path)\n\
               --click-plot N        press at the projected centre of document shape N\n\
               --drag-to X,Y         release the press here (an absolute drag)\n\
               --drag-by DX,DY       release at press + (DX,DY) pixels\n\
               --height-drag DY      middle-button drag of DY pixels (positive climbs);\n\
                                     simulated from the viewport centre\n\
               --select-plot N       select shape N (flattened order: points, lines,\n\
                                     polygons, sectors) without simulating the mouse\n\
               --move-plot DX,DY     translate the selection by this many pixels\n\
               --delete-plot         delete the selection\n\
               --undo-plot           undo the most recent edit\n\
               --pick-probe X,Y      log which shape a pick at this pixel would hit\n\
               --plot-at N           frame the scripted plot actions run on (default 2)\n\
               --zoom N              scripted wheel zoom, in wheel lines (positive zooms in)\n\
               --zoom-at X,Y         anchor the scripted zoom at this pixel (2D keeps the\n\
                                     geographic point under the pointer in place)\n\
               --center LON,LAT      scripted initial camera centre, degrees (e.g. 180,0 for the seam)\n\
               --wheel LINES         scripted wheel notches through the eased interactive path\n\
                                     (one notch is ~8%, glided over a few frames)\n\
               --wheel-at X,Y        anchor the scripted wheel at this pixel\n\
               --select-at X,Y       click-select the plot element at this pixel\n\
               --hover-at X,Y        hover the cursor there and log the highlighted element\n\
               --box-select X0,Y0,X1,Y1\n\
                                     select every element the rectangle touches\n\
               --box-drag X0,Y0,X1,Y1\n\
                                     shift-drag the rectangle and keep the marquee on screen\n\
             \n\
             Environment:\n\
               EW_GIS_SCREENSHOT     screenshot path (same as --screenshot)\n\
               EW_GIS_MODE           2d|3d\n\
               EW_GIS_FRAMES         frame limit\n\
               EW_GIS_ICON_DIR        PNG 图标目录（命名：库号##编号##库名##图标名.png）\n\
               EW_GIS_TILE_SOURCE    auto|online|offline|procedural\n\
               EW_GIS_TILE_DIR       local tile root (default crates/fundamental/ew_gis/assets/tiles)\n\
               EW_GIS_TILE_TEMPLATE  local template (default {{z}}/{{x}}/{{y}}.png)\n\
               EW_GIS_TILE_URL       online XYZ template\n\
               EW_GIS_IMAGERY        xyz|tms|wms|arcgis|single|local\n\
               EW_GIS_TMS_URL        TMS template (y flipped)\n\
               EW_GIS_ARCGIS_URL     ArcGIS MapServer base\n\
               EW_GIS_WMS_URL        WMS endpoint\n\
               EW_GIS_WMS_LAYERS     WMS LAYERS\n\
               EW_GIS_WMS_STYLES     WMS STYLES\n\
               EW_GIS_WMS_FORMAT     WMS FORMAT (default image/png)\n\
               EW_GIS_WMS_VERSION    WMS VERSION (default 1.3.0)\n\
               EW_GIS_WMS_CRS        WMS CRS/SRS (default EPSG:3857)\n\
               EW_GIS_SINGLE_IMAGE   single world image (path or http URL)\n\
               EW_GIS_MVT_URL        MVT vector tile URL template ({{z}}/{{x}}/{{y}}.mvt)\n\
               EW_GIS_MVT_DIR        local MVT tile root ({{z}}/{{x}}/{{y}}.mvt)\n\
               EW_GIS_MVT_MAX_TILES  MVT resident/visible tile cap (default 64)\n\
               EW_GIS_GLOBE_ELLIPSOID     wgs84|sphere (3D reference surface)\n\
               EW_GIS_GLOBE_TARGET_PX     screen-space LOD target, pixels (64..1024)\n\
               EW_GIS_GLOBE_MAX_Z         deepest quadtree level (3..18)\n\
             \n\
             Controls: Tab 2D/3D, left drag pan/orbit, middle drag eye height,\n\
             click a plot shape to select, drag it to move, Delete/Backspace delete,\n\
             Ctrl+Z undo, wheel zoom, Esc clear selection (again to quit)."
        );
        return Ok(());
    }

    // 事件循环创建失败通常意味着当前线程已经有循环，或平台不支持；直接上抛，
    // 由 `main` 转成错误信息与退出码。
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    // `App` 自己持有窗口与 viewer；`run_app` 在整个生命周期内可变借用它，所以
    // 所有状态都只能通过 `ApplicationHandler` 的方法访问。
    let mut app = App::new(config);
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// 有界滑动窗口的帧耗时统计，外加整场运行的总量计数。
///
/// 两个用途：
///
/// * `average_window` 只在最近 `samples.len()` 帧上做平均，用于 HUD/标题栏，
///   这样卡顿会及时反映出来；
/// * `average`/`min_ms`/`max_ms` 覆盖整场运行，用于退出时的基准汇总。
///
/// 不变量：`count <= samples.len()` 且 `min_ms <= average <= max_ms`（有样本时）。
///
/// 为什么不用 `Vec<f32>`：这个结构每帧都会被写入，`[f32; 240]` 固定在结构体内，
/// 没有分配、没有容量增长，也不会因为长时间运行而无限占内存。
struct FrameStats {
    /// 环形缓冲区，保存最近 240 帧的耗时（毫秒）。
    samples: [f32; 240],
    /// 下一个写入位置；自增后按 `samples.len()` 取模。
    cursor: usize,
    /// 缓冲区里已填充的样本数，上限为数组长度。
    count: usize,
    /// 自启动以来 push 的总帧数（不受窗口长度限制）。
    total_frames: u64,
    /// 所有样本耗时之和，用于整场平均值。
    sum_ms: f64,
    /// 历史最小帧耗时；还没有样本时为 `f64::MAX`。
    min_ms: f64,
    /// 历史最大帧耗时；还没有样本时为 0。
    max_ms: f64,
}

/// 帧统计的构造与更新。
///
/// 计时口径：只统计 `draw_frame` 两次调用之间的墙钟间隔，也就是“渲染一帧 +
/// 处理该帧输入”的整体耗时，包含 GPU 提交与 present 的等待，但不含启动开销。
/// 因此 `1000 / average_window()` 是端到端 FPS 的近似值，而不是 GPU 时间。
impl FrameStats {
    /// 构造一个空统计器：环形缓冲区全零、最小值为 `f64::MAX` 哨兵。
    ///
    /// 哨兵是必要的：`min_ms` 用 `min` 累积，从 `f64::MAX` 起步才能在第一个样本
    /// 进来时得到真实的极小值，而不是 0。
    fn new() -> Self {
        Self {
            samples: [0.0; 240],
            cursor: 0,
            count: 0,
            total_frames: 0,
            sum_ms: 0.0,
            min_ms: f64::MAX,
            max_ms: 0.0,
        }
    }

    /// 记录一帧的耗时（毫秒）。
    ///
    /// 同时更新环形缓冲区、整场累计与极值。缓冲区写满后新样本覆盖最旧样本，
    /// 因此 `average_window` 看到的永远是最近的一段，而 `total_frames` 继续增长。
    /// 参数 `ms` 由调用方从 `Duration` 换算，保证只有一处做单位转换。
    fn push(&mut self, ms: f32) {
        self.samples[self.cursor] = ms;
        self.cursor = (self.cursor + 1) % self.samples.len();
        self.count = (self.count + 1).min(self.samples.len());
        self.total_frames += 1;
        self.sum_ms += ms as f64;
        self.min_ms = self.min_ms.min(ms as f64);
        self.max_ms = self.max_ms.max(ms as f64);
    }

    /// 最近一段窗口内的平均帧耗时（毫秒）；没有样本时返回 0。
    ///
    /// 用作 FPS 的倒数：FPS = 1000 / 返回值。返回 0 表示“还没有可用的读数”，
    /// 调用方通过 `avg_ms > 0.0` 判断，避免打印无穷大的 FPS。
    fn average_window(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let sum: f32 = self.samples[..self.count].iter().sum();
        sum / self.count as f32
    }

    /// 整场运行的平均帧耗时（毫秒）；没有帧时返回 0。
    ///
    /// 只在退出汇总里使用：它不随窗口滑动，所以长时间运行后能反映整体表现。
    fn average(&self) -> f64 {
        if self.total_frames == 0 {
            0.0
        } else {
            self.sum_ms / self.total_frames as f64
        }
    }
}

/// `winit` 应用状态：窗口、viewer、宿主侧输入缓存与计时器。
///
/// 生命周期：`App::new` 时除配置外一切为空；`resumed` 里 [`App::initialize`] 创建
/// 窗口、GPU 上下文与 viewer 后才会收到有意义的事件。窗口关闭或事件循环退出后
/// `App` 被丢弃，viewer 随之释放 GPU 资源。
///
/// 不变量：
///
/// * `window.is_some()` 与 `viewer.is_some()` 在初始化成功后同时成立；
/// * `viewer.is_some()` 之前所有 `window_event` 都是空操作（否则会转发到不存在的
///   场景）；
/// * `exit_logged` 一旦置位，`draw_frame`/`about_to_wait` 不再工作，保证退出汇总
///   只打印一次。
struct App {
    /// 解析好的启动配置，构造后只读。
    config: Config,
    /// 窗口；`Arc` 是因为 `GpuContext` 也持有一份（surface 需要它）。
    window: Option<Arc<Window>>,
    /// 场景、GPU 设备、渲染器与相机。`resumed` 构建好之前为 `None`。
    viewer: Option<Viewer>,
    /// 最后一次光标位置，物理像素。除了 viewer 里也存一份之外这里必须单独存：
    /// winit 的 `MouseInput` 事件不带位置，按下时只能读这个缓存。
    cursor: Option<PhysicalPosition<f64>>,
    /// 当前修饰键状态，用于 Ctrl+Z 判定和 Shift 框选。
    modifiers: ModifiersState,
    /// 脚本化手势的按下位置（手势已开始后才有值）。
    script_press: Option<[f64; 2]>,
    /// 脚本化中键高度拖拽的按下位置（该动作已开始后才有值）。
    height_press: Option<[f64; 2]>,
    /// 脚本化滚轮缓动是否仍在移动相机？用于在滑行结束的那一帧记录最终视点高度。
    wheel_easing: bool,
    /// 已渲染的帧序号，从 1 开始；脚本化动作与退出判定都以它为时钟。
    frame_index: u64,
    /// 帧耗时统计（最近窗口 + 整场累计）。
    frame_stats: FrameStats,
    /// 上一帧的时刻，用于计算帧间隔。
    last_frame: Instant,
    /// 启动时刻，用于 `viewer.update(time)` 的动画时间与截图超时。
    started: Instant,
    /// 上次刷新标题栏的时刻（500 ms 节流）。
    title_timer: Instant,
    /// 上次打印周期日志的时刻（1 s 节流）。
    log_timer: Instant,
    /// 当前标题栏文本，用于避免重复 `set_title`。
    last_title: String,
    /// 截图是否已经完成（无论成功失败），保证只尝试一次。
    screenshot_taken: bool,
    /// 退出汇总是否已经打印，防止重复输出与退出后继续绘制。
    exit_logged: bool,
}

/// `App` 的构造、初始化、输入翻译与帧循环实现。
///
/// # 输入状态机
///
/// ```text
/// 空闲 ──左键按下──► 若命中标签/控制柄/顶点/图形：编辑型拖拽
///   │                否则：相机拖拽（2D 平移 / 3D 环绕）
///   ├──Shift+左键──► 框选（松开时按矩形选）
///   ├──中键按下────► 视点高度拖拽
///   └──滚轮────────► 缓动缩放（不占用 drag_button）
/// ```
///
/// 关键不变量：
///
/// * 同一时刻只有一个 `drag_button`，松开“不是发起者的键”不会结束手势；
/// * 编辑型拖拽在松开时提交**一次**撤销事务，未移动则取消事务；
/// * 缩放缓动与拖拽互斥：拖拽一开始就丢弃缓动目标，避免两套相机修改互相打架。
///
/// # 为什么宿主自己做输入翻译而不是复用 winit 类型
///
/// viewer 不依赖 `winit`，所以这里把 `MouseButton`/`KeyCode` 转成
/// [`PointerButton`]/[`ViewerKey`]。转换函数都是纯函数，便于单元测试，也避免
/// 宿主在事件处理里写业务分支。
impl App {
    /// 构造一个尚未初始化的宿主：窗口与 viewer 都是 `None`。
    ///
    /// 所有计时器都对齐到同一个 `now`，否则第一帧的 `dt` 可能是“自进程启动
    /// 以来的时间”，把首帧耗时统计成几百毫秒。标题预置为
    /// `"EW GIS | initializing"`，让窗口在 GPU 初始化期间就有可读的标题
    /// （`initialize` 成功后会立刻被真实 HUD 覆盖）。
    ///
    /// 这里不触碰 GPU：`App::new` 只做内存初始化，因此在 `resumed` 之前调用
    /// 它是安全的，也让 `--help` 路径完全不需要图形环境。
    fn new(config: Config) -> Self {
        let now = Instant::now();
        Self {
            config,
            window: None,
            viewer: None,
            cursor: None,
            modifiers: ModifiersState::empty(),
            script_press: None,
            height_press: None,
            wheel_easing: false,
            frame_index: 0,
            frame_stats: FrameStats::new(),
            last_frame: now,
            started: now,
            title_timer: now,
            log_timer: now,
            last_title: format!("{TITLE_PREFIX} | initializing"),
            screenshot_taken: false,
            exit_logged: false,
        }
    }

    /// 创建窗口、GPU 上下文与 viewer，并把宿主计时器归零。
    ///
    /// 返回 `Err` 表示环境不可用（没有适配器、surface 创建失败等）。错误以字符串
    /// 形式返回，因为调用方只需要打印它：初始化失败无法恢复，`resumed` 会记录
    /// 日志并退出事件循环。
    ///
    /// 顺序是有意的：先建窗口，因为 surface 需要窗口句柄；再建 GPU 上下文，因为
    /// viewer 需要一个带 surface 的设备；最后用 `Viewer::with_gpu` 复用同一份设备
    /// 构建设备无关的场景。若反过来，viewer 会自带一个无 surface 的设备，窗口就
    /// 永远无法上屏。
    fn initialize(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        // 标题用当前 HUD 文本（此时是 "initializing"）；最小内部尺寸 640x360
        // 保证 HUD 与地图都还有意义，窗口管理器也不能把它压到 0。
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(self.last_title.clone())
                        .with_inner_size(PhysicalSize::new(self.config.width, self.config.height))
                        .with_min_inner_size(PhysicalSize::new(640, 360)),
                )
                .map_err(|error| format!("create window: {error}"))?,
        );
        let size = window.inner_size();
        // 这里必须阻塞等待设备：`resumed` 是同步回调，拿不到设备就无法构造
        // viewer，也不能把 Future 存起来稍后轮询。
        let gpu = pollster::block_on(crate::gpu::GpuContext::new(window.clone(), size))
            .map_err(|error| format!("create GPU context: {error}"))?;
        // `ViewerOptions` 的字段来自 `Config`；`backends: None` 让 GPU 上下文
        // 使用默认后端集合（嵌入式宿主才会显式要求 DX12 以便共享纹理）。
        // 注意 `height`/`width` 用窗口实际尺寸而不是配置值：窗口管理器可能在
        // 创建时就把尺寸调整到屏幕限制内，配置值只代表请求。
        let viewer = Viewer::with_gpu(
            gpu,
            // 其余字段一一对应 `Config`，其中 `mvt_style` 用默认样式：命令行
            // 只暴露 MVT 开关与上限，样式过滤目前由宿主的 API 修改。
            ViewerOptions {
                backends: None,
                width: size.width.max(1),
                height: size.height.max(1),
                mode: self.config.mode,
                demo: !self.config.no_demo,
                imagery: self.config.imagery.clone(),
                tile_source: self.config.tile_source,
                proxy: self.config.proxy.clone(),
                shapefiles: self.config.shapefiles.clone(),
                geojson: self.config.geojson.clone(),
                mvt_url: self.config.mvt_url.clone(),
                mvt_dir: self.config.mvt_dir.clone(),
                mvt_max_tiles: self.config.mvt_max_tiles,
                mvt_style: Default::default(),
                zoom: self.config.zoom,
                zoom_at: self.config.zoom_at,
                center: self.config.center,
                icons: self.config.icons.clone(),
                icon_dir: self.config.icon_dir.clone(),
            },
        )
        .map_err(|error| format!("create viewer: {error}"))?;

        // 这一行是“环境是否可用”的判据：它把模式、尺寸、绘制调用、LOD 槽位、
        // 标绘规模与文档构成一次性写进日志，验收脚本比对它就能知道场景是否
        // 与预期一致。字段顺序有意与历史输出保持一致。
        log::info!(
            "EW GIS ready: mode {}, {}x{}, icon instances {}, draw calls {} \
             (base + plot fill/line/point + icons); \
             globe LOD {} ({} vertex / {} index buffer slots); \
             vector plot {} fill triangles, {} line segments, {} point markers; \
             plot document: {} shapes ({} points / {} lines / {} polygons / {} sectors), ids 0..{}; \
             controls: Tab switch, drag pan/orbit, click/drag shape, Delete, Ctrl+Z, wheel zoom, Esc",
            viewer.mode.label(),
            viewer.gpu.width,
            viewer.gpu.height,
            ICON_COUNT,
            Renderer::draw_calls(viewer.mode, viewer.plot_copies(), viewer.plot_draw_calls()),
            viewer.globe.config.label(),
            crate::scene::globe::GlobeScene::max_vertices(),
            crate::scene::globe::GlobeScene::max_indices(),
            viewer.plot.stats.fill_triangles,
            viewer.plot.stats.segments,
            viewer.plot.stats.points,
            viewer.plot.document().len(),
            viewer.plot.document().counts()[0],
            viewer.plot.document().counts()[1],
            viewer.plot.document().counts()[2],
            viewer.plot.document().counts()[3],
            viewer.plot.document().len().saturating_sub(1)
        );

        // 到这里初始化成功，才把窗口与 viewer 挂到宿主上；此前任何失败都让
        // `self.window` 保持 `None`，于是后续事件自然被忽略。
        self.window = Some(window);
        self.viewer = Some(viewer);
        self.last_frame = Instant::now();
        self.started = Instant::now();
        // 把标题计时器人为提前 600 ms，强制在第 2 帧刷新一次 HUD：那时已经有
        // 一个真实的帧耗时样本，标题能立刻显示可信的 FPS，而不是一直停在
        // "initializing" 直到 500 ms 过去。
        self.title_timer = Instant::now() - Duration::from_millis(600);
        self.log_timer = Instant::now();
        self.frame_index = 0;
        Ok(())
    }

    /// 切换 2D/3D，等价于用户按 Tab。
    ///
    /// 没初始化时静默忽略：`--toggle-at` 可能配置在初始化失败前的那一帧。
    /// 切换本身由 viewer 负责（它会带着相机状态一起过去），宿主不保存模式副本，
    /// 避免两份状态互相矛盾。
    fn switch_mode(&mut self) {
        if let Some(viewer) = self.viewer.as_mut() {
            viewer.toggle_mode();
        }
    }

    /// 当前模式下的世界→像素映射，使用的正是下一帧将要渲染的那份相机状态。
    ///
    /// 脚本化拾取/移动依赖它把“文档里的经纬度”换算成像素，因此不能缓存：
    /// 相机可能因为同一帧早先的滚轮/拖拽而变化。viewer 未初始化时返回 `None`，
    /// 所有脚本动作据此跳过而不是 panic。
    fn plot_projection(&self) -> Option<ScreenProjection> {
        self.viewer.as_ref().and_then(Viewer::projection)
    }

    /// 删除当前选中集（走 viewer 的按键路径，与用户按 Delete 完全一致）。
    ///
    /// 之所以绕道 `key_down` 而不是直接调 `delete_selected_elements`：脚本化动作
    /// 必须和真实按键走同一条代码路径，否则脚本能通过、用户按 Delete 却不行。
    fn delete_selected_plot(&mut self) {
        if let Some(viewer) = self.viewer.as_mut() {
            viewer.key_down(ViewerKey::Delete);
        }
    }

    /// 撤销最近一次编辑（走 viewer 的按键路径，与用户按 Ctrl+Z 完全一致）。
    ///
    /// viewer 的撤销有两层：元素事务（可重做）优先于旧的图形级撤销栈，因此这里
    /// 不需要区分“脚本撤销”和“用户撤销”。
    fn undo_plot(&mut self) {
        if let Some(viewer) = self.viewer.as_mut() {
            viewer.key_down(ViewerKey::Undo);
        }
    }

    /// 光标移动：被抓住的图形跟随指针，否则相机照旧平移/环绕。
    ///
    /// 宿主必须先更新自己的光标缓存再转发给 viewer：后续的 `MouseInput` 事件
    /// 不带位置，按下时读取的正是这里存下的值。`f64` → `f32` 的窄化只影响像素
    /// 精度（窗口尺寸远小于 2^23），不会引入可见误差。
    fn pointer_moved(&mut self, position: PhysicalPosition<f64>) {
        self.cursor = Some(position);
        if let Some(viewer) = self.viewer.as_mut() {
            viewer.mouse_move(position.x as f32, position.y as f32);
        }
    }

    /// 按键的按下/松开。按下时先解析光标位置，所以“先于任何 `CursorMoved`
    /// 到达的点击”也能正确拾取。
    ///
    /// 松开事件不带位置，viewer 用自己缓存的光标完成拖拽收尾；若按下时还没有
    /// 光标（窗口刚获得焦点），这次按下会被丢弃，避免在未知坐标上开始拖拽。
    fn pointer_button(&mut self, state: ElementState, button: PointerButton) {
        let Some(viewer) = self.viewer.as_mut() else {
            return;
        };
        match state {
            ElementState::Pressed => {
                if let Some(cursor) = self.cursor {
                    viewer.mouse_down_button(cursor.x as f32, cursor.y as f32, button);
                }
            }
            ElementState::Released => viewer.mouse_up_button(button),
        }
    }

    /// 把 `winit` 的鼠标键映射到 viewer 的手势按键。未知按键（前进/后退、
    /// 手写笔橡皮端等）返回 `None`，调用方据此跳过整个事件。
    ///
    /// 右键虽然在 viewer 里保留为“未来绑定”，这里仍然映射过去：这样“按住左键
    /// 拖拽时误按右键”只会被识别为“不是当前手势的键”而忽略，不会打断拖拽。
    ///
    /// 这个函数是纯函数，因此可以在没有窗口/GPU 的单元测试里直接断言。
    fn pointer_button_of(button: MouseButton) -> Option<PointerButton> {
        match button {
            MouseButton::Left => Some(PointerButton::Left),
            MouseButton::Middle => Some(PointerButton::Middle),
            MouseButton::Right => Some(PointerButton::Right),
            _ => None,
        }
    }

    /// 无头验收用的脚本化标绘动作。
    ///
    /// 分两层：先执行“文档级”命令（探针、按序号选中、平移、删除、撤销），再执行
    /// 真正驱动按下/移动/松开处理器的指针手势。顺序不能反：文档级命令需要稳定的
    /// 初始文档，而手势会改变选择与编辑历史。
    ///
    /// 时间轴（`base = plot_at`，最小为 1）：
    ///
    /// * `base`：文档级动作 + 按下（以及中键按下、框选按下、滚轮起始）；
    /// * `base + 1`：一次中间移动（保证增量拖拽路径被走到）+ `--select-at` /
    ///   `--box-select` 的点击选择；
    /// * `base + 2`：移动到终点并松开，结束手势。
    ///
    /// 之所以要“中间移动”，是因为只做起点→终点的跳跃时，增量逻辑（按当前帧与
    /// 上一帧的差值平移/旋转）与一次性求解的代码路径不同，后者可能掩盖 bug。
    ///
    /// 所有动作都容忍 viewer 未初始化：任何 `if let Some(viewer)` 失败都只是跳过，
    /// 因为脚本帧可能在 `resumed` 之前就被请求。
    fn run_plot_script(&mut self) {
        if !self.config.scripted_plot() {
            return;
        }
        // `plot_at` 允许配 0，但第 0 帧没有渲染过，取 max(1) 保证至少有一帧的
        // 相机/瓦片状态可用。
        let base = self.config.plot_at.max(1);
        let frame = self.frame_index;
        // 第一帧：文档级动作按固定顺序执行——先探测/选中/平移，再删除/撤销，
        // 这样 `--select-plot N --delete-plot` 的组合才有意义。
        if frame == base {
            if let Some(probe) = self.config.pick_probe {
                self.script_pick_probe(probe);
            }
            if let Some(ordinal) = self.config.select_plot {
                self.script_select_ordinal(ordinal);
            }
            if let Some(delta) = self.config.move_plot {
                self.script_move_plot(delta);
            }
            if self.config.delete_plot {
                self.delete_selected_plot();
            }
            if self.config.undo_plot {
                self.undo_plot();
            }
            // 指针手势的按下放在最后：它可能清空/改变选择，若放在删除之前，
            // 删除的目标就不再是 `--select-plot` 选中的那一个。
            if let Some(press) = self.script_press_pixel() {
                self.script_press = Some(press);
                let position = PhysicalPosition::new(press[0], press[1]);
                self.cursor = Some(position);
                self.pointer_button(ElementState::Pressed, PointerButton::Left);
            }
        } else if let Some(press) = self.script_press {
            // 第 2、3 帧只处理“已经按下”的手势：中间帧给一次中点移动，
            // 最后一帧移动到终点并松开。这样按下与松开之间至少有两次
            // `mouse_move`，增量逻辑（按帧差平移/旋转）能被真正覆盖。
            let release = self.script_release_pixel(press);
            if frame == base + 1 {
                if let Some(target) = release {
                    // 一次中间移动，让增量拖拽路径（而不是只走终点跳跃）被执行。
                    let mid = [(press[0] + target[0]) * 0.5, (press[1] + target[1]) * 0.5];
                    self.pointer_moved(PhysicalPosition::new(mid[0], mid[1]));
                }
                // 没有配置松开点（只点击不拖拽）时什么都不做，下一帧松开即可。
            } else if frame == base + 2 {
                if let Some(target) = release {
                    self.pointer_moved(PhysicalPosition::new(target[0], target[1]));
                }
                self.pointer_button(ElementState::Released, PointerButton::Left);
                // 清空按下状态，避免后续帧重复处理同一手势。
                self.script_press = None;
            }
        }
        // 中键高度拖拽：从中点按下，向 ±dy 拖动。它和指针手势互不干扰（不同的
        // 按钮），所以可以与 `--click-at` 同时配置。正值 dy 表示向下拖动，
        // 在两种模式下都意味着抬高视点（贴近地面）。
        if let Some(dy) = self.config.height_drag {
            let centre = [
                self.config.width as f64 * 0.5,
                self.config.height as f64 * 0.5,
            ];
            if frame == base {
                self.height_press = Some(centre);
                self.cursor = Some(PhysicalPosition::new(centre[0], centre[1]));
                self.pointer_button(ElementState::Pressed, PointerButton::Middle);
            } else if let Some(press) = self.height_press {
                if frame == base + 1 {
                    self.pointer_moved(PhysicalPosition::new(press[0], press[1] + dy * 0.5));
                } else if frame == base + 2 {
                    self.pointer_moved(PhysicalPosition::new(press[0], press[1] + dy));
                    self.pointer_button(ElementState::Released, PointerButton::Middle);
                    self.height_press = None;
                }
            }
        }
        // 滚轮：每帧送一个“格”，连续 `abs(lines)` 帧，于是走的是真实缓动路径
        // （每次事件重启缓动时钟），而不是一次性把高度设到目标值。`wheel_easing`
        // 记录滑行是否还在进行，供 `draw_frame` 在结束时打印最终视点。
        if let Some(lines) = self.config.wheel
            && frame >= base
            && frame - base < lines.abs().ceil().max(1.0) as u64
        {
            let cursor = self.config.wheel_at.unwrap_or([
                self.config.width as f64 * 0.5,
                self.config.height as f64 * 0.5,
            ]);
            self.cursor = Some(PhysicalPosition::new(cursor[0], cursor[1]));
            let step = lines.signum();
            if let Some(viewer) = self.viewer.as_mut() {
                viewer.wheel_at(step, [cursor[0] as f32, cursor[1] as f32]);
            }
            self.wheel_easing = true;
            log::info!(
                "scripted wheel {step:+.1} (notch {} of {:.0}) at ({:.0},{:.0})",
                frame - base + 1,
                lines.abs(),
                cursor[0],
                cursor[1]
            );
        }
        // 框选拖拽：先打开 Shift 与“保留选框”，再走真实左键按下/移动/松开。
        // 保留选框是为了让验收截图里能看到选框本身，而不是只看到选中效果的
        // 最终状态。
        if let Some(rect) = self.config.box_drag {
            if frame == base {
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.set_shift(true);
                    viewer.hold_selection_box(true);
                }
                self.cursor = Some(PhysicalPosition::new(rect[0] as f64, rect[1] as f64));
                self.pointer_button(ElementState::Pressed, PointerButton::Left);
            } else if frame == base + 1 {
                self.pointer_moved(PhysicalPosition::new(rect[2] as f64, rect[3] as f64));
            } else if frame == base + 2 {
                self.pointer_button(ElementState::Released, PointerButton::Left);
                log::info!(
                    "scripted box drag ({:.0},{:.0}) -> ({:.0},{:.0}) marquee kept for the screenshot",
                    rect[0],
                    rect[1],
                    rect[2],
                    rect[3]
                );
            }
        }
        // 悬停探针：移动光标触发一次 hover 判定，然后记录被强调的元素。
        // 它必须在 `base` 帧执行，因为下一帧的 `--select-at` 会清掉悬停状态。
        if let Some(point) = self.config.hover_at {
            if frame == base {
                self.cursor = Some(PhysicalPosition::new(point[0], point[1]));
                self.pointer_moved(PhysicalPosition::new(point[0], point[1]));
                if let Some(viewer) = self.viewer.as_mut() {
                    log::info!(
                        "scripted hover at ({:.0},{:.0}) -> {:?}",
                        point[0],
                        point[1],
                        viewer.hovered()
                    );
                }
            }
        }
        // `base + 1` 才做点击选择/框选：此时上一帧的按下已经完成拾取与拖拽起点
        // 计算，选择结果不会被随后的移动掩盖。二者都直接调用 viewer 的 API，
        // 不模拟鼠标（因此不会产生 Clicked 事件，脚本关注的是几何结果）。
        if frame == base + 1 {
            if let Some(point) = self.config.select_at {
                self.cursor = Some(PhysicalPosition::new(point[0], point[1]));
                if let Some(viewer) = self.viewer.as_mut() {
                    let id = viewer.select_at([point[0] as f32, point[1] as f32]);
                    log::info!(
                        "scripted select at ({:.0},{:.0}) -> {id:?}",
                        point[0],
                        point[1]
                    );
                }
            }
            if let Some(rect) = self.config.box_select
                && let Some(viewer) = self.viewer.as_mut()
            {
                viewer.select_in_box(rect);
            }
        }
    }

    /// 计算脚本手势的按下像素位置。
    ///
    /// 优先用显式的 `--click-at`；否则用 `--click-plot N` 找到第 N 个图形的投影
    /// 中心。后者让验收不依赖硬编码像素：地图移动后坐标会自动跟随。
    ///
    /// 返回 `None` 的四种情况：没有配置点击、序号越界、没有投影（未初始化）、
    /// 图形中心不在可见半球/屏幕内。任何一种都意味着这一帧“不按下”，而不是
    /// 在错误位置按下。
    fn script_press_pixel(&self) -> Option<[f64; 2]> {
        if let Some(pixel) = self.config.click_at {
            return Some(pixel);
        }
        let ordinal = self.config.click_plot?;
        let projection = self.plot_projection()?;
        let document = self.viewer.as_ref()?.plot.document();
        let id = document.id_by_ordinal(ordinal)?;
        let screen = pick::shape_screen_position(document, &projection, id)?;
        Some([screen[0] as f64, screen[1] as f64])
    }

    /// 计算脚本手势的松开像素位置。
    ///
    /// `--drag-to` 是绝对位置，`--drag-by` 是相对按下点的偏移；两者都配时以绝对
    /// 位置为准。都没有配置时返回 `None`（只点击、不拖拽）。
    fn script_release_pixel(&self, press: [f64; 2]) -> Option<[f64; 2]> {
        if let Some(target) = self.config.drag_to {
            return Some(target);
        }
        let offset = self.config.drag_by?;
        Some([press[0] + offset[0], press[1] + offset[1]])
    }

    /// 按文档序号选中一个图形（不经过鼠标），并记录它的投影位置。
    ///
    /// 序号越界时只记 warn：验收脚本可能针对特定数据集编写，数据集变了不应让
    /// 整个运行崩溃。选中后再次投影只是为了日志能显示“选中的东西在屏幕何处”。
    ///
    /// 这里直接调用 `plot.select`，不走 `select_at`：脚本指定的是确定序号，
    /// 不需要再做像素拾取，也就不受遮挡/容差影响。
    fn script_select_ordinal(&mut self, ordinal: usize) {
        let Some(projection) = self.plot_projection() else {
            return;
        };
        let Some(viewer) = self.viewer.as_mut() else {
            return;
        };
        let Some(id) = viewer.plot.document().id_by_ordinal(ordinal) else {
            log::warn!(
                "plot: --select-plot {ordinal} is out of range ({} shapes)",
                viewer.plot.document().len()
            );
            return;
        };
        let kind = viewer
            .plot
            .document()
            .locate(id)
            .map(|at| at.kind.label())
            .unwrap_or("shape");
        viewer.plot.select(Some(id));
        let screen = pick::shape_screen_position(viewer.plot.document(), &projection, id);
        log::info!(
            "plot: --select-plot {ordinal} selected {} #{} at {:?} px",
            kind,
            id.raw(),
            screen
        );
    }

    /// 把当前选中图形按屏幕像素偏移平移（文档级编辑，不经过拾取/拖拽）。
    ///
    /// 实现路径与交互拖拽一致：先把图形中心反投影成经纬度锚点，再用
    /// `pixel_to_lonlat(中心 + 偏移)` 得到目标点，由 `drag_delta_from` 求经纬度
    /// 增量。这样 2D/3D 的球面/平面换算规则都由同一处决定，脚本平移和鼠标拖拽
    /// 不会产生不同结果。
    ///
    /// 失败时会分别告警：没有选中集、图形无法投影、锚点无法落地、目标点越界。
    /// 都没有副作用，脚本可以继续执行后续动作。
    fn script_move_plot(&mut self, offset: [f64; 2]) {
        let Some(projection) = self.plot_projection() else {
            return;
        };
        let Some(viewer) = self.viewer.as_mut() else {
            return;
        };
        let plot = &mut viewer.plot;
        // `--move-plot` 依赖已有选择：它不做拾取，只平移选中集。没选中时给出
        // 明确的提示（提示用 `--select-plot`），而不是悄悄什么都不做。
        let Some(id) = plot.document().selected() else {
            log::warn!("plot: --move-plot needs a selection (use --select-plot)");
            return;
        };
        let Some(center) = pick::shape_screen_position(plot.document(), &projection, id) else {
            log::warn!("plot: --move-plot could not project shape {}", id.raw());
            return;
        };
        let Some(anchor) = projection.pixel_to_lonlat(center) else {
            log::warn!("plot: --move-plot could not resolve the surface point");
            return;
        };
        let target = [center[0] + offset[0] as f32, center[1] + offset[1] as f32];
        let Some(delta) = projection.drag_delta_from(anchor, target) else {
            log::warn!("plot: --move-plot target is off the surface");
            return;
        };
        if plot.translate_shape(id, delta) {
            log::info!(
                "plot: --move-plot moved shape {} by {:+.4},{:+.4} deg",
                id.raw(),
                delta[0],
                delta[1]
            );
        }
    }

    /// 只读探针：记录在该像素处拾取会命中的图形，不改变任何状态。
    ///
    /// 与 `--select-at` 的区别是不产生选中、不写撤销历史，因此可以在同一份日志里
    /// 对多个坐标做命中检查。命中时打印类型、id、序号与像素距离；未命中时打印
    /// "no shape"，用来区分“拾取错了”和“这里本来就是空的”。
    ///
    /// 参数 `probe` 是物理像素坐标；它不会成为当前光标位置，所以不会影响
    /// `--hover-at` 之类的后续判定。
    fn script_pick_probe(&self, probe: [f64; 2]) {
        // 没有投影（viewer 未初始化）时静默退出：探针只是诊断，不应中断运行。
        let Some(projection) = self.plot_projection() else {
            return;
        };
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let plot = &viewer.plot;
        let cursor = [probe[0] as f32, probe[1] as f32];
        // `pick` 返回的是“最近的命中”，`distance` 是到图形轮廓的像素距离，
        // 用来判断命中是否只是勉强擦到（例如非常细的线）。
        match pick::pick(plot.document(), &projection, cursor) {
            Some(hit) => log::info!(
                "plot probe {:.1},{:.1}: hit {} #{} (ordinal {:?}) at {:.2} px",
                probe[0],
                probe[1],
                hit.kind.label(),
                hit.id.raw(),
                plot.document().ordinal_of(hit.id),
                hit.distance
            ),
            None => log::info!("plot probe {:.1},{:.1}: no shape", probe[0], probe[1]),
        }
    }

    /// 更新窗口标题，内容没变时跳过。
    ///
    /// `set_title` 会触发窗口系统的重绘/重排，500 ms 一次的 HUD 里若内容没变就
    /// 调用它，会让一些合成器持续做无谓的工作；这个比较让标题只在 FPS/瓦片数
    /// 真的变化时才写。
    fn update_title(&mut self, title: String) {
        if title == self.last_title {
            return;
        }
        if let Some(window) = &self.window {
            window.set_title(&title);
        }
        self.last_title = title;
    }

    /// 取当前 HUD 文本；viewer 还没建好时返回初始化占位串。
    ///
    /// 把占位逻辑放在这里而不是调用点，是为了让标题在生命周期任何阶段都非空
    /// （空标题会让窗口管理器显示可执行文件名）。
    fn current_hud(&self, fps: f32, frame_ms: f32) -> String {
        self.viewer
            .as_ref()
            .map(|viewer| viewer.hud(fps, frame_ms))
            .unwrap_or_else(|| format!("{TITLE_PREFIX} | initializing"))
    }

    /// 打印一次退出汇总（帧耗时、绘制调用、瓦片/图集、标绘文档、MVT 状态）。
    ///
    /// 幂等：`exit_logged` 保证关闭窗口、Esc、截图完成等多条退出路径只输出一次。
    /// 该标志同时会让 `draw_frame` 提前返回，因此退出后不会再有帧被渲染。
    ///
    /// 没有 viewer（初始化失败）时只置位不打印；没有帧时把最小值归零，避免把
    /// `f64::MAX` 哨兵写进日志。
    ///
    /// 输出结构：
    /// * 第一行是通用部分（帧数、样本数、模式、均值/极值、绘制调用、图集统计）；
    /// * 随后按模式追加瓦片/LOD 字段（两种模式的字段集不同，便于 grep）；
    /// * 最后拼上标绘与 MVT 的片段（由 viewer 生成，保证与 HUD 同源）。
    ///
    /// 该行日志是基准测试的唯一机器可读输出，字段顺序与拼写都不可随意改动；
    /// 新增字段只能追加在行尾。
    fn log_summary(&mut self) {
        if self.exit_logged {
            return;
        }
        self.exit_logged = true;
        let avg = self.frame_stats.average();
        let max = self.frame_stats.max_ms;
        let min = if self.frame_stats.total_frames == 0 {
            0.0
        } else {
            self.frame_stats.min_ms
        };
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        // 图集统计与标绘统计分别取快照，避免格式化字符串期间反复借用 viewer。
        let uploads = viewer.tiles.total_uploaded;
        let evictions = viewer.tiles.array.evictions;
        let plot = viewer.plot_stats();
        // 文档摘要单独构造：它既出现在汇总里，也是 `--frames` 验收比对的目标。
        let document = {
            let document = viewer.plot.document();
            let selected = match (document.selected(), document.selected_ref()) {
                (Some(id), Some(at)) => {
                    format!("{}#{}", at.kind.label(), id.raw())
                }
                _ => "none".to_string(),
            };
            let counts = document.counts();
            format!(
                "shapes={} (points {} lines {} polygons {} sectors {}), selected={}, edits={}, undo={}",
                document.len(),
                counts[0],
                counts[1],
                counts[2],
                counts[3],
                selected,
                document.edits(),
                document.undo_depth()
            )
        };
        // 标绘几何统计：填充三角形/顶点/线段/点标记的数量，以及最近一次重建和
        // 三角化的耗时。这些数字能区分“几何没重建”和“重建了但很慢”。
        let plot_text = format!(
            "plot: fill_triangles={} fill_vertices={} segments={} points={} rebuilds={} last_rebuild={:.3} ms (tessellation {:.3} ms) draw_calls={}; \
             plot document: {document}",
            plot.fill_triangles,
            plot.fill_vertices,
            plot.segments,
            plot.points,
            plot.rebuilds,
            plot.rebuild_ms,
            plot.tessellate_ms,
            Renderer::draw_calls(viewer.mode, viewer.plot_copies(), viewer.plot_draw_calls())
        );
        let mvt_text = viewer.mvt_summary();
        // 两种模式的统计字段不同：平面看瓦片网格（可见/精确/兜底/z），地球看
        // 四叉树遍历（分割、视锥剔除、地平线剔除、预算限制）。分成两条日志，
        // 保证每一条都能被同一套 grep 规则解析。
        match viewer.mode {
            SceneMode::Plane => {
                // 平面模式：瓦片网格统计 + 图集上传/淘汰，能看出“画面糊”
                // 是因为停在低层级、还是因为瓦片一直没上传。
                let stats = viewer.plane.stats;
                log::info!(
                    "summary: rendered_frames={} samples={} mode={} avg={:.2} ms ({:.1} FPS) min={:.2} ms max={:.2} ms; \
                     draw_calls={}; visible_tiles={} exact={} fallback={} target_z={}; atlas_uploads={} evictions={}; \
                     {plot_text}; {mvt_text}",
                    self.frame_index,
                    self.frame_stats.total_frames,
                    viewer.mode.label(),
                    avg,
                    if avg > 0.0 { 1000.0 / avg } else { 0.0 },
                    min,
                    max,
                    Renderer::draw_calls(
                        viewer.mode,
                        viewer.plot_copies(),
                        viewer.plot_draw_calls()
                    ),
                    stats.visible_tiles,
                    stats.exact_tiles,
                    stats.fallback_tiles,
                    stats.target_z,
                    uploads,
                    evictions,
                );
            }
            SceneMode::Globe => {
                // 地球模式：四叉树遍历统计。`caps` 是本次遍历实际使用的
                // （瓦片数, 深度）上限，`budget_limited` 表示撞到了上限而
                // 提前停止分割——它和 `max_z` 一起解释了画面为何停在粗层级。
                let globe = viewer.globe.stats;
                let lod = globe.lod;
                log::info!(
                    "summary: rendered_frames={} samples={} mode={} avg={:.2} ms ({:.1} FPS) min={:.2} ms max={:.2} ms; \
                     draw_calls={}; quadtree: visible_tiles={} exact={} fallback={} max_z={} splits={} \
                     frustum_culled={} horizon_culled={} budget_limited={} caps=({},{}); \
                     vertices={} indices={} rebuilds={} last_rebuild={:.2} ms; atlas_uploads={} evictions={}; \
                     {plot_text}; {mvt_text}",
                    self.frame_index,
                    self.frame_stats.total_frames,
                    viewer.mode.label(),
                    avg,
                    if avg > 0.0 { 1000.0 / avg } else { 0.0 },
                    min,
                    max,
                    Renderer::draw_calls(
                        viewer.mode,
                        viewer.plot_copies(),
                        viewer.plot_draw_calls()
                    ),
                    globe.visible_tiles,
                    globe.exact_tiles,
                    globe.fallback_tiles,
                    globe.max_depth,
                    lod.splits,
                    lod.frustum_culled,
                    lod.horizon_culled,
                    lod.budget_limited,
                    lod.caps[0],
                    lod.caps[1],
                    globe.vertices,
                    globe.indices,
                    globe.rebuilds,
                    globe.rebuild_ms,
                    uploads,
                    evictions,
                );
            }
        }
    }

    /// 渲染并呈现一帧，随后执行截图/退出/HUD 策略。
    ///
    /// 单帧顺序（顺序本身是行为的一部分）：
    ///
    /// 1. 递增帧号并采样帧间隔（第 1 帧不计入，因为它的 `dt` 是初始化耗时）；
    /// 2. `--toggle-at` 模式切换；
    /// 3. 脚本化输入（在几何更新之前，保证“编辑 + 重建”落在同一帧）；
    /// 4. `viewer.update`：上传瓦片、更新 LOD/网格/叠加层、写相机 uniform；
    /// 5. 取交换链纹理 → 渲染 → `present`；
    /// 6. 截图判定（帧数下限 + 瓦片就绪 + 12 s 兜底超时）；
    /// 7. 退出判定；
    /// 8. HUD（500 ms 节流，前 3 帧强制）与 1 s 周期日志；
    /// 9. 请求下一帧，形成连续动画。
    ///
    /// 所有“这一帧不渲染”的早退（surface 超时/被遮挡/过期）都不会推动截图或退出
    /// 判定：它们只是跳过本帧，下一帧重试。这样窗口最小化时不会误判为渲染完成。
    fn draw_frame(&mut self, event_loop: &ActiveEventLoop) {
        if self.exit_logged {
            return;
        }
        // 已经决定退出就不再画：退出后的重绘请求可能仍然排队，继续渲染只会
        // 浪费一帧并把统计数字改掉。
        // 克隆 `Arc` 而不是借用 `self.window`：下面需要同时可变借用 viewer 和
        // 使用 window（present 前的 `pre_present_notify`）。
        let Some(window) = self.window.clone() else {
            return;
        };
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame);
        self.last_frame = now;
        self.frame_index += 1;
        // 第一帧的 `dt` 包含窗口/设备初始化时间（可能数百毫秒），计入统计会
        // 污染 min/max 与平均 FPS，所以从第 2 帧开始采样。
        if self.frame_index > 1 {
            self.frame_stats.push((dt.as_secs_f64() * 1000.0) as f32);
        }
        let time = now.duration_since(self.started).as_secs_f32();

        // 无头验收的模式切换钩子：在第 N 帧插入一次 Tab，用于验证两套管线都能
        // 在同一个进程里完成初始化与渲染。
        if self.config.toggle_at > 0 && self.frame_index == self.config.toggle_at {
            self.switch_mode();
        }

        // 脚本化验收输入在几何更新之前运行，这样一次编辑和它的重建落在同一帧，
        // 截图不会拍到“改了文档但几何还没重建”的中间状态。
        self.run_plot_script();

        // 这一段持有 viewer 的可变借用：更新 + 渲染 + present 必须连续完成，
        // 中间不能插入其它借用路径。
        {
            let Some(viewer) = self.viewer.as_mut() else {
                return;
            };
            viewer.update(time);
            // 缓动结束的那一帧记录最终视点高度，验收日志据此断言缩放确实生效。
            if self.wheel_easing && !viewer.zoom_is_easing() {
                self.wheel_easing = false;
                let eye = match viewer.mode() {
                    SceneMode::Plane => viewer.plane_camera.height,
                    SceneMode::Globe => viewer.globe_camera.altitude(),
                };
                log::info!("scripted wheel glide settled at eye {eye:.0} m");
            }

            // 无 surface 的 viewer 无法上屏。独立宿主总会创建 surface，所以这里
            // 缺失属于编程错误（不是可恢复的运行状态），记 error 后放弃本帧。
            // 放弃本帧时 `frame_index` 已经自增，但截图/退出判定都在后面，因此
            // 不会把“没画出来的一帧”算作完成。
            let Some(surface) = viewer.gpu.surface.as_ref() else {
                log::error!("the standalone host has no surface to present to");
                return;
            };
            // 交换链的每种状态都要单独处理：Suboptimal 仍然可以画（先画再用新
            // 配置重配），Outdated/Lost 必须重配并且放弃本帧（旧纹理不可用），
            // Timeout/Occluded 只是暂时没得画，Validation 说明用法有 bug。
            let surface_frame = match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) => frame,
                wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                    log::warn!("suboptimal surface, reconfiguring");
                    viewer.gpu.reconfigure();
                    frame
                }
                wgpu::CurrentSurfaceTexture::Timeout => {
                    log::warn!("surface timeout");
                    return;
                }
                wgpu::CurrentSurfaceTexture::Occluded => {
                    return;
                }
                wgpu::CurrentSurfaceTexture::Outdated => {
                    log::warn!("surface outdated, reconfiguring");
                    viewer.gpu.reconfigure();
                    return;
                }
                wgpu::CurrentSurfaceTexture::Lost => {
                    log::warn!("surface lost, reconfiguring");
                    viewer.gpu.reconfigure();
                    return;
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    log::error!("surface validation error");
                    return;
                }
            };
            let view = surface_frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            viewer.render_to_view(&view);
            // `pre_present_notify` 必须在 `present` 之前调用：它告诉窗口系统
            // “这一帧即将上屏”，便于合成器安排帧节奏（低延迟路径依赖它）。
            window.pre_present_notify();
            viewer.gpu.queue.present(surface_frame);
        }

        // 截图策略：先满足最小帧数，再短暂等待可见的“精确”瓦片，避免 PNG 里
        // 只有根级兜底图。两种模式共用一个门控：2D 等精确网格，3D 等四叉树叶
        // （否则拍到的是 layer-0 世界地图）。12 s 兜底超时让坏掉或很慢的瓦片源
        // 不会把整次运行挂住。
        //
        // 判定顺序有意如此：先算 `min_frames_done`（纯配置比较），再计算较贵的
        // `screenshot_ready`（要读瓦片/MVT 状态），避免每帧都做后者。
        let min_frames_done = self.config.frames == 0 || self.frame_index >= self.config.frames;
        let screenshot_ready = {
            let Some(viewer) = self.viewer.as_ref() else {
                return;
            };
            // 启用 MVT 时还要等可见矢量瓦片到齐，否则 PNG 拍到的是空叠加层。
            // `settled` 表示“当前可视集合已全部到齐且没有在途请求”。
            let mvt_ready = viewer.mvt.as_ref().is_none_or(|mvt| mvt.settled());
            (viewer.tiles.ready_for_screenshot() && mvt_ready)
                || now.duration_since(self.started) >= Duration::from_secs(12)
        };
        // `screenshot_taken` 在成功和失败后都会置位：截图只尝试一次，失败也不
        // 无限重试（否则会一帧一张 PNG 地写坏掉的目标）。
        if self.config.screenshot.is_some()
            && !self.screenshot_taken
            && min_frames_done
            && screenshot_ready
        {
            if let Some(path) = self.config.screenshot.clone()
                && let Some(viewer) = self.viewer.as_ref()
            {
                match screenshot::capture(
                    &viewer.gpu,
                    &viewer.renderer,
                    &viewer.plot,
                    &viewer.icons,
                    &viewer.globe,
                    viewer.mode,
                    viewer.plot_copies(),
                    &path,
                ) {
                    Ok(path) => {
                        println!("screenshot: {}", path.display());
                        log::info!("screenshot: {}", path.display());
                    }
                    Err(error) => {
                        log::error!("screenshot failed: {error}");
                        eprintln!("screenshot failed: {error}");
                    }
                }
            }
            // 成功时同时写 stdout 与日志，失败时同时写 stderr 与日志：验收脚本
            // 可能只看其中一种输出。
            self.screenshot_taken = true;
        }

        // 退出条件：截图已完成，或（没配截图且）达到帧数上限。两个分支都先打
        // 汇总再退出，保证基准输出完整。
        if self.screenshot_taken
            || (self.config.screenshot.is_none()
                && self.config.frames > 0
                && self.frame_index >= self.config.frames)
        {
            self.log_summary();
            event_loop.exit();
            return;
        }

        // HUD 每 500 ms 刷新一次；另外前 3 帧强制刷新，这样即使只跑
        // `--frames 3` 的截图任务，标题里也有真实的 FPS 读数。
        let title_elapsed = now.duration_since(self.title_timer);
        if title_elapsed >= Duration::from_millis(500) || self.frame_index <= 3 {
            let avg_ms = self.frame_stats.average_window();
            // 还没有样本时不写标题：`1000/0` 会得到 inf，窗口标题会显示 "inf FPS"。
            if avg_ms > 0.0 {
                let fps = 1000.0 / avg_ms;
                let title = self.current_hud(fps, avg_ms);
                self.update_title(title.clone());
                // 短任务把标题也打进日志，方便无人值守时把标题内容纳入产物。
                if self.config.frames <= 3 && self.frame_index <= 3 {
                    log::info!("window title: {title:?}");
                }
                self.title_timer = now;
            }
        }
        // 周期日志（1 s）：比 HUD 详细，包含瓦片层数、顶点数、重建耗时等，
        // 用于排查“卡在哪一步”。
        if now.duration_since(self.log_timer) >= Duration::from_secs(1) {
            let avg_ms = self.frame_stats.average_window();
            let fps = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };
            if let Some(viewer) = self.viewer.as_ref() {
                let (layers, pending) = (viewer.tiles.used_layers(), viewer.tiles.pending());
                let mvt_line = viewer
                    .mvt
                    .as_ref()
                    .map(|mvt| {
                        format!(
                            "{}/{}t {}f {}e",
                            mvt.stats.resident_tiles,
                            mvt.stats.desired_tiles,
                            mvt.stats.features,
                            mvt.stats.errors
                        )
                    })
                    .unwrap_or_else(|| "off".to_string());
                match viewer.mode {
                    SceneMode::Plane => log::info!(
                        "fps={:.1} frame={:.2} ms mode={} tiles={} (exact {}, fallback {}) z={} layers={}/64 pending={} mvt={mvt_line} title={:?}",
                        fps,
                        avg_ms,
                        viewer.mode.label(),
                        viewer.plane.stats.visible_tiles,
                        viewer.plane.stats.exact_tiles,
                        viewer.plane.stats.fallback_tiles,
                        viewer.plane.stats.target_z,
                        layers,
                        pending,
                        self.last_title
                    ),
                    SceneMode::Globe => {
                        let globe = viewer.globe.stats;
                        log::info!(
                            "fps={:.1} frame={:.2} ms mode={} tiles={} (exact {}, fallback {}) z={} layers={}/64 pending={} verts={} indices={} rebuild={:.2} ms changed={} draws={} mvt={mvt_line} title={:?}",
                            fps,
                            avg_ms,
                            viewer.mode.label(),
                            globe.visible_tiles,
                            globe.exact_tiles,
                            globe.fallback_tiles,
                            globe.max_depth,
                            layers,
                            pending,
                            globe.vertices,
                            globe.indices,
                            globe.rebuild_ms,
                            globe.geometry_changed,
                            Renderer::draw_calls(
                                viewer.mode,
                                viewer.plot_copies(),
                                viewer.plot_draw_calls()
                            ),
                            self.last_title
                        );
                    }
                }
            }
            self.log_timer = now;
        }

        // 连续动画：请求下一帧。VSync 会通过 present 给上层节流（独立宿主用
        // `ControlFlow::Poll`，所以帧率由渲染耗时而非 60 Hz 定时器决定）。
        window.request_redraw();
    }

    /// 处理一次键盘输入。
    ///
    /// 只响应“刚按下”的键：松开与自动重复（`event.repeat`）都被丢弃，否则按住
    /// Tab 会在一帧内来回切换模式、按住 Ctrl+Z 会一次撤空历史。
    ///
    /// 用物理键位（`physical_key`）而不是逻辑字符：这样在非英文键盘布局下
    /// Tab/Delete/Esc 依然有效。Ctrl+Z 需要同时检查修饰键状态。
    ///
    /// 返回值不是错误，而是“viewer 是否消费了该键”：Esc 有优先语义——先清选择，
    /// 没有选择时才退出程序。
    ///
    /// 参数：
    /// * `event_loop`：仅在 Esc 退出时需要，用来请求事件循环结束；
    /// * `event`：winit 的键盘事件，只读取 `state`、`repeat`、`physical_key`。
    fn handle_key(&mut self, event_loop: &ActiveEventLoop, event: winit::event::KeyEvent) {
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        // 未绑定的键返回 `None`，直接忽略（不阻拦窗口管理器的其它快捷键）。
        // 键位选择：Tab 切模式；1/2 直接选平面/地球；Delete 与 Backspace 等价
        // （笔记本键盘常没有独立 Delete）；Ctrl+Z 撤销；Esc 分级处理。
        let key = match event.physical_key {
            PhysicalKey::Code(KeyCode::Tab) => Some(ViewerKey::Tab),
            PhysicalKey::Code(KeyCode::Digit1) => Some(ViewerKey::Plane),
            PhysicalKey::Code(KeyCode::Digit2) => Some(ViewerKey::Globe),
            PhysicalKey::Code(KeyCode::Delete) | PhysicalKey::Code(KeyCode::Backspace) => {
                Some(ViewerKey::Delete)
            }
            PhysicalKey::Code(KeyCode::KeyZ) if self.modifiers.control_key() => {
                Some(ViewerKey::Undo)
            }
            PhysicalKey::Code(KeyCode::Escape) => Some(ViewerKey::Escape),
            _ => None,
        };
        let Some(key) = key else {
            return;
        };
        let handled = self
            .viewer
            .as_mut()
            .map(|viewer| viewer.key_down(key))
            .unwrap_or(false);
        match key {
            // Esc 先清标绘选择；没有可清的（`handled == false`）才和以前一样退出。
            // 这条“两级语义”让 Esc 既能当“取消选择”，又保留原来的退出习惯。
            ViewerKey::Escape if !handled => {
                self.log_summary();
                event_loop.exit();
            }
            ViewerKey::Escape => {
                log::info!("plot: selection cleared (Esc)");
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            // 其它按键已经改变了场景（模式/删除/撤销），请求一帧让改动立刻可见。
            _ => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        }
    }
}

/// `winit` 0.30 的回调接口：窗口生命周期与输入都以 trait 方法的形式进入。
///
/// 这些方法都在事件循环线程上调用，因此可以安全地做阻塞操作（创建 GPU 设备、
/// 离屏回读）——它们本来就会暂停事件分发。
impl ApplicationHandler for App {
    /// 事件循环恢复（应用启动或从挂起回来）时创建窗口与 viewer。
    ///
    /// 已初始化则直接返回：`resumed` 在某些平台上会被多次触发，重复创建会泄漏
    /// 一整套 GPU 资源并让旧窗口收不到事件。
    ///
    /// 初始化失败无法继续——没有 viewer 就没有任何可渲染内容——所以记录错误、
    /// 打印到 stderr 并退出事件循环，让进程以正常的“运行结束”路径收尾（而不是
    /// panic）。
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        if let Err(error) = self.initialize(event_loop) {
            log::error!("initialization failed: {error}");
            eprintln!("ew_gis initialization failed: {error}");
            event_loop.exit();
            return;
        }
        // 初始化完成立刻请求第一帧，避免等待下一次外部事件才出画面。
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// 分发窗口事件。
    ///
    /// 第一件事是校验 `window_id`：winit 0.30 可能在同一个事件循环里分派多个
    /// 窗口的事件，属于别的窗口的事件必须丢弃，否则会把别处的光标坐标当成自己的。
    ///
    /// 各分支的行为约定：
    ///
    /// * `CloseRequested`：打印汇总后退出（用户的正常关闭）；
    /// * `Resized` / `ScaleFactorChanged`：重配 surface 与离屏目标。0 尺寸直接
    ///   忽略——那通常是窗口最小化，wgpu 不接受 0 尺寸纹理；
    /// * `ModifiersChanged`：同步 Shift 给 viewer（框选与反选需要）；
    /// * `MouseWheel`：把线/像素增量统一成“格”，锚定在当前光标处；
    /// * `RedrawRequested`：整帧绘制入口。
    ///
    /// 其余事件（焦点、IME、触摸等）目前不参与交互，落到 `_ => {}`。
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if window.id() != window_id {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                self.log_summary();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                // 最小化会带来 0x0；此时既不能重配 surface（校验错误）也不能
                // 请求重绘，直接等下一次有效尺寸。恢复时会再收到一次非零尺寸。
                if size.width == 0 || size.height == 0 {
                    return;
                }
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.resize(size.width, size.height);
                }
                // 重配之后必须立刻画一帧：否则窗口会停留在旧尺寸的画面，
                // 直到下一次输入事件才刷新。
                window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                // DPI 变化后 `inner_size` 才是新的物理像素尺寸，事件本身不带
                // 新尺寸，所以需要主动读一次。viewer 内部用物理像素工作，
                // 因此这里不需要再乘缩放因子。
                let size = window.inner_size();
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.resize(size.width, size.height);
                }
                window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.handle_key(event_loop, event);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                // 修饰键状态只缓存不重绘：Shift 本身不改变画面，它影响的是
                // 下一次按下时走框选还是平移。
                self.modifiers = modifiers.state();
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.set_shift(self.modifiers.shift_key());
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // 移动只更新光标并转发；拖拽/悬停是否变化由 viewer 决定。
                self.pointer_moved(position);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                // 未知按键（前进/后退等）跳过整个事件，也不请求重绘：
                // 它们不应该在画面上产生任何可见效果。
                if let Some(button) = Self::pointer_button_of(button) {
                    self.pointer_button(state, button);
                    window.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // 触控板给的是像素增量，鼠标滚轮给的是“行”；除以 60 把像素
                // 换算成大致等价的一格，让两种设备的手感接近。
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => (position.y / 60.0) as f32,
                };
                if let Some(viewer) = self.viewer.as_mut() {
                    // 2D 缩放锚定在指针处：光标下的点保持不动，放大某个目标时
                    // 它不会向窗口中心漂移。没有光标（尚未收到 CursorMoved）时
                    // 退回视口中心。
                    let cursor = self
                        .cursor
                        .map(|position| [position.x as f32, position.y as f32])
                        .unwrap_or([
                            self.config.width as f32 * 0.5,
                            self.config.height as f32 * 0.5,
                        ]);
                    viewer.wheel_at(amount, cursor);
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                self.draw_frame(event_loop);
            }
            _ => {}
        }
    }

    /// 在事件队列即将空转时请求下一帧，维持连续动画。
    ///
    /// `ControlFlow::Poll` 下这个方法会被反复调用；用 `exit_logged` 作为开关，
    /// 退出判定之后不再请求重绘，避免多画一帧覆盖掉已经呈现的结果。
    ///
    /// 这是“连续动画”的唯一驱动点：所有输入分支也会请求重绘，但即使没有任何
    /// 输入（例如脚本化运行），这里仍会保证帧率持续。
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if self.window.is_some() && !self.exit_logged {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 输入翻译层的单元测试：不创建窗口、不接触 GPU，只验证纯函数映射。
    /// 更重的渲染/交互测试在 `viewer` 的 `#[ignore]` 用例里。
    ///
    /// 之所以只测这个映射：它是宿主里唯一不依赖 GPU/窗口的逻辑，其余路径都在
    /// `draw_frame` 与事件回调中，需要真实设备才能覆盖。
    ///
    /// 断言内容：只有左/中/右三个“相机手势”键会映射到 viewer，其余（浏览器式
    /// 前进/后退、侧键）必须返回 `None`，否则误触会打断正在进行的拖拽。
    #[test]
    fn only_camera_buttons_map_to_the_viewer() {
        assert_eq!(
            App::pointer_button_of(MouseButton::Left),
            Some(PointerButton::Left)
        );
        assert_eq!(
            App::pointer_button_of(MouseButton::Middle),
            Some(PointerButton::Middle)
        );
        assert_eq!(
            App::pointer_button_of(MouseButton::Right),
            Some(PointerButton::Right)
        );
        assert_eq!(App::pointer_button_of(MouseButton::Back), None);
        assert_eq!(App::pointer_button_of(MouseButton::Forward), None);
    }
}
