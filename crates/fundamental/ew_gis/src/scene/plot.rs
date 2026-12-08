//! 批量矢量标绘模块：点标记、折线、多边形填充、圆与扇区。
//!
//! 本模块负责把一份地理坐标描述（[`DemoShapes`]）投影到当前场景模式的
//! 渲染空间，并组织成三个 GPU 批次。同一份描述既能画在 2D 平面
//! （[`SceneMode::Plane`]），也能画在 3D 地球（[`SceneMode::Globe`]）上，
//! 区别只在于 [`Projector`] 采用的投影方式：
//!
//! * `Plane`：以固定演示锚点 [`DEMO_CENTER_LON`]/[`DEMO_CENTER_LAT`] 为原点
//!   的等距圆柱平面，单位是米；所有顶点的 `z` 恒为 0，因为瓦片平面
//!   本身就是严格共面的。
//! * `Globe`：与地球网格使用同一椭球（[`Ellipsoid`]）的绝对 WGS84 ECEF
//!   坐标，并沿法线抬高数百米（见 [`LIFT_FILL_M`] 等常量），确保叠加层
//!   不会输掉与球壳的深度测试。
//!
//! ## 三个批次与重建策略
//!
//! 整个叠加层恰好是三个 GPU 批次：
//! * `fill` —— 三角形填充（[`PlotVertex`]）；
//! * `lines` —— 实例化屏幕空间线段（[`PlotLineInstance`]）；
//! * `points` —— 实例化点四边形（[`PlotPointInstance`]）。
//!
//! 因此一次完整绘制只有三次 draw call。几何只在以下情况重建：场景模式
//! 或参考椭球变化、文档被编辑（选择、拖拽、删除、撤销）。相机运动只
//! 重写每帧共享的 [`PlotCamera`] uniform，与地球网格的策略一致；这避免
//! 了平移/旋转时重新三角化，也是 [`PlotScene::update`] 不接收相机参数
//! 的原因。
//!
//! ## 曲率与 3D 抬升
//!
//! 平面三角形无法贴合椭球面，因此填充在*地理空间*中用
//! `FILL_RADIAL_STEPS` 层同心环细分，长线段则按 `MAX_CHORD_M` 米一段
//! 切分；这样演示数据（半径约 250 km）的最大弦高约 100 m。三层分别
//! 抬高 [`LIFT_FILL_M`] / [`LIFT_LINE_M`] / [`LIFT_POINT_M`] 米，代价是
//! 在最低允许轨道高度环绕时最多产生同样量级的视差；该高度下这种尺寸
//! 的图形本就在屏幕外，因此暂不实现更密的屏幕空间自适应细分。
//!
//! ## 文档、选择与编辑
//!
//! [`PlotDocument`] 持有编辑数据（[`DemoShapes`]）、每个图形的稳定
//! [`ShapeId`]、当前选择以及撤销栈。每次编辑（拖拽、删除）都是演示规模
//! 的整文档快照，既便宜又不会让并行的 id 表失去同步。渲染几何完全由
//! 文档重建（三次 draw call，演示数据约 0.3–0.5 ms）；拾取与拖拽坐标
//! 换算位于 [`crate::scene::pick`]，从不接触 GPU。
//!
//! ## 子模块组织
//!
//! 图元类型各自放在独立子模块（`point`、`line`、`area`……），本文件
//! 只保留枚举分派、文档模型、几何生成与场景资源管理。这样新增一种
//! 图元时只需扩展 [`PlotElement`] 与若干 `match`，不会让几何代码继续
//! 膨胀。
//!
//! ## 不变量
//!
//! * `elements` 中每个元素的 `id` 唯一，且与 `index` 中的下标一致；
//! * `hierarchy` 中不存在环，深度不超过 [`MAX_HIERARCHY_DEPTH`]；
//! * `selection` 只包含 `elements` 中存在的 id；
//! * 任何编辑都必须最终置位 `dirty`，否则 GPU 批次会过期。
//!
//! ## 数值与边界约定
//!
//! 本模块的所有几何量都使用 `f64` 计算、`f32` 上传 GPU，因此必须
//! 清楚每一步的精度边界：
//!
//! * 经纬度以度为单位，写回文档前归一化到 `[-180, 180)`；
//! * 平面坐标以米为单位，锚定在演示中心，数值量级约 10^7；
//! * ECEF 坐标量级约 6.4×10^6 米，f32 在该量级的分辨率约 0.5 米；
//! * 深度偏置是裁剪空间比例，典型值 10^-7–10^-3；
//! * 像素尺寸（点直径、线宽、图案间距）始终是屏幕空间量，不随缩放
//!   改变。
//!
//! 边界条件：
//!
//! * 空环/空路径返回空批次，不产生 draw call；
//! * 少于 2 点的线、少于 3 点的面在渲染阶段被跳过；
//! * 删除顶点时线/箭头/曲线保底 2 点、面积/搜索区域保底 3 点；
//! * 层级深度上限 8，超过时拒绝挂接而不是截断；
//! * 撤销栈上限 64，超过时丢弃最旧条目；
//! * 图像图案只保留一个活动槽位，新图案覆盖旧图案。
//!
//! 这些边界与渲染、拾取、撤销三处共享；修改任何一条都需要同步更新
//! 对应的单元测试，否则行为会在不同路径间不一致。

// ---------------------------------------------------------------------------
// 依赖导入
// ---------------------------------------------------------------------------
// 标准库：哈希容器提供期望 O(1) 的元素索引与业务 id 查找；`size_of`
// 用于计算上传到 GPU 的缓冲区字节数，避免手写与结构体布局脱节的常量。
use std::collections::{HashMap, HashSet};
use std::mem::size_of;

// 第三方：`bytemuck` 让顶点结构体可以安全零拷贝转换为字节切片，
// `glam` 提供矩阵、向量与平移变换。
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

// crate 内部：GPU 资源创建、相机参数、地理投影工具与场景模式。
use crate::gpu::GpuContext;
use crate::math::camera::{GlobeView, PlaneCamera};
use crate::math::geo::{
    EARTH_CIRCUMFERENCE, Ellipsoid, distance_m, lonlat_to_plane, plane_to_lonlat, sphere_offset,
};
use crate::scene::SceneMode;
use crate::scene::icons::demo_altitude;

// ---------------------------------------------------------------------------
// 子模块与公开导出
// ---------------------------------------------------------------------------
// 每种图元独占一个文件，便于单独维护样式、几何采样与命中测试。本文件
// 通过枚举和 `match` 做静态分派，避免热路径上的动态派发开销。
/// 圆弧图元（圆心、半径、起止角度）。
pub mod arc;
/// 多边形/环面积图元。
pub mod area;
/// 箭头图元（折线轮廓加箭头头部）。
pub mod arrow;
/// 曲线图元（贝塞尔/基数样条，开链或闭合）。
pub mod curve;
/// 所有图元共用的状态与 trait 定义。
pub mod element;
/// 椭圆图元。
pub mod ellipse;
/// 宿主业务 id 的类型别名与语义。
pub use element::BusinessId;

/// Visibility overrides keyed by the host business id.
///
/// The mask is intentionally separate from [`ElementCommon::visible`]: the
/// control tree can hide/show elements without destroying the element's own
/// visibility state, and elements without a business id are never affected.
#[derive(Clone, Debug, Default)]
pub struct BusinessVisibilityMask {
    hidden: HashSet<BusinessId>,
    revision: u64,
}

impl BusinessVisibilityMask {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_revision(revision: u64) -> Self {
        Self {
            hidden: HashSet::new(),
            revision,
        }
    }

    pub fn hide(&mut self, business_id: &BusinessId) {
        if self.hidden.insert(business_id.clone()) {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn show(&mut self, business_id: &BusinessId) {
        if self.hidden.remove(business_id) {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn clear(&mut self) {
        if !self.hidden.is_empty() {
            self.hidden.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn is_visible(&self, business_id: Option<&BusinessId>) -> bool {
        business_id.is_none_or(|business_id| !self.hidden.contains(business_id))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn hidden_count(&self) -> usize {
        self.hidden.len()
    }
}
/// 图标图元（纹理/字形）。
pub mod icon;
/// 图标位图/字形资源。
pub mod icon_atlas;
pub mod icon_image;
/// 位图填充图案。
pub mod image_pattern;
/// 标签图元。
pub mod label;
/// 图层、分组与混合模式。
pub mod layers;
/// 折线图元。
pub mod line;
/// 点标记图元。
pub mod point;
/// 矩形图元。
pub mod rectangle;
/// 搜索区域图元（多边形/平行带/扇区/聚类圆）。
pub mod search_area;
/// 扇区图元（圆或环形扇区）。
pub mod sector;

// 统一重导出常用类型，调用方通常只需 `use crate::scene::plot::*`。
pub use arc::ArcElement;
pub use area::AreaElement;
pub use arrow::{ArrowElement, ArrowHead};
pub use curve::{CurveElement, CurveKind};
pub use element::{
    CommonStyle, DashStyle, Element, ElementCommon, ElementId, ElementKind, Emphasis, FillStyle,
    LabelMode, LabelRow, LabelSpec,
};
pub use ellipse::EllipseElement;
pub use ew_gis_icons::IconAssetId;
pub use icon::IconElement;
pub use image_pattern::{ImagePattern, ImagePatternId};
pub use label::LabelElement;
pub use layers::{BlendMode, Group, GroupId, Layer, LayerId, Layers};
pub use line::{LineArrow, LineElement};
pub use point::{PointElement, PointShape};
pub use rectangle::RectangleElement;
pub use search_area::{SearchAreaElement, SearchAreaKind};
pub use sector::SectorElement;

/// 元素层级树允许的最大深度（根到叶的父边数量上限）。
///
/// 该上限同时用于两处：
/// * [`PlotDocument::set_parent`] 拒绝会让子树超深的挂接；
/// * 可见性与启用状态向上遍历时作为防御性截止条件，避免损坏的
///   索引导致死循环。
///
/// 取 8 是产品约束：更深的层级在 UI 上无法有效展示，环检测与
/// 级联遍历的成本也会随深度线性上升。
pub const MAX_HIERARCHY_DEPTH: usize = 8;

/// 建立父子关系失败的原因。
///
/// 层级只影响显示与级联可见性，不改变元素的绝对经纬度几何；所有
/// 校验都在写入前完成，因此返回错误时文档保持原状。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HierarchyError {
    /// 子元素或父元素在文档中不存在。
    NotFound,
    /// 试图把元素挂到它自己名下。
    SelfParent,
    /// 挂接会形成环：候选父元素是当前元素的后代。
    Cycle,
    /// 挂接后的深度超过 [`MAX_HIERARCHY_DEPTH`]。
    TooDeep,
}

/// 折线/多边形顶点编辑失败的原因。
///
/// 顶点编辑只对具有显式控制点的图元（线、面积、箭头、曲线、搜索
/// 区域）开放；其他图元返回 [`VertexEditError::WrongKind`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexEditError {
    /// 目标元素不存在（id 已失效或从未分配）。
    NotFound,
    /// 图元种类不支持顶点编辑。
    WrongKind,
    /// 下标越界（允许追加到 `len` 位置，但不允许更远）。
    IndexOutOfBounds,
    /// 删除后顶点数会低于该图元的最小值（线 2、面积 3）。
    TooFewVertices,
}

/// 一批元素 id 如何合并进当前选择集。
///
/// 选择集是 `HashSet<ElementId>`，因此三种模式都不保证顺序；
/// 需要稳定顺序时应遍历 [`PlotDocument::elements`] 过滤。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    /// 清空原选择，只保留本批存在的 id。
    Replace,
    /// 在原有选择上追加（已选中的保持不变）。
    Add,
    /// 对每个 id 取反：已选则移除，未选则加入。
    Toggle,
}

/// 一次元素级撤销步骤。
///
/// 只克隆事务真正触及的元素，`before` 与 `after` 按 id 一一对应；
/// 因此修改一个元素的样式或顶点不会快照整个场景。`after` 在提交时
/// 才从文档读取，保证记录的是最终状态而不是中间状态。
#[derive(Clone, Debug)]
struct ElementEdit {
    /// 编辑前各元素的克隆，撤销时按 id 写回。
    before: Vec<PlotElement>,
    /// 编辑后各元素的克隆，重做时按 id 写回。
    after: Vec<PlotElement>,
}

/// 作为单个撤销步骤的一批元素增删。
///
/// 除了元素本身，还要记录父 id 与业务 id 映射这些“平行表”：撤销
/// 新增时要一并删除业务键，撤销删除时要恢复父链，否则 id 索引会
/// 与文档内容脱节。
#[derive(Clone, Debug)]
struct ElementSetEdit {
    /// 被添加或删除的元素快照（顺序与创建顺序一致）。
    elements: Vec<PlotElement>,
    /// 每个元素在操作时的父元素，`None` 表示根。
    parents: Vec<(ElementId, Option<ElementId>)>,
    /// 元素携带的业务 id 映射，撤销/重做时按需恢复。
    business: Vec<(BusinessId, ElementId)>,
    /// 操作前的选择集，撤销时恢复。
    selection_before: Vec<ElementId>,
    /// 操作后的选择集，重做时恢复。
    selection_after: Vec<ElementId>,
    /// `true` 表示这是一次新增，`false` 表示一次删除。
    added: bool,
}

/// 分组/取消分组的一次撤销步骤。
///
/// 分组既写元素的 `groups` 列表，也写 [`Layers`] 的分组表，因此
/// `before`/`after` 保存成员的完整克隆，撤销时整组回滚。
#[derive(Clone, Debug)]
struct GroupEdit {
    /// 被创建或删除的分组定义。
    group: Group,
    /// 操作前各成员的克隆。
    before: Vec<PlotElement>,
    /// 操作后各成员的克隆。
    after: Vec<PlotElement>,
    /// 操作前的选择集。
    selection_before: Vec<ElementId>,
    /// 操作后的选择集。
    selection_after: Vec<ElementId>,
    /// `true` 表示建组，`false` 表示拆组。
    added: bool,
}

/// 元素撤销栈中的一条命令。
///
/// 三种变体对应三类可撤销操作：属性/顶点修改、批量增删、分组变化。
/// 枚举而不是 trait 对象，保证撤销/重做可以精确恢复而不依赖虚调用。
#[derive(Clone, Debug)]
enum ElementCommand {
    /// 单元素或少量元素的属性/几何修改。
    Modified(ElementEdit),
    /// 一批元素的新增或删除。
    Set(ElementSetEdit),
    /// 分组或取消分组。
    Group(GroupEdit),
}

/// 父子关系索引，同时维护正向与反向两张表。
///
/// `parent` 支持 O(1) 向上查找，`children` 支持 O(1) 取得直接子节点；
/// 两者必须同步更新（[`Self::detach`] / [`Self::attach`] 封装了这一步），
/// 否则 `roots` 与 `descendants` 会给出不一致的结果。
#[derive(Clone, Debug, Default)]
struct ElementHierarchy {
    /// 子元素 id -> 父元素 id。
    parent: HashMap<ElementId, ElementId>,
    /// 父元素 id -> 直接子元素列表（按挂接顺序）。
    children: HashMap<ElementId, Vec<ElementId>>,
}

impl ElementHierarchy {
    /// 清空整棵层级树。
    ///
    /// 用于文档整体替换或 [`PlotDocument::clear_document`]；调用方负责
    /// 同时清空选择集，否则选择里会残留已不存在的 id。
    fn clear(&mut self) {
        // 两张表必须同时清空：只清 parent 会让 children 留下无法到达的
        // 子节点，后续 roots/descendants 会读到不一致的树。
        self.parent.clear();
        self.children.clear();
    }

    /// 把 `child` 从当前父节点上摘下。
    ///
    /// 若摘除后旧父节点的子表为空，会顺手删除该空表，避免 `children`
    /// 中堆积空 `Vec`（长时间编辑后可能积累大量空条目）。时间复杂度
    /// O(子节点数)，因为需要线性扫描兄弟列表。
    fn detach(&mut self, child: ElementId) {
        // 先摘父链，再在旧父的子表里删除自己；若子表变空就整表删除，
        // 避免长时间编辑后 children 里堆积大量空 Vec。
        if let Some(old_parent) = self.parent.remove(&child)
            && let Some(children) = self.children.get_mut(&old_parent)
        {
            children.retain(|candidate| *candidate != child);
            if children.is_empty() {
                self.children.remove(&old_parent);
            }
        }
    }

    /// 把 `child` 挂到 `parent` 名下。
    ///
    /// 只写索引，不做环检测或深度校验；调用方 [`PlotDocument::set_parent`]
    /// 必须先验证，否则可能写出带环的树。
    fn attach(&mut self, child: ElementId, parent: ElementId) {
        self.parent.insert(child, parent);
        self.children.entry(parent).or_default().push(child);
    }

    /// 返回 `id` 的整棵子树（不含 `id` 本身）。
    ///
    /// 使用显式栈做迭代深度优先遍历，避免深树递归爆栈；结果顺序为
    /// “先访问的父节点在前、同一父节点的子节点按挂接顺序”，但不保证
    /// 全局稳定。复杂度 O(子树大小)。
    fn descendants(&self, id: ElementId) -> Vec<ElementId> {
        // 显式栈而不是递归：层级上限虽然是 8，但 descendants 也用于
        // 删除级联，迭代实现不会因未来放宽上限而爆栈。
        let mut result = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if let Some(children) = self.children.get(&current) {
                for child in children {
                    result.push(*child);
                    stack.push(*child);
                }
            }
        }
        result
    }

    /// 计算 `id` 到根的父边数量。
    ///
    /// 循环带 [`MAX_HIERARCHY_DEPTH`] 截止：即使索引被外部破坏，也
    /// 不会无限循环。复杂度 O(深度)。
    fn depth(&self, mut id: ElementId) -> usize {
        // 循环带 MAX_HIERARCHY_DEPTH 截止：正常情况下深度由 set_parent
        // 保证，这个判断只用于防御损坏的索引。
        let mut depth = 0;
        while let Some(parent) = self.parent.get(&id) {
            depth += 1;
            id = *parent;
            if depth > MAX_HIERARCHY_DEPTH {
                break;
            }
        }
        depth
    }

    /// 计算 `id` 子树的最大相对深度（`id` 自身为 0）。
    ///
    /// 与 [`Self::depth`] 配合，在挂接前判断“新父深度 + 子树深度”
    /// 是否超限。复杂度 O(子树大小)。
    fn subtree_depth(&self, id: ElementId) -> usize {
        // 迭代求最大相对深度；max_depth 初始为 0，空子树返回 0。
        let mut max_depth = 0;
        let mut stack = vec![(id, 0usize)];
        while let Some((current, depth)) = stack.pop() {
            max_depth = max_depth.max(depth);
            if let Some(children) = self.children.get(&current) {
                for child in children {
                    stack.push((*child, depth + 1));
                }
            }
        }
        max_depth
    }
}

/// 一个可编辑的图元。
///
/// 枚举只是存储槽：每种类型保留自己的结构体与文件，文档因此可以
/// 保存混合列表，而不必在热路径三角化时做 `dyn` 分派。所有通用
/// 状态（id、图层、组、样式）都放在 `ElementCommon` 中，通过
/// [`Element`] trait 统一访问。
#[derive(Clone, Debug)]
pub enum PlotElement {
    /// 点标记。
    Point(PointElement),
    /// 折线。
    Line(LineElement),
    /// 多边形/环面积。
    Area(AreaElement),
    /// 箭头。
    Arrow(ArrowElement),
    /// 矩形。
    Rectangle(RectangleElement),
    /// 椭圆。
    Ellipse(EllipseElement),
    /// 圆弧。
    Arc(ArcElement),
    /// 曲线。
    Curve(CurveElement),
    /// 搜索区域。
    SearchArea(SearchAreaElement),
    /// 扇区。
    Sector(SectorElement),
    /// 图标。
    Icon(IconElement),
    /// 标签。
    Label(LabelElement),
}

/// 把枚举分派到具体图元的公共状态访问器。
///
/// 这些方法在样式/几何批量操作中调用频繁，`match` 会被编译器优化
/// 成跳转表；相比 `dyn Element` 省去虚调用与指针间接。
impl Element for PlotElement {
    /// 只读访问图元的公共状态（id、图层、组、可见性、样式等）。
    fn common(&self) -> &ElementCommon {
        match self {
            Self::Point(element) => element.common(),
            Self::Line(element) => element.common(),
            Self::Area(element) => element.common(),
            Self::Arrow(element) => element.common(),
            Self::Rectangle(element) => element.common(),
            Self::Ellipse(element) => element.common(),
            Self::Arc(element) => element.common(),
            Self::Curve(element) => element.common(),
            Self::SearchArea(element) => element.common(),
            Self::Sector(element) => element.common(),
            Self::Icon(element) => element.common(),
            Self::Label(element) => element.common(),
        }
    }

    /// 可变访问图元的公共状态；调用方修改后需自行把文档标记为脏。
    fn common_mut(&mut self) -> &mut ElementCommon {
        match self {
            Self::Point(element) => element.common_mut(),
            Self::Line(element) => element.common_mut(),
            Self::Area(element) => element.common_mut(),
            Self::Arrow(element) => element.common_mut(),
            Self::Rectangle(element) => element.common_mut(),
            Self::Ellipse(element) => element.common_mut(),
            Self::Arc(element) => element.common_mut(),
            Self::Curve(element) => element.common_mut(),
            Self::SearchArea(element) => element.common_mut(),
            Self::Sector(element) => element.common_mut(),
            Self::Icon(element) => element.common_mut(),
            Self::Label(element) => element.common_mut(),
        }
    }

    /// 返回图元种类，用于绘制阶段排序与顶点编辑的能力判断。
    fn kind(&self) -> ElementKind {
        match self {
            Self::Point(element) => element.kind(),
            Self::Line(element) => element.kind(),
            Self::Area(element) => element.kind(),
            Self::Arrow(element) => element.kind(),
            Self::Rectangle(element) => element.kind(),
            Self::Ellipse(element) => element.kind(),
            Self::Arc(element) => element.kind(),
            Self::Curve(element) => element.kind(),
            Self::SearchArea(element) => element.kind(),
            Self::Sector(element) => element.kind(),
            Self::Icon(element) => element.kind(),
            Self::Label(element) => element.kind(),
        }
    }
}

impl PlotElement {
    /// 标签锚点：标签相对哪个经纬度定位。
    ///
    /// 点/图标/标签返回自身位置，面积返回环的中心，线返回折线的中点
    /// 位置；不支持标签的图元返回 `None`。锚点始终是地理坐标，标签
    /// 的屏幕偏移由 `LabelSpec::offset_px` 另行控制。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        match self {
            Self::Point(element) => Some(element.position()),
            Self::Icon(element) => Some(element.position()),
            Self::Label(element) => Some(element.position()),
            Self::Line(element) => element.label_anchor(),
            Self::Area(element) => element.label_anchor(),
            Self::Arrow(element) => element.label_anchor(),
            Self::Rectangle(element) => element.label_anchor(),
            Self::Ellipse(element) => element.label_anchor(),
            Self::Arc(element) => element.label_anchor(),
            Self::Curve(element) => element.label_anchor(),
            Self::SearchArea(element) => element.label_anchor(),
            Self::Sector(element) => element.label_anchor(),
        }
    }

    /// 经纬度包围盒 `[lon_min, lat_min, lon_max, lat_max]`，用于框选。
    ///
    /// 点、图标和标签退化为单点（最小等于最大）；线/面积等按所有顶点
    /// 求极值。`None` 表示该图元没有可用的几何（例如空环）。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        match self {
            Self::Point(element) => {
                let [lon, lat] = element.position();
                Some([lon, lat, lon, lat])
            }
            Self::Line(element) => element.bounds(),
            Self::Area(element) => element.bounds(),
            Self::Arrow(element) => element.bounds(),
            Self::Rectangle(element) => element.bounds(),
            Self::Ellipse(element) => element.bounds(),
            Self::Arc(element) => element.bounds(),
            Self::Curve(element) => element.bounds(),
            Self::SearchArea(element) => element.bounds(),
            Self::Sector(element) => element.bounds(),
            Self::Icon(element) => {
                let [lon, lat] = element.position();
                Some([lon, lat, lon, lat])
            }
            Self::Label(element) => {
                let [lon, lat] = element.position();
                Some([lon, lat, lon, lat])
            }
        }
    }

    /// 按经纬度增量平移整个图元。
    ///
    /// 点与扇区只移动锚点，折线/面积移动每个顶点；经度在写入时统一
    /// 归一化到 `[-180, 180)`，因此跨越对经线的图形不会被画成绕地球
    /// 一圈。调用方负责在批量操作后把文档标记为脏。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        match self {
            Self::Point(element) => element.translate(dlon, dlat),
            Self::Line(element) => element.translate(dlon, dlat),
            Self::Area(element) => element.translate(dlon, dlat),
            Self::Arrow(element) => element.translate(dlon, dlat),
            Self::Rectangle(element) => element.translate(dlon, dlat),
            Self::Ellipse(element) => element.translate(dlon, dlat),
            Self::Arc(element) => element.translate(dlon, dlat),
            Self::Curve(element) => element.translate(dlon, dlat),
            Self::SearchArea(element) => element.translate(dlon, dlat),
            Self::Sector(element) => element.translate(dlon, dlat),
            Self::Icon(element) => element.translate(dlon, dlat),
            Self::Label(element) => element.translate(dlon, dlat),
        }
    }
}

/// 演示数据组的几何中心。
///
/// 取在两个默认视角（2D 中心 120E 30N、3D 子相机 110E 25N）之间，
/// 这样不移动相机也能同时看到全部形状；同时它也是 2D 平面的渲染
/// 锚点（[`Projector::anchor`]）。
pub const DEMO_CENTER_LON: f64 = 115.0;
/// 演示数据中心的纬度（度）。
pub const DEMO_CENTER_LAT: f64 = 27.5;
/// 演示点标记数量（20 × 10 的抖动网格）。
pub const DEMO_POINT_COUNT: usize = 200;
/// 演示折线的屏幕线宽（像素）。
pub const DEMO_LINE_WIDTH_PX: f32 = 3.0;
/// 演示圆的半径（米）。
pub const DEMO_CIRCLE_RADIUS_M: f64 = 200_000.0;
/// 演示扇区的半径（米）。
pub const DEMO_SECTOR_RADIUS_M: f64 = 250_000.0;
/// 演示扇区的起始方位角（度，正东为 0、逆时针为正）。
pub const DEMO_SECTOR_START_DEG: f64 = 30.0;
/// 演示扇区的结束方位角（度）。
pub const DEMO_SECTOR_END_DEG: f64 = 120.0;

/// 整圆填充的角向采样数。
///
/// 72 段对应每 5° 一段，在演示半径下弦高只有几十米；再密会显著
/// 增加顶点数而对画质几乎没有帮助。
const CIRCLE_SEGMENTS: usize = 32;
/// 每个填充扇的同心环层数。
///
/// 单层扇形在 250 km 半径处的弦高约 800 m，三层可降到约 100 m；
/// 这是“曲面贴合度 vs 顶点数”的折中，也是 [`LIFT_FILL_M`] 取值的
/// 依据。
const FILL_RADIAL_STEPS: usize = 3;
/// 球面上单段线允许的最大弦长（米），超过则继续细分。
///
/// 40 km 的弦在 WGS84 上产生的弦高只有几米，足以让线段看起来贴着
/// 椭球；同时在演示数据规模下不会让线段实例数失控。
const MAX_CHORD_M: f64 = 40_000.0;

/// 三个标绘图层在椭球面之上的米制抬升量。
///
/// 抬升量比最深弦高（约 100 m）大，又远小于图标叠加层的高度，从而：
/// * 填充、线、点之间按固定次序获得稳定的深度优先级；
/// * 不会把后绘制的图标遮掉。
///
/// 在球面模式下沿法线抬升，平面模式下该参数被忽略（`z` 恒为 0）。
const LIFT_FILL_M: f64 = 250.0;
/// 线段层的抬升量（米），保证描边压在填充之上。
const LIFT_LINE_M: f64 = 320.0;
/// 点标记层的抬升量（米），保证点不被线或填充遮挡。
const LIFT_POINT_M: f64 = 420.0;

/// 2D 裁剪空间深度偏置的下界。
///
/// 取值见 [`plane_depth_bias`]：太小会被浮点舍入吃掉，太大会把图标
/// 叠加层顶掉。
const PLANE_BIAS_MIN: f32 = 2.5e-7;
/// 2D 深度偏置的上界。
const PLANE_BIAS_MAX: f32 = 5.0e-7;
/// 填充/线/点三层之间递进的偏置步长。
const PLANE_BIAS_STEP: f32 = 3.0e-7;
/// 3D 裁剪空间的深度偏置，依次对应填充、线、点。
///
/// 顺序保证越靠上的层越“近”，从而压住下一层。这里用常数裁剪偏置
/// 而不是米制偏移：裁剪偏置随距离缩放，在 9,000 km 视高下（一个
/// f32 深度步长对应数公里地面）仍能让 250 m 的抬升可见，近距离时
/// 又只相当于几米。
/// 3D 深度偏置数组本身。
const GLOBE_BIAS: [f32; 3] = [1.0e-3, 2.0e-3, 3.0e-3];

/// 一个实例化的点标记。
///
/// `center.xy` 是渲染空间位置，`center.z` 是深度；`center.w` 是以
/// 像素为单位的标记直径，因而任意缩放下屏幕尺寸恒定。`params.x`
/// 选择形状（`0` 圆盘、`1` 方块、`2` 菱形），让同一条管线覆盖三种
/// 样式，无需额外 draw call。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotPointInstance {
    /// `xy` 为位置、`z` 为深度、`w` 为像素直径。
    pub center: [f32; 4],
    /// RGBA 颜色（已乘图层不透明度）。
    pub color: [f32; 4],
    /// `x` 为形状编码，其余分量预留给后续样式。
    pub params: [f32; 4],
}

/// 一条实例化的屏幕空间线段。
///
/// `a.xyz`/`b.xyz` 是两端点的渲染空间位置，`a.w` 是半宽（像素），
/// 因此线宽不随缩放变化。`params` 携带虚线参数：`x` 为样式
/// （0 实线、1 虚线、2 点线），`y` 为虚线长度（米），`z` 为间隔
/// 长度（米），`w` 为沿折线累计的相位（米），使虚线跨越拐点连续。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotLineInstance {
    /// 起点：`xyz` 位置，`w` 为半宽（像素）。
    pub a: [f32; 4],
    /// 终点：`xyz` 位置，`w` 保留为 0。
    pub b: [f32; 4],
    /// RGBA 颜色（已乘图层不透明度）。
    pub color: [f32; 4],
    /// 虚线样式、实线段长度、间隔长度与相位。
    pub params: [f32; 4],
}

/// 一个填充顶点。
///
/// 位置在渲染空间（平面米或 ECEF），颜色是逐顶点 RGBA；`params`
/// 描述填充图案：`x` 为样式（0 实心、1 斜线、2 交叉线、3 点阵），
/// `y` 为像素间距，`z` 为线宽/点半径（像素），`w` 为角度（弧度）。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotVertex {
    /// 渲染空间位置。
    pub position: [f32; 3],
    /// 逐顶点 RGBA 颜色（渐变填充靠它插值）。
    pub color: [f32; 4],
    /// 填充图案参数，布局见结构体文档。
    pub params: [f32; 4],
    /// 图像填充的图集/纹理坐标；图案样式不使用。
    pub uv: [f32; 2],
}

/// 一帧标绘几何的统计计数。
///
/// 供日志、性能面板与测试断言使用；所有字段都是只读快照，重建时
/// 整体覆盖。
#[derive(Clone, Copy, Debug, Default)]
pub struct PlotStats {
    /// 点标记实例数。
    pub points: usize,
    /// 线段实例数。
    pub segments: usize,
    /// 填充三角形数。
    pub fill_triangles: usize,
    /// 填充顶点数（恒为三角形数的 3 倍）。
    pub fill_vertices: usize,
    /// 自启动以来完成的重建次数。
    pub rebuilds: u64,
    /// 最近一次重建的 CPU 耗时（毫秒），包含三角化与缓冲区上传。
    pub rebuild_ms: f64,
    /// 累计缓冲区重新分配次数；容量足够时重建不应增加它。
    pub buffer_reallocs: u64,
    /// 元素几何缓存命中次数。
    pub cache_hits: u64,
    /// 元素几何缓存未命中次数。
    pub cache_misses: u64,
    /// `rebuild_ms` 中纯三角化部分的耗时（不含缓冲区分配/上传）。
    pub tessellate_ms: f64,
}

/// 三个标绘管线共享的逐帧输入。
///
/// 相机运动只更新这个结构体对应的 uniform，不触发几何重建。
pub struct PlotCamera {
    /// 视图投影矩阵（相机矩阵或平面模式的平移后矩阵）。
    pub view_proj: Mat4,
    /// 视点位置（3D 相对坐标/2D 平面坐标），用于着色器的距离衰减。
    pub eye: [f32; 3],
    /// 视口尺寸（物理像素）。
    pub screen: [f32; 2],
    /// 裁剪空间深度偏置，依次对应填充、线、点。
    pub depth_bias: [f32; 3],
}

/// 一个以地理坐标编辑的点标记。
#[derive(Clone, Copy, Debug)]
pub struct GeoPoint {
    /// 经度（度）。
    pub lon: f64,
    /// 纬度（度）。
    pub lat: f64,
    /// 标记直径（像素），屏幕上恒定。
    pub size_px: f32,
    /// RGBA 颜色。
    pub color: [f32; 4],
}

/// 一条以地理坐标编辑的开放折线。
#[derive(Clone, Debug)]
pub struct GeoPolyline {
    /// 顶点经纬度序列，至少 2 个点才会被绘制。
    pub points: Vec<[f64; 2]>,
    /// 屏幕线宽（像素）。
    pub width_px: f32,
    /// RGBA 颜色。
    pub color: [f32; 4],
}

/// 一个带描边的填充多边形，以地理环编辑。
///
/// 环不要求首尾重复：几何生成会在描边阶段自动闭合。填充使用
/// 奇偶规则（[`point_in_ring`]），因此自相交环按奇偶区域填充。
#[derive(Clone, Debug)]
pub struct GeoPolygon {
    /// 外环经纬度序列（不重复首点）。
    pub ring: Vec<[f64; 2]>,
    /// 填充 RGBA。
    pub fill: [f32; 4],
    /// 描边 RGBA。
    pub stroke: [f32; 4],
    /// 描边宽度（像素）。
    pub width_px: f32,
}

/// 一个圆或扇区：地理中心、米制半径与角度扫描范围。
///
/// `start = 0, end = 360` 表示整圆；角度以正东为 0、逆时针为正。
/// 侧边（两条半径）只在非整圆时绘制。
#[derive(Clone, Copy, Debug)]
pub struct GeoSector {
    /// 圆心经度（度）。
    pub lon: f64,
    /// 圆心纬度（度）。
    pub lat: f64,
    /// 半径（米）。
    pub radius_m: f64,
    /// 起始方位角（度）。
    pub start_deg: f64,
    /// 结束方位角（度）。
    pub end_deg: f64,
    /// 填充 RGBA。
    pub fill: [f32; 4],
    /// 描边 RGBA。
    pub stroke: [f32; 4],
    /// 描边宽度（像素）。
    pub width_px: f32,
}

impl GeoSector {
    /// 判断扫描角是否接近整圆。
    ///
    /// 用 `>= 359.999` 而不是精确等于 360，容忍调用方传入的浮点误差；
    /// 整圆与扇区的几何闭包方式不同，这个判断决定是否补上两条半径。
    pub fn is_full_circle(&self) -> bool {
        (self.end_deg - self.start_deg).abs() >= 359.999
    }
}

/// 演示标绘组：一份完整的地理图形集合。
///
/// 与 GPU 构建解耦，便于未来战术叠加层传入自己的形状；
/// [`PlotGeometry::from_shapes`] 是唯一的纯形状入口。
#[derive(Clone, Debug)]
pub struct DemoShapes {
    /// 点标记。
    pub points: Vec<GeoPoint>,
    /// 开放折线。
    pub polylines: Vec<GeoPolyline>,
    /// 填充多边形。
    pub polygons: Vec<GeoPolygon>,
    /// 圆与扇区。
    pub sectors: Vec<GeoSector>,
}

impl DemoShapes {
    /// 构造默认演示数据：200 个抖动点、一条波浪折线、一个不规则多边形、
    /// 一个整圆和一个 30°–120° 扇区。
    /// 实现说明：演示数据按固定顺序构造，点/线/面/扇区的数量与位置
    /// 都由常量与哈希决定，因此截图基线可以逐像素比较。
    pub fn demo() -> Self {
        Self {
            points: demo_points(),
            polylines: vec![demo_polyline()],
            polygons: vec![demo_polygon()],
            sectors: vec![
                // 200 km 圆：整圆扫描就是圆盘情形，不需要两条半径。
                // 200 km 圆：整圆扫描即圆盘情形。
                GeoSector {
                    lon: DEMO_CENTER_LON + 4.0,
                    lat: DEMO_CENTER_LAT + 2.7,
                    radius_m: DEMO_CIRCLE_RADIUS_M,
                    start_deg: 0.0,
                    end_deg: 360.0,
                    fill: [0.20, 0.95, 0.75, 0.22],
                    stroke: [0.38, 1.00, 0.86, 0.95],
                    width_px: 2.0,
                },
                // 30°–120° 的扇区：非整圆，描边会补上两条径向边。
                // 30°–120° 的扇区。
                GeoSector {
                    lon: DEMO_CENTER_LON + 2.2,
                    lat: DEMO_CENTER_LAT - 3.8,
                    radius_m: DEMO_SECTOR_RADIUS_M,
                    start_deg: DEMO_SECTOR_START_DEG,
                    end_deg: DEMO_SECTOR_END_DEG,
                    fill: [0.62, 0.55, 1.00, 0.26],
                    stroke: [0.82, 0.76, 1.00, 0.95],
                    width_px: 2.0,
                },
            ],
        }
    }

    /// 空文档：不含任何形状。
    ///
    /// 测试通常从这里构造文档，再按需推入精确的形状，避免演示数据
    /// 影响断言。
    /// 实现说明：不预分配容量，空文档不产生任何隐藏分配。
    pub fn empty() -> Self {
        // 空文档不分配任何形状向量容量，避免测试 fixture 产生隐藏分配。
        Self {
            points: Vec::new(),
            polylines: Vec::new(),
            polygons: Vec::new(),
            sectors: Vec::new(),
        }
    }

    /// 各类型的形状数量，顺序与 [`ShapeKind::ALL`] 一致。
    // 计数顺序必须与 ShapeKind::ALL 一致，否则序号空间会错位。
    pub fn counts(&self) -> [usize; ShapeKind::COUNT] {
        [
            self.points.len(),
            self.polylines.len(),
            self.polygons.len(),
            self.sectors.len(),
        ]
    }
}

impl Default for DemoShapes {
    /// 默认构造等价于 [`Self::empty`]，避免 `Default` 悄悄带入演示数据。
    fn default() -> Self {
        Self::empty()
    }
}

/// 一个已标绘形状的稳定标识。
///
/// id 在文档创建时一次性分配，之后永不复用；因此选择或拖拽目标
/// 不会因为兄弟形状被删除、编辑被撤销而悄悄指向另一个形状。id 只
/// 在文档内部唯一，跨文档没有意义。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeId(u64);

impl ShapeId {
    /// 返回原始 `u64`，用于日志与脚本化选择（例如 CLI 的序号选择）。
    // raw 只暴露数值，不实现 Deref，防止调用方误把 id 当普通 u64 运算。
    pub fn raw(self) -> u64 {
        self.0
    }
}

/// 四种矢量图层，顺序即拾取优先级：点 > 线 > 面。
///
/// 该顺序也用于文档中按类型分表的槽位编号（[`Self::slot`]），以及
/// 绘制时的种类相位（`kind().phase()`），保证同层内点总是压在线和
/// 面之上。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShapeKind {
    /// 点标记。
    Point,
    /// 折线。
    Polyline,
    /// 多边形。
    Polygon,
    /// 圆/扇区。
    Sector,
}

impl ShapeKind {
    /// 类型数量，同时是各分表的长度。
    pub const COUNT: usize = 4;
    /// 拾取优先级顺序：靠前的类型在距离相同时优先命中。
    pub const ALL: [ShapeKind; Self::COUNT] = [
        ShapeKind::Point,
        ShapeKind::Polyline,
        ShapeKind::Polygon,
        ShapeKind::Sector,
    ];

    /// 映射到文档分表下标，同时作为拾取优先级序号。
    pub fn slot(self) -> usize {
        match self {
            ShapeKind::Point => 0,
            ShapeKind::Polyline => 1,
            ShapeKind::Polygon => 2,
            ShapeKind::Sector => 3,
        }
    }

    /// 日志/调试用的英文类型名（保持稳定，便于脚本 grep）。
    // label 返回稳定英文名，用于日志与脚本匹配，不做本地化。
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Point => "point",
            ShapeKind::Polyline => "polyline",
            ShapeKind::Polygon => "polygon",
            ShapeKind::Sector => "sector",
        }
    }
}

/// 形状在 [`DemoShapes`] 编辑向量中的位置。
///
/// 索引是“当前”位置：删除中间元素后，后面的索引会前移，因此它
/// 只适合一次性使用，不适合长期缓存；长期引用请用 [`ShapeId`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeRef {
    /// 所属类型。
    pub kind: ShapeKind,
    /// 在该类型向量中的下标。
    pub index: usize,
}

impl ShapeRef {
    /// 构造一个新的位置引用。
    pub fn new(kind: ShapeKind, index: usize) -> Self {
        Self { kind, index }
    }
}

/// 从文档中摘出的单个形状：拖拽或脚本化编辑的载荷。
///
/// 枚举与 [`DemoShapes`] 的四个向量一一对应，保证复制/翻译时不会
/// 丢失类型信息。
#[derive(Clone, Debug)]
pub enum ShapeData {
    /// 点。
    Point(GeoPoint),
    /// 折线。
    Polyline(GeoPolyline),
    /// 多边形。
    Polygon(GeoPolygon),
    /// 扇区。
    Sector(GeoSector),
}

impl ShapeData {
    /// 返回形状所属类型。
    // kind 是 match 分派，复杂度 O(1)，不分配。
    pub fn kind(&self) -> ShapeKind {
        match self {
            ShapeData::Point(_) => ShapeKind::Point,
            ShapeData::Polyline(_) => ShapeKind::Polyline,
            ShapeData::Polygon(_) => ShapeKind::Polygon,
            ShapeData::Sector(_) => ShapeKind::Sector,
        }
    }

    /// 按地理增量平移形状的每个坐标。
    ///
    /// 点与扇区移动锚点，折线/多边形移动所有顶点。经度只在最后归一化
    /// 到 `[-180, 180)`，因此一次小拖拽不会把坐标改变整整一圈；纬度对
    /// 扇区做了 `[-90, 90]` 截断，避免极区锚点越界。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        match self {
            ShapeData::Point(point) => {
                point.lon = normalize_lon(point.lon + dlon);
                point.lat += dlat;
            }
            ShapeData::Polyline(polyline) => translate_path(&mut polyline.points, dlon, dlat),
            ShapeData::Polygon(polygon) => translate_path(&mut polygon.ring, dlon, dlat),
            ShapeData::Sector(sector) => {
                sector.lon = normalize_lon(sector.lon + dlon);
                sector.lat = (sector.lat + dlat).clamp(-90.0, 90.0);
            }
        }
    }
}

/// 选择高亮颜色：文档自身的颜色保留在几何中，选中的形状改染这些值。
pub const SELECT_STROKE: [f32; 4] = [1.00, 0.88, 0.36, 1.00];
/// 选中面积的填充色。
pub const SELECT_FILL: [f32; 4] = [1.00, 0.80, 0.28, 0.42];
/// 选中点的标记色。
pub const SELECT_POINT: [f32; 4] = [1.00, 0.95, 0.66, 1.00];
/// 清晰高亮下方的宽而半透明的光晕（线与面积轮廓）。
/// 光晕颜色本身。
pub const SELECT_GLOW: [f32; 4] = [1.00, 0.82, 0.30, 0.30];
/// 选中点标记的光晕环直径倍率。
const SELECT_POINT_HALO_SCALE: f32 = 2.6;
/// 选中点标记本体的放大倍率。
const SELECT_POINT_SCALE: f32 = 1.35;
/// 选中线条在原始线宽上的加宽量（像素）。
const SELECT_WIDTH_BONUS_PX: f32 = 2.5;
/// 选中光晕在原始线宽上的加宽量（像素）。
const SELECT_GLOW_BONUS_PX: f32 = 6.0;

/// 撤销栈深度上限。
///
/// 每个条目是一份整文档快照；演示文档最多几百 KB，限制深度可以
/// 保证长时间编辑会话的内存占用有上界。到达上限后丢弃最旧条目。
pub const UNDO_DEPTH: usize = 64;

/// 整文档快照：撤销单元，也是拖拽起点。
///
/// 保存形状、id 表与选择。图层、分组和元素属于编辑元数据而非一次
/// “编辑”，因此暂不进入快照（P1 保持旧形状撤销行为逐字节一致）。
#[derive(Clone, Debug)]
pub struct PlotSnapshot {
    /// 形状数据（点/线/面/扇区）。
    shapes: DemoShapes,
    /// 每种形状的 id 表，与形状向量按下标对齐。
    ids: [Vec<ShapeId>; ShapeKind::COUNT],
    /// 快照时的选择，撤销时一并恢复。
    selected: Option<ShapeId>,
}

/// 元素、图层与绘制顺序。
///
/// 旧的 [`DemoShapes`] 存储仍是演示形状的编辑目标（拖拽、删除、
/// 撤销）；元素是第二套独立的编辑存储：每个元素携带图层、任意数量
/// 的分组、自己的 `enabled`/`visible` 标志以及可选标签。
///
/// 渲染按绘制顺序遍历两套存储，因此没有元素的文档行为与旧版本完全
/// 一致。两套存储共享同一个 [`Layers`]，图层顺序统一决定先后。
impl PlotDocument {
    /// 只读访问图层表。
    ///
    /// 图层包含顺序、可见性、混合模式与不透明度；修改需要
    /// [`Self::layers_mut`] 并在之后调用 [`Self::touch`]。
    pub fn layers(&self) -> &Layers {
        // 图层表是只读借用，不触发脏标记；修改需要 layers_mut + touch。
        &self.layers
    }

    /// Business-id visibility overrides owned by the control tree.
    pub fn business_visibility(&self) -> &BusinessVisibilityMask {
        &self.business_visibility
    }

    /// Replace the business-id visibility mask and schedule a geometry
    /// rebuild. This is transient presentation state and is not added to the
    /// document undo history.
    pub fn set_business_visibility(&mut self, mask: BusinessVisibilityMask) -> bool {
        if self.business_visibility.revision() == mask.revision() {
            return false;
        }
        self.business_visibility = mask;
        self.touch();
        true
    }

    /// 可变访问图层表。
    ///
    /// 直接改表不会自动标记文档为脏；调用方修改后必须调用
    /// [`Self::touch`]，否则下一帧不会重建几何（图层可见性影响绘制
    /// 列表）。
    pub fn layers_mut(&mut self) -> &mut Layers {
        &mut self.layers
    }

    /// 只读访问元素列表（顺序即插入顺序，不是绘制顺序）。
    ///
    /// 绘制顺序请用 [`Self::draw_order`] 或 [`Self::draw_list`]。
    pub fn elements(&self) -> &[PlotElement] {
        &self.elements
    }

    /// 用编码后的图片字节替换文档当前的活动图像图案。
    ///
    /// 支持 `image` crate 能解码的任意格式；解码失败或尺寸校验失败
    /// 时返回 `None`，文档保持不变。成功时返回活动图案 id（当前恒为
    /// 0，见 [`Self::add_image_pattern_rgba`]）。
    /// 实现说明：解码失败时直接返回 `None`，现有图案保持不变。
    pub fn add_image_pattern(&mut self, bytes: &[u8]) -> Option<ImagePatternId> {
        // 解码失败直接返回 None，不修改现有图案，保证“失败无副作用”。
        let image = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (width, height) = image.dimensions();
        self.add_image_pattern_rgba(width, height, image.into_raw())
    }

    /// 用 RGBA8 像素替换文档的活动图像图案。
    ///
    /// 一个文档只持有一张活动位图，因此所有 [`FillStyle::Image`] 都
    /// 解析到同一张 GPU 纹理；再次添加会替换旧图案并返回同一个 id。
    ///
    /// 参数：`width`/`height` 为像素尺寸，`rgba` 为长度恰为
    /// `width * height * 4` 的像素数据。尺寸或长度非法时返回 `None`。
    pub fn add_image_pattern_rgba(
        &mut self,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Option<ImagePatternId> {
        // 单槽位设计：清空再插入，任何旧的 FillStyle::Image 都会指向
        // 新图案。id 固定为 0，避免调用方持有过期 id。
        let pattern = ImagePattern::from_rgba(width, height, rgba)?;
        // GPU 填充通道每帧只上传一张活动纹理；保持单槽可以让每个
        // `FillStyle::Image` 的引用都没有歧义，新图案直接覆盖旧图案。
        let id = ImagePatternId(0);
        self.image_patterns.clear();
        self.image_patterns.insert(id, pattern);
        // Replacement can change image-fill UVs/material revision; rebuild the
        // plot geometry and let PlotScene invalidate its element cache.
        self.dirty = true;
        Some(id)
    }

    /// 按 id 查找活动图像图案。
    ///
    /// 目前文档只保留一个 id（0），因此除了该 id 之外都会返回 `None`；
    /// 保留通用查表接口是为了将来支持多图案时不必改调用方。
    /// 实现说明：如果将来支持多图案，只有这里的查表逻辑需要扩展。
    pub fn image_pattern(&self, id: ImagePatternId) -> Option<&ImagePattern> {
        self.image_patterns.get(&id)
    }

    /// 返回当前唯一的活动位图及其 id。
    ///
    /// `FillStyle::Image` 不直接持有像素，渲染时通过这个入口取纹理；
    /// 没有设置图案时返回 `None`，填充会退化为普通纯色。
    /// 实现说明：固定 id 0 让所有 `FillStyle::Image` 无需携带额外键。
    pub fn first_image_pattern(&self) -> Option<(ImagePatternId, &ImagePattern)> {
        self.image_patterns
            .get(&ImagePatternId(0))
            .map(|image| (ImagePatternId(0), image))
    }

    /// 按 id 查找元素，返回只读引用。
    ///
    /// 先通过 `index` 做 O(1) 定位，再访问 `elements`；id 不存在或索引
    /// 过期时返回 `None`。
    pub fn element(&self, id: ElementId) -> Option<&PlotElement> {
        // index 的值是 elements 的下标；删除后由 rebuild_index 统一修正。
        self.index
            .get(&id)
            .and_then(|index| self.elements.get(*index))
    }

    /// 按 id 查找元素，返回可变引用。
    ///
    /// 副作用：无论 id 是否存在都会把文档标记为脏。这是有意为之——
    /// 调用方拿到 `&mut` 后通常会修改样式或几何，而无法在借用结束时
    /// 自动感知修改；保守地置脏可以保证下次 [`PlotScene::update`] 一定
    /// 重建。
    pub fn element_mut(&mut self, id: ElementId) -> Option<&mut PlotElement> {
        self.dirty = true;
        let index = self.index.get(&id).copied()?;
        self.bump_element_revision(id);
        self.elements.get_mut(index)
    }

    /// Return the current geometry revision of an element.
    pub fn element_revision(&self, id: ElementId) -> u64 {
        self.element_revisions.get(&id).copied().unwrap_or(0)
    }

    /// Bump an element's geometry revision.
    fn bump_element_revision(&mut self, id: ElementId) -> u64 {
        self.next_element_revision = self.next_element_revision.wrapping_add(1).max(1);
        self.element_revisions
            .insert(id, self.next_element_revision);
        self.next_element_revision
    }

    /// 把元素追加到列表末尾并登记到 id 索引。
    ///
    /// 返回元素的 id（取自元素自身）。调用方必须保证 id 已由
    /// [`Self::allocate_element`] 分配且全局唯一，否则索引会被覆盖。
    /// 实现说明：先登记索引再 push，确保下标与元素一一对应。
    fn push_element(&mut self, element: PlotElement) -> ElementId {
        // 先写索引再 push：push 之后 len 才是新下标，顺序不能反。
        let id = element.id();
        self.index.insert(id, self.elements.len());
        self.elements.push(element);
        self.bump_element_revision(id);
        id
    }

    /// 根据当前 `elements` 重建 id -> 下标索引。
    ///
    /// 删除元素后下标会整体前移，无法逐个修正，只能 O(n) 重建；
    /// 这也是批量删除比批量插入略贵的原因。
    // 元素删除后下标整体前移，无法局部修正，只能 O(n) 重建。
    // 这也是批量删除比批量插入多一次线性扫描的原因。
    fn rebuild_index(&mut self) {
        self.index.clear();
        for (index, element) in self.elements.iter().enumerate() {
            self.index.insert(element.id(), index);
        }
    }

    /// 设置或清除 `child` 的父元素。
    ///
    /// 参数：`child` 为要挂接的元素，`parent` 为 `None` 时表示摘除父链。
    ///
    /// 返回：成功返回 `Ok(())`；元素不存在返回 [`HierarchyError::NotFound`]，
    /// 挂到自己返回 [`HierarchyError::SelfParent`]，会形成环返回
    /// [`HierarchyError::Cycle`]，超过 [`MAX_HIERARCHY_DEPTH`] 返回
    /// [`HierarchyError::TooDeep`]。
    ///
    /// 不变量：写入前完成全部校验，失败时层级与 `dirty` 都不变；树只影响
    /// 显示与级联可见性，子元素几何保持绝对经纬度。
    // 校验顺序很重要：先确认 child 存在，再处理 None（摘除），
    // 最后才检查 parent；这样摘除一个不存在的 child 也会报 NotFound。
    pub fn set_parent(
        &mut self,
        child: ElementId,
        parent: Option<ElementId>,
    ) -> Result<(), HierarchyError> {
        if self.element(child).is_none() {
            return Err(HierarchyError::NotFound);
        }
        let Some(parent) = parent else {
            self.hierarchy.detach(child);
            self.dirty = true;
            return Ok(());
        };
        if self.element(parent).is_none() {
            return Err(HierarchyError::NotFound);
        }
        if child == parent {
            return Err(HierarchyError::SelfParent);
        }
        // 从候选父节点向上走：若途中遇到 child，说明挂接会成环。
        // 从候选父节点向上走：若途中遇到 child，说明挂接会成环。
        let mut ancestor = Some(parent);
        let mut steps = 0;
        while let Some(current) = ancestor {
            if current == child {
                return Err(HierarchyError::Cycle);
            }
            steps += 1;
            if steps > MAX_HIERARCHY_DEPTH {
                return Err(HierarchyError::TooDeep);
            }
            ancestor = self.hierarchy.parent.get(&current).copied();
        }
        // 父深度加子树深度不能超过上限，否则整棵子树会超深。
        let new_depth = self.hierarchy.depth(parent) + 1;
        if new_depth + self.hierarchy.subtree_depth(child) > MAX_HIERARCHY_DEPTH {
            return Err(HierarchyError::TooDeep);
        }
        // 先摘除旧父链再挂接，避免留下悬空的 children 条目。
        self.hierarchy.detach(child);
        self.hierarchy.attach(child, parent);
        self.dirty = true;
        Ok(())
    }

    /// 返回元素的父元素 id；根元素返回 `None`。
    /// 实现说明：父链查询是 O(1)，不涉及子表。
    pub fn parent(&self, child: ElementId) -> Option<ElementId> {
        // parent 表只保存父 id，不保存子表引用；查询是 O(1)。
        self.hierarchy.parent.get(&child).copied()
    }

    /// 返回元素的直接子元素切片。
    ///
    /// 顺序是挂接顺序；没有子元素时返回空切片而不是 `Option`，方便
    /// 调用方直接迭代。
    pub fn children(&self, parent: ElementId) -> &[ElementId] {
        self.hierarchy
            .children
            .get(&parent)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// 返回元素的全部后代（不含自身），顺序见 [`ElementHierarchy::descendants`]。
    /// 实现说明：返回新 `Vec`，调用方可以安全地边遍历边删除。
    pub fn descendants(&self, parent: ElementId) -> Vec<ElementId> {
        self.hierarchy.descendants(parent)
    }

    /// 返回所有根元素（没有父元素的元素）。
    ///
    /// 顺序沿用 `elements` 的插入顺序；复杂度 O(n)，因为要逐个检查
    /// `parent` 表。
    /// 实现说明：根元素按插入顺序返回，便于 UI 稳定展示。
    pub fn roots(&self) -> Vec<ElementId> {
        // roots 需要扫描全部元素：没有父键即为根。复杂度 O(n)。
        self.elements
            .iter()
            .filter(|element| !self.hierarchy.parent.contains_key(&element.id()))
            .map(|element| element.id())
            .collect()
    }

    /// 判断元素按自身及所有祖先的图层/分组状态是否应当绘制。
    ///
    /// 可见性是沿父链逐级求与：任意一级的图层被隐藏、分组被隐藏或禁用、
    /// 元素自身 `visible == false` 都返回 `false`。遍历带
    /// [`MAX_HIERARCHY_DEPTH`] 截止，O(深度)。
    // 可见性沿父链逐级求与；任何一级隐藏都会短路返回，避免无谓的
    // 继续向上遍历。深度上限同时是防御损坏索引的死循环保护。
    pub fn is_effectively_visible(&self, id: ElementId) -> bool {
        let Some(element) = self.element(id) else {
            return false;
        };
        if !self.layers.is_drawable(element.common())
            || !self
                .business_visibility
                .is_visible(element.common().business.as_ref())
        {
            return false;
        }
        let mut ancestor = self.hierarchy.parent.get(&id).copied();
        let mut steps = 0;
        while let Some(parent) = ancestor {
            let Some(element) = self.element(parent) else {
                return false;
            };
            if !self.layers.is_drawable(element.common())
                || !self
                    .business_visibility
                    .is_visible(element.common().business.as_ref())
            {
                return false;
            }
            steps += 1;
            if steps > MAX_HIERARCHY_DEPTH {
                return false;
            }
            ancestor = self.hierarchy.parent.get(&parent).copied();
        }
        true
    }

    /// [`Self::is_effectively_visible`] 的内部版本，直接接收元素引用。
    ///
    /// 绘制排序时已经持有元素引用，走这个入口可以避免再次按 id 查表；
    /// 判断规则与公开版本完全一致。
    fn is_effectively_visible_element(&self, element: &PlotElement) -> bool {
        if !self.layers.is_drawable(element.common())
            || !self
                .business_visibility
                .is_visible(element.common().business.as_ref())
        {
            return false;
        }
        let mut ancestor = self.hierarchy.parent.get(&element.id()).copied();
        let mut steps = 0;
        while let Some(parent) = ancestor {
            let Some(parent_element) = self.element(parent) else {
                return false;
            };
            if !self.layers.is_drawable(parent_element.common())
                || !self
                    .business_visibility
                    .is_visible(parent_element.common().business.as_ref())
            {
                return false;
            }
            steps += 1;
            if steps > MAX_HIERARCHY_DEPTH {
                return false;
            }
            ancestor = self.hierarchy.parent.get(&parent).copied();
        }
        true
    }

    /// 判断元素按自身及祖先的 `enabled` 标志是否启用。
    ///
    /// 与可见性分开：`enabled` 表示业务上是否参与交互，`visible` 表示
    /// 是否绘制；两者任一为假都会让元素从绘制列表消失，但调用方可能
    /// 需要区分原因。
    /// 实现说明：`enabled` 与 `visible` 分别级联，但任一为假都不绘制。
    pub fn is_effectively_enabled(&self, id: ElementId) -> bool {
        // 这里没有深度上限判断，因为 set_parent 保证树无环且不超深；
        // 若外部破坏了索引，循环可能无法终止（见 set_parent 的校验）。
        let Some(element) = self.element(id) else {
            return false;
        };
        if !element.common().enabled {
            return false;
        }
        let mut ancestor = self.hierarchy.parent.get(&id).copied();
        while let Some(parent) = ancestor {
            let Some(element) = self.element(parent) else {
                return false;
            };
            if !element.common().enabled {
                return false;
            }
            ancestor = self.hierarchy.parent.get(&parent).copied();
        }
        true
    }

    /// 返回宿主业务 id 对应的元素。
    ///
    /// 业务 id 由 upsert 方法维护，与元素 id 不同：它允许宿主用稳定的
    /// 字符串键做插入或更新，而不必自己保存 [`ElementId`]。
    /// 实现说明：业务键是宿主可控的字符串，文档只负责映射到稳定 id。
    pub fn element_by_business(&self, business: impl AsRef<str>) -> Option<ElementId> {
        // 业务 id 用字符串借用查找，避免调用方为查询构造新 String。
        self.business.get(business.as_ref()).copied()
    }

    /// 删除一个元素及其全部后代。
    ///
    /// 返回是否真的删除了元素。删除前先收集后代集合，因此即使调用方
    /// 先删父再删子也不会重复记录撤销步骤；索引、选择、业务映射与层级
    /// 表会同步清理，整批删除记录为**一个**撤销步骤。
    // 删除父元素时先算后代集合再统一移除：如果边遍历边删，后代列表
    // 可能在遍历过程中被修改。整批删除只记录一个撤销步骤。
    pub fn remove_element(&mut self, id: ElementId) -> bool {
        if self.element(id).is_none() {
            return false;
        }
        // 先取选择快照：撤销删除时要恢复删除前的选择状态。
        let selection_before = self.selection_snapshot();
        let mut removed: HashSet<ElementId> = self.hierarchy.descendants(id).into_iter().collect();
        // 后代用 HashSet 去重，避免重复 id 导致重复克隆/重复计数。
        removed.insert(id);
        let removed_elements: Vec<PlotElement> = removed
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        self.elements
            // 一次性 retain 比逐个 remove 更便宜，也避免多次移动尾部元素。
            .retain(|element| !removed.contains(&element.id()));
        self.rebuild_index();
        self.selection.retain(|element| !removed.contains(element));
        self.business
            .retain(|_, element| !removed.contains(element));
        for removed_id in &removed {
            self.hierarchy.parent.remove(removed_id);
            self.hierarchy.children.remove(removed_id);
        }
        // 只有确实删掉了元素才记录撤销，空操作不应污染撤销栈。
        if !removed_elements.is_empty() {
            self.record_set_edit(removed_elements, false, selection_before);
        }
        self.dirty = true;
        true
    }

    /// 返回按绘制顺序排列的可见元素 id。
    ///
    /// 等价于 [`Self::draw_order`] 映射回 id；隐藏图层/分组、禁用元素
    /// 以及祖先不可见的元素都不会出现在结果中。
    /// 实现说明：结果已经过滤掉隐藏/禁用元素，可直接用于绘制或统计。
    pub fn visible_elements(&self) -> Vec<ElementId> {
        self.draw_list()
    }

    /// 按指定模式更新元素选择集。
    ///
    /// 不存在的 id 会被静默忽略，因此调用方可以放心传入可能过期的
    /// 选择集合；三种模式见 [`SelectionMode`]。
    ///
    /// 不变量：选择集只包含当前文档中存在的 id。复杂度 O(批次大小)，
    /// 过滤时需要先构造现存 id 集合。
    // 先过滤掉不存在的 id：宿主可能传入已删除元素的选择集合，
    // 这里选择静默忽略而不是报错，调用方无需先查询存在性。
    pub fn select_elements(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        mode: SelectionMode,
    ) {
        // 先构造现存 id 集合，避免对每个输入都线性扫描 elements。
        let existing: HashSet<ElementId> =
            self.elements.iter().map(|element| element.id()).collect();
        let incoming: Vec<ElementId> = ids.into_iter().filter(|id| existing.contains(id)).collect();
        match mode {
            SelectionMode::Replace => {
                self.selection.clear();
                self.selection.extend(incoming);
            }
            SelectionMode::Add => self.selection.extend(incoming),
            SelectionMode::Toggle => {
                for id in incoming {
                    if !self.selection.remove(&id) {
                        self.selection.insert(id);
                    }
                }
            }
        }
    }

    /// 返回当前选中的元素 id，顺序沿用 `elements` 的插入顺序。
    ///
    /// 选择本身是 `HashSet`，直接迭代顺序不稳定；这里通过扫描元素列表
    /// 得到确定顺序，方便测试与日志复现。
    pub fn selected_elements(&self) -> Vec<ElementId> {
        // 选择集是 HashSet，直接迭代顺序不稳定；扫描 elements 得到
        // 插入顺序，便于测试与日志复现。
        // 扫描 elements 而不是迭代 HashSet，保证输出顺序可复现。
        self.elements
            .iter()
            .filter(|element| self.selection.contains(&element.id()))
            .map(|element| element.id())
            .collect()
    }

    /// 把选择集复制成有序 `Vec`，用于撤销/重做时保存现场。
    ///
    /// 顺序来自 `HashSet` 的迭代顺序，不保证稳定，但仅用于整体恢复，
    /// 因此不影响语义。
    /// 实现说明：只用于撤销快照，顺序本身不重要。
    fn selection_snapshot(&self) -> Vec<ElementId> {
        self.selection.iter().copied().collect()
    }

    /// 判断元素是否在当前选择集中。
    pub fn is_element_selected(&self, id: ElementId) -> bool {
        // 只查哈希集合，O(1)。
        self.selection.contains(&id)
    }

    /// 清空元素选择（不影响形状选择）。
    ///
    /// 只改内存状态，不记录撤销步骤；选择变化不属于文档编辑。
    pub fn clear_element_selection(&mut self) {
        self.selection.clear();
    }

    /// 删除全部选中的元素，父元素被删时其后代也一并删除。
    ///
    /// 返回实际消失的元素数量（包含级联删除的后代）。逐个调用
    /// [`Self::remove_element`] 会各自记录撤销步骤；若需要一次撤销，
    /// 调用方应改用 [`Self::remove_elements`]。
    pub fn delete_selected_elements(&mut self) -> usize {
        // 先取快照再清空选择：remove_element 内部会读取当前选择来记录
        // 撤销步骤，顺序不能反。
        // 先清空选择再逐个删除：remove_element 会读取选择并记录快照。
        let selected: Vec<ElementId> = self.selection.iter().copied().collect();
        self.selection.clear();
        let before = self.elements.len();
        for id in selected {
            self.remove_element(id);
        }
        before - self.elements.len()
    }

    /// 复制一批元素并分配全新 id，返回新元素 id。
    ///
    /// `offset` 是经纬度平移量（度），零向量表示原地复制。
    ///
    /// 规则：
    /// * 父链只在父元素也位于本批复制集合内时保留，否则新元素成为根；
    /// * 业务 id 一律清空，避免与宿主的 upsert 键冲突；
    /// * 新元素成为当前选择，整批复制作一个撤销步骤。
    // 两阶段复制：先为所有源元素分配新 id 并建立映射，再逐个写入。
    // 这样复制子元素时一定能查到已复制父元素的新 id，与输入顺序无关。
    pub fn duplicate_elements(&mut self, ids: &[ElementId], offset: [f64; 2]) -> Vec<ElementId> {
        let wanted: HashSet<ElementId> = ids.iter().copied().collect();
        let sources: Vec<PlotElement> = self
            .elements
            .iter()
            .filter(|element| wanted.contains(&element.id()))
            .cloned()
            .collect();
        if sources.is_empty() {
            return Vec::new();
        }
        let selection_before = self.selection_snapshot();
        // 先为每个源元素分配新 id：两阶段映射保证复制子元素时父 id 已就绪。
        let mut mapping = HashMap::new();
        for element in &sources {
            mapping.insert(element.id(), self.allocate_element());
        }
        let mut created = Vec::with_capacity(sources.len());
        for mut element in sources {
            let old_id = element.id();
            let new_id = mapping[&old_id];
            element.common_mut().id = new_id;
            element.common_mut().business = None;
            // 只平移几何，不改样式；零增量时跳过以保持坐标逐位不变。
            if offset != [0.0, 0.0] {
                element.translate(offset[0], offset[1]);
            }
            let old_parent = self.hierarchy.parent.get(&old_id).copied();
            self.push_element(element);
            created.push(new_id);
            // 父不在此次复制集合中时，复制体作为根元素，不继承外部父链。
            if let Some(parent) = old_parent
                && let Some(mapped) = mapping.get(&parent).copied()
            {
                self.hierarchy.attach(new_id, mapped);
            }
        }
        self.selection.clear();
        self.selection.extend(created.iter().copied());
        let added: Vec<PlotElement> = created
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        self.record_set_edit(added, true, selection_before);
        self.dirty = true;
        created
    }

    /// 把当前选择复制到内部剪贴板，返回复制的元素数量。
    ///
    /// 剪贴板保存的是元素克隆而不是 id，因此源元素随后被删除也不会
    /// 影响粘贴结果。
    pub fn copy_selected(&mut self) -> usize {
        // 剪贴板保存克隆而不是 id：源元素被删除后仍可粘贴。
        // 只复制选中元素；剪贴板保留元素顺序，粘贴时按相同顺序创建。
        self.clipboard = self
            .elements
            .iter()
            .filter(|element| self.selection.contains(&element.id()))
            .cloned()
            .collect();
        self.clipboard.len()
    }

    /// 把剪贴板内容粘贴为全新元素，返回新元素 id。
    ///
    /// `offset` 为经纬度平移量。与复制相同，业务 id 被清空，父链只在
    /// 父元素也位于剪贴板中时重建。整次粘贴记录为一个撤销步骤。
    // 粘贴与复制的区别：父链可能指向剪贴板之外的元素。这里只在新 id
    // 空间内重建父链，指向外部的父会被丢弃，避免悬空引用。
    pub fn paste_clipboard(&mut self, offset: [f64; 2]) -> Vec<ElementId> {
        if self.clipboard.is_empty() {
            return Vec::new();
        }
        let selection_before = self.selection_snapshot();
        let sources = self.clipboard.clone();
        let mut mapping = HashMap::new();
        for element in &sources {
            mapping.insert(element.id(), self.allocate_element());
        }
        // 剪贴板元素可能来自不同父节点；先记录旧父链，再在新 id 空间里
        // 按映射恢复，避免把新元素挂到已被删除的旧 id 上。
        let old_parents: HashMap<ElementId, ElementId> = sources
            .iter()
            .filter_map(|element| {
                self.hierarchy
                    .parent
                    .get(&element.id())
                    .copied()
                    .map(|parent| (element.id(), parent))
            })
            .collect();
        let mut created = Vec::with_capacity(sources.len());
        for mut element in sources {
            let old_id = element.id();
            let new_id = mapping[&old_id];
            element.common_mut().id = new_id;
            element.common_mut().business = None;
            if offset != [0.0, 0.0] {
                element.translate(offset[0], offset[1]);
            }
            self.push_element(element);
            if let Some(parent) = old_parents.get(&old_id).copied()
                && let Some(mapped) = mapping.get(&parent).copied()
            {
                self.hierarchy.attach(new_id, mapped);
            }
            created.push(new_id);
        }
        self.selection.clear();
        self.selection.extend(created.iter().copied());
        let added: Vec<PlotElement> = created
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        self.record_set_edit(added, true, selection_before);
        self.dirty = true;
        created
    }

    /// 把给定元素放进一个新建的编辑分组。
    ///
    /// 返回新分组 id；没有任何有效元素时返回 `None`。
    ///
    /// 分组同时是可见性标签：隐藏分组会隐藏全部成员，因此建组会写入
    /// 每个成员的 `groups` 列表。整个操作记录为一个撤销步骤。
    // 先过滤不存在的 id，再建组；空集合直接返回 None，不创建空组。
    pub fn group_elements(&mut self, ids: &[ElementId]) -> Option<GroupId> {
        let existing: HashSet<ElementId> =
            self.elements.iter().map(|element| element.id()).collect();
        let valid: Vec<ElementId> = ids
            .iter()
            .copied()
            .filter(|id| existing.contains(id))
            .collect();
        if valid.is_empty() {
            return None;
        }
        let selection_before = self.selection_snapshot();
        let before: Vec<PlotElement> = valid
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        let group = self
            .layers
            // 分组名按现有数量递增，仅用于 UI 展示；重名不影响 id 唯一性。
            .add_group(format!("group {}", self.layers.groups().len() + 1));
        for id in valid {
            if let Some(element) = self.element_mut(id) {
                element.add_group(group);
            }
        }
        let after: Vec<PlotElement> = before
            .iter()
            .filter_map(|element| self.element(element.id()).cloned())
            .collect();
        if let Some(group_def) = self.layers.group(group).cloned() {
            self.record_group_edit(group_def, before, after, selection_before, true);
        }
        self.dirty = true;
        Some(group)
    }

    /// 从所有元素和图层分组表中移除指定分组。
    ///
    /// 返回被移出该分组的元素数量；分组不存在或没有成员时返回 0。
    /// 只删除分组关系，不删除元素本身。
    // 同时清理元素侧的 groups 列表与图层侧的分组定义；只做一侧会
    // 留下“孤儿分组”或“指向不存在分组的成员”。
    // 同时清理元素侧与图层侧；只做一侧会留下孤儿分组。
    pub fn ungroup_elements(&mut self, group: GroupId) -> usize {
        let selection_before = self.selection_snapshot();
        let before: Vec<PlotElement> = self
            .elements
            .iter()
            .filter(|element| element.groups().contains(&group))
            .cloned()
            .collect();
        if before.is_empty() {
            return 0;
        }
        let Some(group_def) = self.layers.group(group).cloned() else {
            return 0;
        };
        // 逐个元素 retain 分组 id；用长度变化统计真正受影响的元素数。
        let mut count = 0;
        for element in &mut self.elements {
            let prior = element.groups().len();
            element
                .common_mut()
                .groups
                .retain(|candidate| *candidate != group);
            if element.groups().len() != prior {
                count += 1;
            }
        }
        let after: Vec<PlotElement> = before
            .iter()
            .filter_map(|element| self.element(element.id()).cloned())
            .collect();
        self.layers.remove_group(group);
        self.record_group_edit(group_def, before, after, selection_before, false);
        self.dirty = true;
        count
    }

    /// 开始一个元素编辑事务，返回纳入事务的元素数量。
    ///
    /// 在事务期间修改样式/几何/顺序，随后调用
    /// [`Self::commit_element_edit`] 记录为**一个**撤销步骤；重复调用
    /// （已有未提交事务）返回 0。传入的 id 会先去重，不存在的 id 被
    /// 忽略。
    // 事务只保存 before 快照，after 在提交时再读，因此事务期间可以
    // 执行任意多次修改，最终仍只产生一个撤销步骤。
    pub fn begin_element_edit(&mut self, ids: impl IntoIterator<Item = ElementId>) -> usize {
        if self.pending_element_edit.is_some() {
            return 0;
        }
        let mut seen = HashSet::new();
        let mut before = Vec::new();
        for id in ids {
            // 去重，避免同一元素被快照两次导致 before/after 长度不一致。
            if seen.insert(id)
                && let Some(element) = self.element(id)
            {
                before.push(element.clone());
            }
        }
        if before.is_empty() {
            return 0;
        }
        let count = before.len();
        self.pending_element_edit = Some(before);
        count
    }

    /// 提交当前元素编辑事务，返回是否记录了撤销步骤。
    ///
    /// 从文档读取每个元素的最终状态作为 `after`；若某个元素在事务期间
    /// 被删除，则放弃整个事务并返回 `false`，避免产生无法回放的命令。
    /// 提交后清空重做栈并裁剪撤销深度到 [`UNDO_DEPTH`]。
    // 提交时逐个按 id 回读：元素可能在事务期间被删除，此时放弃整个
    // 事务，避免生成 before/after 长度不一致的命令。
    pub fn commit_element_edit(&mut self) -> bool {
        let Some(before) = self.pending_element_edit.take() else {
            return false;
        };
        let mut after = Vec::with_capacity(before.len());
        for element in &before {
            let Some(current) = self.element(element.id()) else {
                return false;
            };
            after.push(current.clone());
        }
        self.element_undo
            .push(ElementCommand::Modified(ElementEdit { before, after }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
        true
    }

    /// 放弃当前元素编辑事务，不记录任何撤销步骤。
    /// 实现说明：放弃事务不会回滚已经发生的修改；调用方若需要回滚，
    /// 应在事务内自行保存旧值或直接撤销。
    pub fn cancel_element_edit(&mut self) {
        self.pending_element_edit = None;
    }

    /// 撤销最近一次元素编辑，返回是否真的撤销了内容。
    ///
    /// 根据命令类型分别写回 `before`、反向应用批量增删或反向应用分组
    /// 变化；命令会移动到重做栈。撤销后强制置脏。
    // 撤销与重做都通过命令对象回放，而不是保存整文档快照；
    // 因此元素级历史与形状级历史互不影响。
    pub fn undo_element_edit(&mut self) -> bool {
        let Some(command) = self.element_undo.pop() else {
            return false;
        };
        match &command {
            ElementCommand::Modified(edit) => {
                for element in &edit.before {
                    if let Some(index) = self.index.get(&element.id()).copied() {
                        self.elements[index] = element.clone();
                        self.bump_element_revision(element.id());
                    }
                }
            }
            ElementCommand::Set(edit) => self.apply_set_edit(edit, true),
            ElementCommand::Group(edit) => self.apply_group_edit(edit, true),
        }
        self.element_redo.push(command);
        self.dirty = true;
        true
    }

    /// 重做最近一次被撤销的元素编辑，返回是否真的重做了内容。
    ///
    /// 与 [`Self::undo_element_edit`] 对称：写回 `after`，并把命令移回
    /// 撤销栈。重做后强制置脏。
    // 重做栈在每次新编辑后清空（见 record_*），这是标准的分支历史
    // 语义：一旦从过去分叉，旧的重做路径不再有效。
    /// 实现说明：重做栈只在撤销后非空；新编辑会清空它。
    pub fn redo_element_edit(&mut self) -> bool {
        let Some(command) = self.element_redo.pop() else {
            return false;
        };
        match &command {
            ElementCommand::Modified(edit) => {
                for element in &edit.after {
                    if let Some(index) = self.index.get(&element.id()).copied() {
                        self.elements[index] = element.clone();
                        self.bump_element_revision(element.id());
                    }
                }
            }
            ElementCommand::Set(edit) => self.apply_set_edit(edit, false),
            ElementCommand::Group(edit) => self.apply_group_edit(edit, false),
        }
        self.element_undo.push(command);
        self.dirty = true;
        true
    }

    /// 应用一条批量增删命令（`undo = true` 表示撤销方向）。
    ///
    /// 关键在 `remove` 的推导：新增命令在撤销时是删除、重做时是插入；
    /// 删除命令则相反。删除分支会同步清理索引、层级和业务映射，插入
    /// 分支只在 id 尚未存在时写入，避免重放产生重复元素。
    // 删除分支要同时清理 index、hierarchy 与 business 三张表；
    // 插入分支只在 id 不存在时写入，保证重放幂等。
    /// 实现说明：删除分支重建索引，插入分支逐元素 push，均保持 O(n)。
    fn apply_set_edit(&mut self, edit: &ElementSetEdit, undo: bool) {
        let remove = if edit.added { undo } else { !undo };
        let ids: HashSet<ElementId> = edit.elements.iter().map(|element| element.id()).collect();
        if remove {
            self.elements.retain(|element| !ids.contains(&element.id()));
            self.element_revisions
                .retain(|id, _| self.index.contains_key(id));
            self.rebuild_index();
            for id in &ids {
                self.hierarchy.parent.remove(id);
                self.hierarchy.children.remove(id);
                self.business.retain(|_, value| value != id);
            }
            // 选择恢复取哪一份快照，取决于操作方向而不是命令类型。
            self.selection = if undo {
                edit.selection_before.iter().copied().collect()
            } else {
                edit.selection_after.iter().copied().collect()
            };
        } else {
            // 删除时按 id 重建索引；插入时逐个 push，保持 O(元素数) 而非 O(n^2)。
            for (element, parent) in edit.elements.iter().zip(&edit.parents) {
                let id = element.id();
                if self.index.contains_key(&id) {
                    continue;
                }
                self.push_element(element.clone());
                if let Some(parent) = parent.1 {
                    self.hierarchy.attach(id, parent);
                }
            }
            for (business, id) in &edit.business {
                self.business.insert(business.clone(), *id);
            }
            self.selection = if undo {
                edit.selection_before.iter().copied().collect()
            } else {
                edit.selection_after.iter().copied().collect()
            };
        }
    }

    /// 记录一次批量增删的撤销步骤。
    ///
    /// 调用方已经完成实际修改，这里只补记当时的父链、业务 id 与选择
    /// 快照。`record_history == false`（例如导入大批形状）、存在未提交
    /// 事务或集合为空时直接跳过，避免产生半成品命令。
    // 只有真正完成修改后才记录；空集合、禁用历史或事务进行中都会
    // 跳过，避免在撤销栈里留下无法回放的半成品。
    /// 实现说明：记录的是“操作完成后”的父链与业务映射，撤销时按原样恢复。
    fn record_set_edit(
        &mut self,
        elements: Vec<PlotElement>,
        added: bool,
        selection_before: Vec<ElementId>,
    ) {
        // 事务进行中不记录独立步骤：提交时会统一生成 Modified 命令。
        if !self.record_history || self.pending_element_edit.is_some() || elements.is_empty() {
            return;
        }
        let parents = elements
            .iter()
            .map(|element| {
                (
                    element.id(),
                    self.hierarchy.parent.get(&element.id()).copied(),
                )
            })
            .collect();
        // 业务 id 只记录当时确实存在的，撤销/重做时按此恢复映射。
        let business = elements
            .iter()
            .filter_map(|element| {
                element
                    .common()
                    .business
                    .clone()
                    .map(|business| (business, element.id()))
            })
            .collect();
        let selection_after = self.selection_snapshot();
        self.element_undo.push(ElementCommand::Set(ElementSetEdit {
            elements,
            parents,
            business,
            selection_before,
            selection_after,
            added,
        }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
    }

    /// 返回元素撤销栈的当前深度。
    pub fn element_undo_depth(&self) -> usize {
        self.element_undo.len()
    }

    /// 返回元素重做栈的当前深度。
    pub fn element_redo_depth(&self) -> usize {
        self.element_redo.len()
    }

    /// 清空元素撤销/重做栈以及未提交的事务。
    ///
    /// 导入、替换文档或测试准备阶段使用，防止历史记录指向已不存在的
    /// 元素。
    pub fn clear_element_history(&mut self) {
        self.element_undo.clear();
        self.element_redo.clear();
        self.pending_element_edit = None;
    }

    /// 返回线/面/箭头/曲线/搜索区域的控制点；其他图元返回 `None`。
    ///
    /// 返回值是坐标副本，修改它不会影响文档；写入请用
    /// [`Self::replace_element_vertices`] 或逐点编辑接口。
    pub fn element_vertices(&self, id: ElementId) -> Option<Vec<[f64; 2]>> {
        // 只支持有显式控制点的图元；点/图标/标签返回 None。
        match self.element(id)? {
            PlotElement::Line(line) => Some(line.vertices().to_vec()),
            PlotElement::Area(area) => Some(area.vertices().to_vec()),
            PlotElement::Arrow(arrow) => Some(arrow.points().to_vec()),
            PlotElement::Curve(curve) => Some(curve.points().to_vec()),
            PlotElement::SearchArea(area) => area.control_points().map(|points| points.to_vec()),
            _ => None,
        }
    }

    /// 在 `index` 位置插入一个控制点，返回是否成功。
    ///
    /// 允许 `index == len`（追加），更大的下标返回
    /// [`VertexEditError::IndexOutOfBounds`]；不支持顶点编辑的图元返回
    /// [`VertexEditError::WrongKind`]，未知 id 返回 `NotFound`。
    ///
    /// 不变量：线/箭头/曲线至少保留 2 个点，面积/搜索区域至少保留 3 个点
    /// （插入不会违反，删除才会检查）。
    // 插入允许 index == len（追加）；更大的下标视为越界，避免调用方
    // 用错误的索引静默插入到末尾。
    /// 实现说明：箭头/曲线/搜索区域没有统一 trait，因此用 match 分派。
    pub fn insert_element_vertex(
        &mut self,
        id: ElementId,
        index: usize,
        point: [f64; 2],
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        let done = match element {
            PlotElement::Line(line) => line.insert_vertex(index, point),
            PlotElement::Area(area) => area.insert_vertex(index, point),
            // 箭头/曲线没有专门的 insert 方法，复制点列表后统一 set_points。
            PlotElement::Arrow(arrow) => {
                if index > arrow.points().len() {
                    false
                } else {
                    let mut points = arrow.points().to_vec();
                    points.insert(index, point);
                    arrow.set_points(points);
                    true
                }
            }
            PlotElement::Curve(curve) => {
                if index > curve.points().len() {
                    false
                } else {
                    let mut points = curve.points().to_vec();
                    points.insert(index, point);
                    curve.set_points(points);
                    true
                }
            }
            PlotElement::SearchArea(area) => {
                let Some(points) = area.control_points() else {
                    return Err(VertexEditError::WrongKind);
                };
                if index > points.len() {
                    false
                } else {
                    let mut points = points.to_vec();
                    points.insert(index, point);
                    area.set_control_points(points);
                    true
                }
            }
            _ => return Err(VertexEditError::WrongKind),
        };
        if done {
            Ok(())
        } else {
            Err(VertexEditError::IndexOutOfBounds)
        }
    }

    /// 删除 `index` 位置的控制点，返回是否成功。
    ///
    /// 先检查下标与最小点数：低于下限返回
    /// [`VertexEditError::TooFewVertices`]，避免把线退化成点或把面退化
    /// 成线。未知 id / 不支持的类型返回对应的 `NotFound`、`WrongKind`。
    // 删除前先检查最小点数：线/箭头/曲线至少 2 点，面积/搜索区域
    // 至少 3 点；低于下限时返回 TooFewVertices 而不是写出退化几何。
    /// 实现说明：删除后不自动结束事务；撤销仍由外层事务统一提交。
    pub fn remove_element_vertex(
        &mut self,
        id: ElementId,
        index: usize,
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element(id) else {
            return Err(VertexEditError::NotFound);
        };
        // 最小点数按图元语义固定：线/箭头/曲线 2，面积/搜索区域 3。
        let (len, minimum) = match element {
            PlotElement::Line(line) => (line.vertices().len(), 2),
            PlotElement::Area(area) => (area.vertices().len(), 3),
            PlotElement::Arrow(arrow) => (arrow.points().len(), 2),
            PlotElement::Curve(curve) => (curve.points().len(), 2),
            _ => return Err(VertexEditError::WrongKind),
        };
        if index >= len {
            return Err(VertexEditError::IndexOutOfBounds);
        }
        if len <= minimum {
            return Err(VertexEditError::TooFewVertices);
        }
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        let done = match element {
            PlotElement::Line(line) => line.remove_vertex(index),
            PlotElement::Area(area) => area.remove_vertex(index),
            PlotElement::Arrow(arrow) => {
                if arrow.points().len() <= 2 || index >= arrow.points().len() {
                    false
                } else {
                    let mut points = arrow.points().to_vec();
                    points.remove(index);
                    arrow.set_points(points);
                    true
                }
            }
            PlotElement::Curve(curve) => {
                if curve.points().len() <= 2 || index >= curve.points().len() {
                    false
                } else {
                    let mut points = curve.points().to_vec();
                    points.remove(index);
                    curve.set_points(points);
                    true
                }
            }
            PlotElement::SearchArea(area) => {
                let Some(points) = area.control_points() else {
                    return Err(VertexEditError::WrongKind);
                };
                if points.len() <= 3 || index >= points.len() {
                    false
                } else {
                    let mut points = points.to_vec();
                    points.remove(index);
                    area.set_control_points(points);
                    true
                }
            }
            _ => return Err(VertexEditError::WrongKind),
        };
        if done {
            Ok(())
        } else {
            Err(VertexEditError::IndexOutOfBounds)
        }
    }

    /// 把 `index` 位置的控制点移动到新坐标，返回是否成功。
    ///
    /// 下标越界返回 [`VertexEditError::IndexOutOfBounds`]；其他图元类型
    /// 不支持顶点编辑。只改一个点，不会重排或增删顶点。
    // 移动只替换一个顶点，不改变顺序与数量；越界返回错误而不是
    // 静默忽略，便于调用方发现索引错误。
    /// 实现说明：移动只替换坐标，不改变顶点数量或顺序。
    pub fn move_element_vertex(
        &mut self,
        id: ElementId,
        index: usize,
        point: [f64; 2],
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        let done = match element {
            PlotElement::Line(line) => line.move_vertex(index, point),
            PlotElement::Area(area) => area.move_vertex(index, point),
            PlotElement::Arrow(arrow) => {
                let mut points = arrow.points().to_vec();
                match points.get_mut(index) {
                    Some(vertex) => {
                        *vertex = point;
                        arrow.set_points(points);
                        true
                    }
                    None => false,
                }
            }
            PlotElement::Curve(curve) => {
                let mut points = curve.points().to_vec();
                match points.get_mut(index) {
                    Some(vertex) => {
                        *vertex = point;
                        curve.set_points(points);
                        true
                    }
                    None => false,
                }
            }
            PlotElement::SearchArea(area) => {
                let Some(existing) = area.control_points() else {
                    return Err(VertexEditError::WrongKind);
                };
                let mut points = existing.to_vec();
                match points.get_mut(index) {
                    Some(vertex) => {
                        *vertex = point;
                        area.set_control_points(points);
                        true
                    }
                    None => false,
                }
            }
            _ => return Err(VertexEditError::WrongKind),
        };
        if done {
            Ok(())
        } else {
            Err(VertexEditError::IndexOutOfBounds)
        }
    }

    /// 应用一条分组/取消分组命令（`undo = true` 表示撤销方向）。
    ///
    /// 先整批写回元素快照，再按方向新增或删除分组定义，最后恢复选择。
    /// `group_present` 的推导与批量增删相同：新增命令撤销时分组应消失，
    /// 删除命令撤销时分组应恢复。
    // 先整体写回元素快照，再按方向增删分组定义；最后恢复选择。
    // 三步都成功才算完成，避免元素与图层表处于半更新状态。
    /// 实现说明：分组定义与元素成员必须同时回滚，否则会出现孤儿分组。
    fn apply_group_edit(&mut self, edit: &GroupEdit, undo: bool) {
        let target = if undo { &edit.before } else { &edit.after };
        for element in target {
            if let Some(index) = self.index.get(&element.id()).copied() {
                let id = element.id();
                self.elements[index] = element.clone();
                self.bump_element_revision(id);
            }
        }
        let group_present = if edit.added { !undo } else { undo };
        if group_present {
            self.layers.insert_group(edit.group.clone());
        } else {
            self.layers.remove_group(edit.group.id);
        }
        self.selection = if undo {
            edit.selection_before.iter().copied().collect()
        } else {
            edit.selection_after.iter().copied().collect()
        };
        self.dirty = true;
    }

    /// 记录一次分组/取消分组的撤销步骤。
    ///
    /// 与 [`Self::record_set_edit`] 一样，在禁用历史或事务进行中跳过；
    /// `selection_after` 取当前选择，保证重做后选择与操作完成时一致。
    /// 实现说明：分组命令保存完整成员克隆，回滚成本与成员数量成正比。
    fn record_group_edit(
        &mut self,
        group: Group,
        before: Vec<PlotElement>,
        after: Vec<PlotElement>,
        selection_before: Vec<ElementId>,
        added: bool,
    ) {
        if !self.record_history || self.pending_element_edit.is_some() {
            return;
        }
        self.element_undo.push(ElementCommand::Group(GroupEdit {
            group,
            before,
            after,
            selection_before,
            selection_after: self.selection_snapshot(),
            added,
        }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
    }

    /// 把一组“修改前”元素与当前状态配对，记录为一条撤销步骤。
    ///
    /// `before` 为空、历史被禁用或事务进行中时跳过。只保留仍存在的
    /// 元素，避免元素在修改与记录之间被删除时产生悬空命令。
    /// 实现说明：只记录仍存在的元素，避免命令引用已删除的 id。
    fn record_modified(&mut self, before: Vec<PlotElement>) {
        if !self.record_history || self.pending_element_edit.is_some() || before.is_empty() {
            return;
        }
        let mut after = Vec::with_capacity(before.len());
        for element in &before {
            if let Some(current) = self.element(element.id()) {
                after.push(current.clone());
            }
        }
        self.element_undo
            .push(ElementCommand::Modified(ElementEdit { before, after }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
    }

    /// 为刚新增的单个元素记录撤销步骤。
    ///
    /// 从文档重新克隆元素，确保记录的是插入后的最终状态（例如 upsert
    /// 可能继续改写业务 id）；`selection_before` 用于撤销时恢复旧选择。
    /// 实现说明：新增记录发生在元素完全构造之后，包含最终业务 id。
    fn finish_added(&mut self, id: ElementId, selection_before: Vec<ElementId>) {
        if let Some(element) = self.element(id).cloned() {
            self.record_set_edit(vec![element], true, selection_before);
        }
    }

    /// 整体替换线/面积等图元的顶点列表。
    ///
    /// 不检查最小点数：调用方可以写入任意长度，渲染阶段会按自身规则
    /// 跳过退化几何。类型不支持时返回 [`VertexEditError::WrongKind`]。
    // 直接写顶点列表，不检查最小点数；渲染阶段会跳过退化几何。
    pub fn replace_element_vertices(
        // 直接调用各图元自己的 setter；不检查最小点数，渲染层会跳过
        // 退化几何。
        &mut self,
        id: ElementId,
        vertices: Vec<[f64; 2]>,
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        match element {
            PlotElement::Line(line) => line.set_points(vertices),
            PlotElement::Area(area) => area.set_ring(vertices),
            PlotElement::Arrow(arrow) => arrow.set_points(vertices),
            PlotElement::Curve(curve) => curve.set_points(vertices),
            PlotElement::SearchArea(area) => area.set_control_points(vertices),
            _ => return Err(VertexEditError::WrongKind),
        }
        Ok(())
    }

    /// 设置元素在同层内的绘制序号，返回是否成功。
    ///
    /// 序号参与绘制排序：先按图层顺序，再按 `order`，最后按种类相位与
    /// id。修改前会克隆元素以记录撤销步骤。
    /// 实现说明：order 只影响同层排序，不改变元素存储顺序。
    pub fn set_element_order(&mut self, id: ElementId, order: i32) -> bool {
        // order 只影响同层内的排序，不改变元素在 elements 中的存储顺序。
        let before = self.element(id).cloned();
        match self.element_mut(id) {
            Some(element) => {
                element.set_order(order);
                if let Some(before) = before {
                    self.record_modified(vec![before]);
                }
                true
            }
            None => false,
        }
    }

    /// 按业务 id 删除元素，返回是否找到并删除。
    ///
    /// 内部走 [`Self::remove_element`]，因此会级联删除后代并记录撤销。
    pub fn remove_by_business(&mut self, business: impl AsRef<str>) -> bool {
        let Some(id) = self.element_by_business(business) else {
            return false;
        };
        self.remove_element(id)
    }

    /// 删除图层上的全部元素（含其后代），返回删除数量。
    ///
    /// 只按元素自身的 `layer` 选择根集合，再补全后代；跨图层的子元素
    /// 也会被一并删除，保证不会留下悬空父链。此操作**不**记录撤销步骤。
    // 只按元素自身图层选择根集合，再补全后代；因此跨图层的子元素
    // 也会被删除，不会留下悬空父链。该操作不记录撤销。
    /// 实现说明：不记录撤销；需要可撤销的清层应改用 remove_elements。
    pub fn clear_layer(&mut self, layer: LayerId) -> usize {
        let roots: Vec<ElementId> = self
            .elements
            .iter()
            .filter(|element| element.layer() == layer)
            .map(|element| element.id())
            .collect();
        // 先收集该层上的根元素，再把它们的后代并入删除集合。
        let mut removed: HashSet<ElementId> = roots.iter().copied().collect();
        for root in roots {
            removed.extend(self.hierarchy.descendants(root));
        }
        if removed.is_empty() {
            return 0;
        }
        let count = removed.len();
        self.elements
            .retain(|element| !removed.contains(&element.id()));
        self.rebuild_index();
        self.selection.retain(|element| !removed.contains(element));
        self.business
            .retain(|_, element| !removed.contains(element));
        for removed_id in &removed {
            self.hierarchy.parent.remove(removed_id);
            self.hierarchy.children.remove(removed_id);
        }
        self.dirty = true;
        count
    }

    /// 清空整个文档：元素、图层内容、图案、层级、选择、历史与旧形状。
    ///
    /// 图层表本身保留（默认图层仍在），只清空编辑数据与状态；
    /// 操作不可撤销。
    pub fn clear_document(&mut self) {
        // 图层表保留（默认图层仍可用），只清空编辑数据与状态；
        // 该操作不可撤销。
        self.elements.clear();
        self.index.clear();
        self.element_revisions.clear();
        self.business.clear();
        self.image_patterns.clear();
        self.hierarchy.clear();
        self.selection.clear();
        self.clipboard.clear();
        self.element_undo.clear();
        self.element_redo.clear();
        self.pending_element_edit = None;
        self.shapes = DemoShapes::empty();
        self.ids = std::array::from_fn(|_| Vec::new());
        self.selected = None;
        self.drag = None;
        self.pending_undo = None;
        self.dirty = true;
    }

    /// 按业务 id 插入或更新一个元素。
    ///
    /// 已存在时：复用原 [`ElementId`]，用 `make` 构造新元素覆盖旧值，
    /// 保留业务 id 并记录一次修改撤销。不存在时：分配新 id、登记业务
    /// 映射、插入元素并记录新增撤销。
    ///
    /// 注意：更新允许改变元素种类（例如点变线），但 id 保持不变，因此
    /// 外部持有的引用仍然有效。
    // upsert 的核心约定：业务键存在时复用 ElementId，原地替换；
    // 因此宿主长期持有的 id 不会因更新而失效。
    /// 实现说明：更新路径允许改变元素种类，但 id 与父链保持不变。
    fn upsert_element<F>(&mut self, business: BusinessId, make: F) -> ElementId
    where
        F: FnOnce(ElementId) -> PlotElement,
    {
        // 命中已有业务键：复用 id，原地替换，父链与选择不受影响。
        if let Some(existing) = self.business.get(&business).copied()
            && let Some(index) = self.index.get(&existing).copied()
        {
            let before = self.elements[index].clone();
            let mut element = make(existing);
            element.common_mut().business = Some(business);
            self.elements[index] = element;
            self.bump_element_revision(existing);
            self.record_modified(vec![before]);
            self.dirty = true;
            return existing;
        }
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        let mut element = make(id);
        element.common_mut().business = Some(business.clone());
        self.push_element(element);
        self.business.insert(business, id);
        self.finish_added(id, selection_before);
        id
    }

    /// 按业务 id 插入或更新一个点标记。
    pub fn upsert_point(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
    ) -> ElementId {
        // 闭包按需构造新元素：已存在时用同一个 id 重建，保证种类可以
        // 替换而 id 不变。
        self.upsert_element(business.into(), |id| {
            PlotElement::Point(PointElement::new(id, layer, lon, lat, size_px))
        })
    }

    /// 按业务 id 插入或更新一条折线。
    ///
    /// `points` 少于 2 个时仍会被接受，但渲染阶段会跳过；调用方应自行
    /// 保证几何有效。
    pub fn upsert_line(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Line(LineElement::new(id, layer, points))
        })
    }

    /// 按业务 id 插入或更新一个多边形。
    pub fn upsert_area(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        ring: Vec<[f64; 2]>,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Area(AreaElement::new(id, layer, ring))
        })
    }

    /// 按业务 id 插入或更新一个搜索区域。
    pub fn upsert_search_area(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        kind: SearchAreaKind,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::SearchArea(SearchAreaElement::new(id, layer, kind))
        })
    }

    /// 按业务 id 插入或更新一条曲线。
    pub fn upsert_curve(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        kind: CurveKind,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Curve(CurveElement::new(id, layer, points, kind))
        })
    }

    /// 按业务 id 插入或更新一段圆弧。
    pub fn upsert_arc(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Arc(ArcElement::new(
                id, layer, lon, lat, radius_m, start_deg, end_deg,
            ))
        })
    }

    /// 按业务 id 插入或更新一个椭圆。
    pub fn upsert_ellipse(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        semi_major_m: f64,
        semi_minor_m: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Ellipse(EllipseElement::new(
                id,
                layer,
                lon,
                lat,
                semi_major_m,
                semi_minor_m,
            ))
        })
    }

    /// 按业务 id 插入或更新一个矩形。
    pub fn upsert_rectangle(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        width_m: f64,
        height_m: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Rectangle(RectangleElement::new(
                id, layer, lon, lat, width_m, height_m,
            ))
        })
    }

    /// 按业务 id 插入或更新一个带自定义头部的箭头。
    pub fn upsert_arrow_with_head(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
        head: ArrowHead,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            let mut arrow = ArrowElement::new(id, layer, points, width_m);
            arrow.set_head(head);
            PlotElement::Arrow(arrow)
        })
    }

    /// 按业务 id 插入或更新一个箭头（默认头部样式）。
    pub fn upsert_arrow(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Arrow(ArrowElement::new(id, layer, points, width_m))
        })
    }

    /// 按业务 id 插入或更新一个扇区。
    pub fn upsert_sector(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Sector(SectorElement::new(
                id, layer, lon, lat, radius_m, start_deg, end_deg,
            ))
        })
    }

    /// 按业务 id 插入或更新一个图标。
    ///
    /// `icon` 是资源编号，具体字形/纹理由图标模块解释。
    pub fn upsert_icon(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
        asset: IconAssetId,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Icon(IconElement::new(id, layer, lon, lat, size_px, asset))
        })
    }

    /// 按业务 id 插入或更新一个标签。
    pub fn upsert_label(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        spec: LabelSpec,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Label(LabelElement::new(id, layer, lon, lat, spec))
        })
    }

    /// 标记文档已发生编辑，让下一次 [`PlotScene::update`] 重建批次。
    ///
    /// 通过 `elements_mut` / `layers_mut` 直接修改的调用方必须自行调用
    /// 本方法；其他编辑接口通常已经代劳。
    pub fn touch(&mut self) {
        // 置脏是幂等的；重复调用不会造成多次重建，take_dirty 会消费。
        self.dirty = true;
    }

    /// 取走并返回待处理的脏标记。
    ///
    /// `std::mem::take` 把字段置回 `false`，保证同一次修改只会触发一次
    /// 重建。
    fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// 分配一个从未使用过的元素 id。
    ///
    /// 单调递增、永不复用，避免旧引用在删除/撤销后指向新元素；分配本身
    /// 也会置脏，因为调用方随后通常要插入元素。
    /// 实现说明：id 只增不减，即使元素被删除也不会回收。
    fn allocate_element(&mut self) -> ElementId {
        // next_element 只增不减；即使元素被删除，id 也不会复用。
        let id = ElementId(self.next_element);
        self.next_element += 1;
        self.dirty = true;
        id
    }

    /// 批量插入元素，返回按输入顺序排列的新 id。
    ///
    /// 每个元素都会覆盖为全新 id（调用方传入的 id 被忽略），避免两个
    /// 文档共享同一 id；整批插入记录为一个撤销步骤。宿主业务 id 与父链
    /// 不会被自动建立，需要调用方另行设置。
    // 批量插入先逐个分配 id 并 push，最后统一记录一个 Set 命令；
    // 这样插入 10 万个元素也只占一个撤销槽位。
    pub fn add_elements(
        &mut self,
        elements: impl IntoIterator<Item = PlotElement>,
    ) -> Vec<ElementId> {
        let selection_before = self.selection_snapshot();
        let mut created = Vec::new();
        // 先分配 id 再 push，保证即使后续记录撤销失败，索引也已一致。
        for mut element in elements {
            let id = self.allocate_element();
            element.common_mut().id = id;
            self.push_element(element);
            created.push(id);
        }
        if !created.is_empty() {
            let added: Vec<PlotElement> = created
                .iter()
                .filter_map(|id| self.element(*id).cloned())
                .collect();
            self.record_set_edit(added, true, selection_before);
            self.dirty = true;
        }
        created
    }

    /// 删除一批元素及其后代，整批记录为一个撤销步骤。
    ///
    /// 返回实际删除的元素数量（含级联后代）。重复 id 与不存在的 id 会被
    /// 忽略；删除顺序不影响结果，因为后代集合先去重再统一移除。
    // 与逐个 remove_element 不同，这里把所有根与后代先合并成一个
    // 集合，再一次性 retain；整批只记录一个撤销步骤。
    pub fn remove_elements(&mut self, ids: impl IntoIterator<Item = ElementId>) -> usize {
        let selection_before = self.selection_snapshot();
        // 先收集全部要删的 id：父元素和它显式传入的后代都并入同一集合。
        let mut removed: HashSet<ElementId> = HashSet::new();
        for id in ids {
            if self.element(id).is_none() {
                continue;
            }
            removed.insert(id);
            removed.extend(self.hierarchy.descendants(id));
        }
        if removed.is_empty() {
            return 0;
        }
        let removed_elements: Vec<PlotElement> = removed
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        let count = removed_elements.len();
        self.elements
            .retain(|element| !removed.contains(&element.id()));
        self.element_revisions.retain(|id, _| !removed.contains(id));
        self.rebuild_index();
        self.selection.retain(|id| !removed.contains(id));
        self.business.retain(|_, id| !removed.contains(id));
        for id in &removed {
            self.hierarchy.parent.remove(id);
            self.hierarchy.children.remove(id);
        }
        self.record_set_edit(removed_elements, false, selection_before);
        self.dirty = true;
        count
    }

    /// 插入一个元素，分配全新 id 并记录新增撤销。
    ///
    /// 元素原本的 id 会被覆盖，避免两个文档共享同一 id；业务 id 与父链
    /// 按元素自带的字段保留，调用方需自行保证其有效性。
    // 覆盖调用方 id：文档是 id 的唯一分配者。
    pub fn add_element(&mut self, mut element: PlotElement) -> ElementId {
        // 覆盖调用方传入的 id：id 由文档统一分配，避免跨文档冲突。
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        element.common_mut().id = id;
        self.push_element(element);
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个点标记，返回新元素 id。
    ///
    /// `size_px` 是屏幕直径；位置为经纬度（度）。整次新增记录为一个
    /// 撤销步骤，并把新元素加入当前选择。
    // 点元素只需要位置与屏幕直径，样式后续通过 set_style 覆盖。
    pub fn add_point(&mut self, layer: LayerId, lon: f64, lat: f64, size_px: f32) -> ElementId {
        // 先分配 id 再构造元素：PointElement 的 common 状态需要 id。
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Point(PointElement::new(
            id, layer, lon, lat, size_px,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一条折线，返回新元素 id。
    ///
    /// `points` 少于 2 个时仍会创建，但渲染阶段会跳过；需要可撤销的
    /// 批量新增时请用 [`Self::add_elements`]。
    pub fn add_line(&mut self, layer: LayerId, points: Vec<[f64; 2]>) -> ElementId {
        // 折线少于 2 点也能创建，但渲染阶段会跳过；这是为了允许编辑
        // 过程中暂时退化。
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Line(LineElement::new(id, layer, points)));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个多边形，返回新元素 id。
    ///
    /// 环不需要重复首点，描边阶段会自动闭合。
    pub fn add_area(&mut self, layer: LayerId, ring: Vec<[f64; 2]>) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Area(AreaElement::new(id, layer, ring)));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个搜索区域，返回新元素 id。
    ///
    /// 区域形状由 `kind` 决定（多边形/平行带/扇区/聚类圆），几何在
    /// 渲染或拾取时按需构建。
    pub fn add_search_area(&mut self, layer: LayerId, kind: SearchAreaKind) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::SearchArea(SearchAreaElement::new(
            id, layer, kind,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一条曲线，返回新元素 id。
    ///
    /// `kind` 控制插值方式（贝塞尔/基数样条/闭合）；闭合曲线会额外
    /// 生成填充几何。
    pub fn add_curve(
        &mut self,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        kind: CurveKind,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Curve(CurveElement::new(
            id, layer, points, kind,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一段圆弧，返回新元素 id。
    ///
    /// 角度以正东为 0、逆时针为正；`start == end` 或整圆由渲染层按
    /// 实际扫描角处理。
    pub fn add_arc(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Arc(ArcElement::new(
            id, layer, lon, lat, radius_m, start_deg, end_deg,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个椭圆，返回新元素 id。
    ///
    /// `semi_major_m`/`semi_minor_m` 是米制半轴，短轴大于长轴时由
    /// 椭圆图元内部归一化。
    pub fn add_ellipse(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        semi_major_m: f64,
        semi_minor_m: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Ellipse(EllipseElement::new(
            id,
            layer,
            lon,
            lat,
            semi_major_m,
            semi_minor_m,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个矩形，返回新元素 id。
    ///
    /// 中心为经纬度，宽高为米；旋转角度属于矩形自身样式，默认与经线
    /// 对齐。
    pub fn add_rectangle(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        width_m: f64,
        height_m: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Rectangle(RectangleElement::new(
            id, layer, lon, lat, width_m, height_m,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个带自定义头部的箭头，返回新元素 id。
    pub fn add_arrow_with_head(
        &mut self,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
        head: ArrowHead,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        let mut arrow = ArrowElement::new(id, layer, points, width_m);
        arrow.set_head(head);
        self.push_element(PlotElement::Arrow(arrow));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个箭头（默认头部样式）。
    pub fn add_arrow(&mut self, layer: LayerId, points: Vec<[f64; 2]>, width_m: f64) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Arrow(ArrowElement::new(
            id, layer, points, width_m,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个扇区，返回新元素 id。
    ///
    /// `start_deg`/`end_deg` 扫描角接近 360° 时按整圆处理。
    pub fn add_sector(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Sector(SectorElement::new(
            id, layer, lon, lat, radius_m, start_deg, end_deg,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个图标，返回新元素 id。
    ///
    /// `size_px` 为屏幕尺寸，`icon` 为资源编号。
    // 图标资源编号由图标模块解释，这里只保存 u32。
    /// 实现说明：图标资源编号不在这里解释，渲染层按编号查表。
    pub fn add_icon(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
        asset: IconAssetId,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Icon(IconElement::new(
            id, layer, lon, lat, size_px, asset,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 在指定图层上新增一个标签，返回新元素 id。
    ///
    /// `spec` 同时描述文本、表格内容、字号、边框与引线样式；标签位置
    /// 是地理锚点，屏幕偏移记录在 `spec.offset_px` 中。
    pub fn add_label(&mut self, layer: LayerId, lon: f64, lat: f64, spec: LabelSpec) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Label(LabelElement::new(
            id, layer, lon, lat, spec,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// 把旧版形状列表导入为元素，放在独立的 `imported` 图层上。
    ///
    /// 这样 Shapefile/GeoJSON/MVT 导入的场景与手工编辑的元素共用同一套
    /// 模型（图层、分组、标签、拾取与撤销）。导入期间临时关闭历史记录，
    /// 避免成千上万个元素各产生一个撤销步骤；导入完成后恢复原设置，
    /// 整次导入因此不可撤销。
    ///
    /// 参数 `shapes` 不会被修改；点/线/面的样式从 `Geo*` 结构复制。
    pub fn import_shapes(&mut self, shapes: &DemoShapes) {
        let history_was = self.record_history;
        self.record_history = false;
        let imported = self.layers.add_layer("imported", 0);
        for point in &shapes.points {
            // 点为单点几何：元素本身的尺寸即屏幕直径，描边色沿用点颜色。
            let id = self.add_point(imported, point.lon, point.lat, point.size_px);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: point.color,
                    stroke_px: point.size_px,
                });
            }
        }
        // 少于两个点的折线没有可绘制线段，直接跳过，避免导入退化数据。
        for line in &shapes.polylines {
            if line.points.len() < 2 {
                continue;
            }
            // 折线只取描边色/线宽，填充保持透明。
            let id = self.add_line(imported, line.points.clone());
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: line.color,
                    stroke_px: line.width_px,
                });
            }
        }
        // 少于三个点的环无法围成面积，直接跳过。
        for polygon in &shapes.polygons {
            if polygon.ring.len() < 3 {
                continue;
            }
            // 多边形同时复制填充与描边，宽度取旧结构的像素线宽。
            let id = self.add_area(imported, polygon.ring.clone());
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: polygon.fill,
                    stroke: polygon.stroke,
                    stroke_px: polygon.width_px,
                });
            }
        }
        for sector in &shapes.sectors {
            // `sector_ring` 返回的是局部东/北米制偏移，而元素模型存经纬度；
            // 这里用 `plane_offset` 把它抬回地理坐标，保证导入后与旧路径同形。
            let ring = sector_ring(sector)
                .into_iter()
                .map(|[east, north]| {
                    let (lon, lat) = plane_offset([sector.lon, sector.lat], east, north);
                    [lon, lat]
                })
                .collect();
            let id = self.add_area(imported, ring);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: sector.fill,
                    stroke: sector.stroke,
                    stroke_px: sector.width_px,
                });
            }
        }
        // 仅在调试级别开启时才统计锚点经度范围：导入后锚点越界通常意味着
        // 投影/环方向有问题，这条日志是排查导入数据的低成本手段。
        if log::log_enabled!(log::Level::Debug) {
            let (mut min_lon, mut max_lon) = (f64::INFINITY, f64::NEG_INFINITY);
            for element in &self.elements {
                if let Some(anchor) = element.label_anchor() {
                    min_lon = min_lon.min(anchor[0]);
                    max_lon = max_lon.max(anchor[0]);
                }
            }
            log::debug!(
                "imported shapes: {} elements, anchors lon {min_lon:.4} .. {max_lon:.4}",
                self.elements.len()
            );
        }
        self.record_history = history_was;
    }
    /// 构造一个展示图层、分组、填充图案与标签的演示文档。
    ///
    /// 用于 `EW_GIS_PLOT_LAYERS=1` 开关和渲染测试：创建 `bases`（低序）、
    /// `markers`（高序）两个图层与 `alerts` 分组，并放入面积、折线、点、
    /// 图标和表格标签。演示默认不选中任何元素，截图看起来像数据而不是
    /// 选中态。
    pub fn populate_layer_demo(&mut self) {
        // 低序图层放背景区域与走廊，高序图层放标记与覆盖区，用来验证
        // “图层顺序决定绘制先后”而不是“后添加的压在上面”。
        let bases = self.layers.add_layer("bases", -10);
        let markers = self.layers.add_layer("markers", 5);
        let alerts = self.layers.add_group("alerts");

        // 大区域：半透明填充加 45° 斜线，测试填充样式与图层底色。
        let area = self.add_area(
            bases,
            vec![[112.0, 20.0], [124.0, 20.0], [124.0, 34.0], [112.0, 34.0]],
        );
        if let Some(element) = self.element_mut(area) {
            element.set_style(CommonStyle {
                fill: [0.16, 0.42, 0.85, 0.35],
                stroke: [0.42, 0.72, 1.0, 1.0],
                stroke_px: 2.0,
            });
            if let PlotElement::Area(area) = element {
                area.set_fill_style(FillStyle::Hatch {
                    spacing_px: 18.0,
                    thickness_px: 1.5,
                    angle_deg: 45.0,
                });
            }
            // 标签挂在大区域上，锚点取环中心。
            element.set_label(Some(LabelSpec::simple("AOR")));
        }

        // 虚线折线：9 km 实线 + 6 km 间隔，跨度足够看出相位连续性。
        let corridor = self.add_line(bases, vec![[108.0, 18.0], [118.0, 24.0], [126.0, 30.0]]);
        if let Some(element) = self.element_mut(corridor) {
            element.set_style(CommonStyle {
                fill: [0.0, 0.0, 0.0, 0.0],
                stroke: [0.85, 0.62, 1.0, 1.0],
                stroke_px: 3.0,
            });
            if let PlotElement::Line(line) = element {
                line.set_dash(DashStyle::Dashed {
                    dash_m: 9_000.0,
                    gap_m: 6_000.0,
                });
            }
            element.set_emphasis(Emphasis::Hover);
        }

        // 交替使用三种点形状，并按奇偶加入 alerts 分组，测试分组可见性。
        for index in 0..6 {
            let lon = 112.5 + index as f64 * 2.2;
            let lat = 21.5 + (index % 3) as f64 * 3.4;
            let id = self.add_point(markers, lon, lat, 16.0);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: [0.35, 1.0, 0.62, 1.0],
                    stroke_px: 10.0,
                });
                if index % 2 == 0 {
                    element.add_group(alerts);
                }
                if let PlotElement::Point(point) = element {
                    point.set_shape(match index % 3 {
                        0 => PointShape::Disc,
                        1 => PointShape::Square,
                        _ => PointShape::Diamond,
                    });
                }
            }
        }

        // 高序图层上的第二个面积必须压住低序的大区域，即使两者共用同一个
        // 填充批次；覆盖区的交叉线与点线描边同时验证样式组合。
        let overlay = self.add_area(
            markers,
            vec![[116.0, 25.0], [119.5, 25.0], [119.5, 29.0], [116.0, 29.0]],
        );
        if let Some(element) = self.element_mut(overlay) {
            element.set_style(CommonStyle {
                fill: [0.62, 0.25, 0.85, 0.90],
                stroke: [0.85, 0.62, 1.0, 1.0],
                stroke_px: 3.0,
            });
            if let PlotElement::Area(area) = element {
                area.set_fill_style(FillStyle::CrossHatch {
                    spacing_px: 12.0,
                    thickness_px: 1.5,
                    angle_deg: 30.0,
                });
                area.set_dash(DashStyle::Dotted {
                    dash_m: 2_000.0,
                    gap_m: 3_000.0,
                });
            }
        }

        // 演示启动时不选中任何元素：截图应读作数据而不是选中态；
        // `--select-at` 与 `--box-drag` 才会制造高亮。
        if let Some(first) = self.elements.first().map(|element| element.id()) {
            self.set_element_emphasis(first, Emphasis::None);
        }

        // 详情表展示逐标签样式：更大的字号、琥珀色标题/边框和更宽的内边距。
        let mut unit = LabelSpec::table(
            "Unit A",
            [("strength", "120"), ("state", "ready"), ("range", "240 km")],
            2,
        );
        unit.font_px = Some(14.0);
        unit.title_px = Some(16.0);
        unit.title_color = Some([1.0, 0.86, 0.45, 1.0]);
        unit.border = Some([1.0, 0.72, 0.25, 0.95]);
        unit.leader_color = Some([1.0, 0.72, 0.25, 0.85]);
        unit.padding = Some([8.0, 6.0]);
        self.add_label(markers, 118.0, 26.0, unit);

        for (index, (lon, lat, icon)) in [(113.5, 30.0, 0u32), (120.5, 31.5, 4), (122.0, 22.5, 6)]
            .into_iter()
            .enumerate()
        {
            let id = self.add_icon(markers, lon, lat, 28.0, IconAssetId::new(1, icon));
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: [1.0, 0.55, 0.35, 1.0],
                    stroke_px: 28.0,
                });
                // 第三个图标展示着色路径：资源乘以红色，而前两个保留原始颜色。
                if let PlotElement::Icon(icon) = element {
                    if index == 2 {
                        icon.set_tint(Some([1.0, 0.45, 0.45, 1.0]));
                    }
                    icon.set_label(Some(LabelSpec::simple(match index {
                        0 => "SAM",
                        1 => "CVN",
                        _ => "WING",
                    })));
                }
            }
        }
    }

    /// 设置图层混合模式并置脏，返回是否发生变化。
    ///
    /// 混合模式影响该层所有图元的绘制分组；值未变时不会触发重建。
    // 混合模式进入 DrawGroup，渲染器按组切换管线状态。
    pub fn set_layer_blend_mode(&mut self, layer: LayerId, blend: BlendMode) -> bool {
        // 只有值真的变化才置脏；否则重复设置同一模式会触发无谓重建。
        let changed = self.layers.set_layer_blend_mode(layer, blend);
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// 设置图层不透明度（0–1）并置脏，返回是否发生变化。
    pub fn set_layer_opacity(&mut self, layer: LayerId, opacity: f32) -> bool {
        let changed = self.layers.set_layer_opacity(layer, opacity);
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// 设置元素自身的启用标志，返回是否找到元素。
    ///
    /// `enabled` 会与祖先级联，任一祖先禁用都会让元素在实际判断中不可用。
    // element_mut 已置脏，这里只转发是否命中。
    pub fn set_element_enabled(&mut self, id: ElementId, enabled: bool) -> bool {
        // element_mut 已经置脏，这里只负责转发结果。
        match self.element_mut(id) {
            Some(element) => {
                element.set_enabled(enabled);
                true
            }
            None => false,
        }
    }

    /// 屏幕空间命中测试，返回最上层命中的元素 id。
    ///
    /// `project` 把经纬度映射为像素；拾取按绘制顺序**逆序**遍历，因此
    /// 后绘制的元素优先命中。点/图标用半径阈值（最小 6/8 像素），线/弧
    /// 用折线距离，面/矩形/椭圆/扇区用奇偶填充规则。标签不参与拾取，
    /// 由调用方根据布局盒单独判断。
    ///
    /// 复杂度 O(可见元素数 × 顶点数)，只做 CPU 计算，不触碰 GPU。
    // 拾取从最上层开始逆序遍历，第一个命中即返回；因此后绘制的
    // 元素优先，符合“看到什么就选中什么”的直觉。
    pub fn pick_element<F>(&self, point: [f32; 2], project: F) -> Option<ElementId>
    where
        F: Fn([f64; 2]) -> Option<[f32; 2]>,
    {
        // 逆序遍历即从最上层开始；draw_list 已按图层/顺序/相位排好。
        for id in self.draw_list().into_iter().rev() {
            let Some(element) = self.element(id) else {
                continue;
            };
            let hit = match element {
                PlotElement::Point(marker) => project(marker.position()).is_some_and(|screen| {
                    distance_px(screen, point) <= (marker.size_px * 0.5).max(6.0)
                }),
                PlotElement::Icon(icon) => project([icon.lon, icon.lat]).is_some_and(|screen| {
                    distance_px(screen, point) <= (icon.size_px * 0.6).max(8.0)
                }),
                PlotElement::Line(line) => polyline_hit(
                    &line.points,
                    point,
                    &project,
                    line.resolved_stroke_px() * 0.5 + 4.0,
                ),
                PlotElement::Area(area) => area_hit(&area.ring, point, &project),
                PlotElement::Arrow(arrow) => area_hit(&arrow.ring(), point, &project),
                PlotElement::Rectangle(rectangle) => area_hit(&rectangle.ring(), point, &project),
                PlotElement::Ellipse(ellipse) => area_hit(&ellipse.ring(), point, &project),
                PlotElement::Arc(arc) => polyline_hit(
                    &arc.path(),
                    point,
                    &project,
                    arc.resolved_stroke_px() * 0.5 + 4.0,
                ),
                PlotElement::SearchArea(area) => area_hit(&area.ring(), point, &project),
                PlotElement::Curve(curve) => {
                    if curve.is_closed() {
                        area_hit(&curve.ring(), point, &project)
                    } else {
                        polyline_hit(
                            &curve.path(),
                            point,
                            &project,
                            curve.resolved_stroke_px() * 0.5 + 4.0,
                        )
                    }
                }
                PlotElement::Sector(sector) => area_hit(&sector.ring(), point, &project),
                PlotElement::Label(_) => false,
            };
            if hit {
                return Some(id);
            }
        }
        None
    }

    /// 设置元素自身的可见标志，返回是否找到元素。
    ///
    /// 与 `enabled` 一样会向上级联；隐藏元素仍保留在文档与选择中。
    // 隐藏不删除元素；选择与业务映射保持不变。
    pub fn set_element_visible(&mut self, id: ElementId, visible: bool) -> bool {
        // 隐藏不删除元素，选择与业务映射保持不变。
        match self.element_mut(id) {
            Some(element) => {
                element.set_visible(visible);
                true
            }
            None => false,
        }
    }

    /// 把元素移动到另一个图层，返回是否找到元素。
    ///
    /// 只改图层引用，不改变元素内部的组、样式或几何；调用方负责保证
    /// 目标图层存在。
    pub fn set_element_layer(&mut self, id: ElementId, layer: LayerId) -> bool {
        // 移动图层不改变组、样式与几何；目标图层由调用方保证存在。
        match self.element_mut(id) {
            Some(element) => {
                element.set_layer(layer);
                true
            }
            None => false,
        }
    }

    /// 整体替换元素的成员分组列表，返回是否找到元素。
    ///
    /// 传入空列表等价于清空分组；不会自动删除不再被任何元素引用的分组，
    /// 需要时调用 [`Self::ungroup_elements`]。
    pub fn set_element_groups(&mut self, id: ElementId, groups: Vec<GroupId>) -> bool {
        // 整体替换分组列表；不会自动清理不再被引用的分组定义。
        match self.element_mut(id) {
            Some(element) => {
                element.set_groups(groups);
                true
            }
            None => false,
        }
    }

    /// 设置元素的强调级别（普通/悬停/告警等），返回是否找到元素。
    pub fn set_element_emphasis(&mut self, id: ElementId, emphasis: Emphasis) -> bool {
        // 强调级别只影响渲染样式，不改变命中测试。
        match self.element_mut(id) {
            Some(element) => {
                element.set_emphasis(emphasis);
                true
            }
            None => false,
        }
    }

    /// 设置或清除元素的标签，返回是否找到元素。
    pub fn set_element_label(&mut self, id: ElementId, label: Option<LabelSpec>) -> bool {
        // 标签可以挂在任意元素上；清除时传 None。
        match self.element_mut(id) {
            Some(element) => {
                element.set_label(label);
                true
            }
            None => false,
        }
    }

    /// 对一批元素执行任意可变修改，整批记录为一个撤销步骤。
    ///
    /// 返回实际命中的元素数量。实现只克隆被触及的元素，因此批量改样式
    /// 或顶点仍然便宜；`update` 只对集合内元素调用一次。
    // 只克隆被触及的元素：先过滤出 wanted 集合，再对 elements 做
    // 一次线性扫描；避免为未修改元素付出克隆成本。
    // 只克隆命中元素；update 闭包对每个元素调用一次。
    pub fn update_elements<F>(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        mut update: F,
    ) -> usize
    where
        F: FnMut(&mut PlotElement),
    {
        let wanted: HashSet<ElementId> = ids.into_iter().collect();
        let before: Vec<PlotElement> = self
            .elements
            .iter()
            .filter(|element| wanted.contains(&element.id()))
            .cloned()
            .collect();
        if before.is_empty() {
            return 0;
        }
        for element in &mut self.elements {
            if wanted.contains(&element.id()) {
                update(element);
            }
        }
        self.record_modified(before);
        self.dirty = true;
        wanted.len()
    }

    /// 平移一批元素，整批记录为一个撤销步骤。
    ///
    /// 父子显示关系保持不变，几何仍为绝对经纬度；返回实际命中的元素数。
    // 批量平移复用 update_elements，因此只产生一个撤销步骤。
    pub fn translate_elements(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        dlon: f64,
        dlat: f64,
    ) -> usize {
        self.update_elements(ids, |element| element.translate(dlon, dlat))
    }

    /// 批量设置通用样式，整批记录为一个撤销步骤。
    pub fn set_elements_style(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        style: CommonStyle,
    ) -> usize {
        self.update_elements(ids, |element| element.set_style(style))
    }

    /// 批量设置可见性，整批记录为一个撤销步骤。
    pub fn set_elements_visible(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        visible: bool,
    ) -> usize {
        self.update_elements(ids, |element| element.set_visible(visible))
    }

    /// 设置单个元素的通用样式，返回是否找到元素。
    // 单元素样式入口；底层仍通过 element_mut 置脏。
    pub fn set_element_style(&mut self, id: ElementId, style: CommonStyle) -> bool {
        // 单元素样式入口，内部仍通过 element_mut 置脏。
        match self.element_mut(id) {
            Some(element) => {
                element.set_style(style);
                true
            }
            None => false,
        }
    }

    /// 设置单个元素的填充色，返回是否找到元素。
    pub fn set_element_fill(&mut self, id: ElementId, fill: [f32; 4]) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_fill(fill);
                true
            }
            None => false,
        }
    }

    /// 设置单个元素的描边色，返回是否找到元素。
    pub fn set_element_stroke(&mut self, id: ElementId, stroke: [f32; 4]) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_stroke(stroke);
                true
            }
            None => false,
        }
    }

    /// 设置单个元素的描边宽度（像素），返回是否找到元素。
    pub fn set_element_stroke_px(&mut self, id: ElementId, stroke_px: f32) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_stroke_px(stroke_px);
                true
            }
            None => false,
        }
    }

    /// 在屏幕空间拖动标签，返回是否找到可拖动的标签。
    ///
    /// 只改变标签的像素偏移，不移动地理锚点，因此引线仍然指向原位置。
    /// 独立标签图元与挂在其他元素上的标签都支持。
    // 标签偏移是屏幕空间量，不随相机缩放变化。
    pub fn drag_label(&mut self, id: ElementId, dx: f32, dy: f32) -> bool {
        // 标签图元与挂在其他元素上的标签走不同分支；两者都只改像素偏移。
        match self.element_mut(id) {
            Some(PlotElement::Label(element)) => element.drag_by(dx, dy),
            Some(element) => match element.label_mut() {
                Some(label) => {
                    label.offset_px[0] += dx;
                    label.offset_px[1] += dy;
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    /// 平移单个元素，返回是否找到元素。
    ///
    /// 与 [`Self::translate_elements`] 不同，这里不记录撤销步骤，适合
    /// 拖拽过程中的连续更新；提交时由调用方统一记录。
    pub fn translate_element(&mut self, id: ElementId, dlon: f64, dlat: f64) -> bool {
        // 不记录撤销：拖拽过程会连续调用，提交时由调用方统一记录。
        match self.element_mut(id) {
            Some(element) => {
                element.translate(dlon, dlat);
                true
            }
            None => false,
        }
    }

    /// 返回按绘制顺序排列的可见元素 id 列表。
    // 绘制列表是 draw_order 的 id 投影；真正排序在 draw_order 中，
    // 这里只做 O(n) 映射。
    pub fn draw_list(&self) -> Vec<ElementId> {
        self.draw_order()
            .into_iter()
            .map(|index| self.elements[index].id())
            .collect()
    }

    /// 返回按绘制顺序排列的元素下标（`elements` 的索引）。
    ///
    /// 排序键依次为：图层顺序、元素顺序、种类相位、元素 id。一次为每个
    /// 元素构造键，排序为 O(n log n)；若在比较器里反复做线性 id 查找，
    /// 一万个元素就会退化成数百毫秒，因此这里强调“键只构建一次”。
    // 排序键四元组：图层顺序、元素 order、种类相位、id。id 作为
    // 最后一级键保证全序，避免不稳定排序产生帧间抖动。
    pub fn draw_order(&self) -> Vec<usize> {
        // 元组键把四层排序规则编码在一起，避免多趟稳定排序。
        let mut entries: Vec<(i32, i32, u8, u64, usize)> = self
            .elements
            .iter()
            .enumerate()
            .filter(|(_, element)| self.is_effectively_visible_element(element))
            .map(|(index, element)| {
                (
                    self.layers.order_of(element.layer()),
                    element.order(),
                    element.kind().phase(),
                    element.id().0,
                    index,
                )
            })
            .collect();
        // 不稳定排序足够：id 是最后一级键，保证全序唯一。
        entries.sort_unstable_by_key(|entry| (entry.0, entry.1, entry.2, entry.3));
        entries.into_iter().map(|entry| entry.4).collect()
    }

    /// 返回包围盒与矩形相交的元素，**不考虑**可见性。
    ///
    /// 矩形格式为 `[lon_min, lat_min, lon_max, lat_max]`，传入顺序可以
    /// 颠倒，内部会归一化。是否过滤隐藏元素由调用方决定——框选通常要
    /// 报告矩形覆盖到的全部内容。
    /// 实现说明：矩形会先归一化，因此调用方可以传任意两个角点。
    pub fn box_select(&self, rect: [f64; 4]) -> Vec<ElementId> {
        // 允许调用方以任意两个角点描述矩形，先归一化成 min/max。
        let (lon_min, lat_min) = (rect[0].min(rect[2]), rect[1].min(rect[3]));
        let (lon_max, lat_max) = (rect[0].max(rect[2]), rect[1].max(rect[3]));
        self.elements
            .iter()
            .filter(|element| match element.bounds() {
                Some(bounds) => {
                    bounds[2] >= lon_min
                        && bounds[0] <= lon_max
                        && bounds[3] >= lat_min
                        && bounds[1] <= lat_max
                }
                None => false,
            })
            .map(|element| element.id())
            .collect()
    }
}

/// 进行中的拖拽：按下瞬间的形状原件，加上当时指针下的地理锚点。
///
/// 拖拽状态只保存“按下瞬间”的原件与锚点，不保存目标形状的实时副本：
/// 目标始终由文档持有，拖拽只按增量重写，因此不会出现两份互相漂移的
/// 几何。`moved` 决定手势结束时是否真正入撤销栈。
#[derive(Clone, Debug)]
struct ShapeDrag {
    /// 被拖拽形状的稳定 id。
    id: ShapeId,
    /// 按下时形状在分表中的位置；若拖拽过程中发生删除，会在
    /// `drag_to` 里重新定位。
    at: ShapeRef,
    /// 按下瞬间的形状快照，所有拖拽增量都相对它计算。
    origin: ShapeData,
    /// 按下时指针下的地理锚点。
    anchor: [f64; 2],
    /// 最近一次应用的经纬度增量。
    delta: [f64; 2],
    /// 是否发生过非零位移；决定 `end_drag` 是否记录撤销。
    moved: bool,
}

/// 可编辑的标绘文档：编辑形状、稳定 id、选择与撤销。
///
/// 所有编辑立即生效（场景下一帧会重建）；撤销栈只记录**已提交**的
/// 编辑，因此进行中的拖拽不会被半途撤销，没移动过的点击也不会占用
/// 一个撤销槽位。
///
/// ## 两套编辑存储
///
/// * `shapes` 是旧版演示形状的编辑目标（拖拽、删除、撤销都作用于它）；
/// * `elements` 是按图层/分组编辑的元素列表。
///
/// 渲染时先画旧形状，再按绘制顺序追加元素；因此没有元素的文档行为与
/// 旧版本完全一致。两套存储共享 [`Layers`]，图层顺序统一决定先后。
///
/// ## 不变量
///
/// * `index` 与 `elements` 同步：删除后必须 [`Self::rebuild_index`]；
/// * `selection` 只含存在的元素 id；
/// * `business` 的键值对与元素的 `business` 字段一致；
/// * `next_element` 单调递增，绝不复用已删除的 id。
#[derive(Clone, Debug)]
pub struct PlotDocument {
    /// 旧版形状数据；拖拽/删除/撤销直接修改这里。
    shapes: DemoShapes,
    /// 每种形状的 id 表，与形状向量按下标对齐。
    ids: [Vec<ShapeId>; ShapeKind::COUNT],
    /// 当前形状选择（与元素选择相互独立）。
    selected: Option<ShapeId>,
    /// 形状级撤销栈，保存整文档快照。
    undo: Vec<PlotSnapshot>,
    /// 进行中的拖拽状态。
    drag: Option<ShapeDrag>,
    /// 预拖拽快照；只有手势真正移动后才压入撤销栈。
    pending_undo: Option<PlotSnapshot>,
    /// 已提交的编辑次数（拖拽完成 + 删除），用于日志与测试。
    edits: u64,
    /// 平面图层表，持有图层顺序、分组、混合模式与不透明度。
    layers: Layers,
    /// 混合元素列表；每种类型保留自己的结构体与文件。
    elements: Vec<PlotElement>,
    /// 元素 id -> `elements` 下标，用于 O(1) 编辑查找。
    index: HashMap<ElementId, usize>,
    /// 宿主业务 id -> 元素 id，由 upsert 方法维护。
    business: HashMap<BusinessId, ElementId>,
    /// 活动图像图案表；当前只保留一个 id（0）。
    image_patterns: HashMap<ImagePatternId, ImagePattern>,
    /// 父子显示树；只影响可见性与级联，不改变几何。
    hierarchy: ElementHierarchy,
    /// 当前选中的元素 id 集合。
    selection: HashSet<ElementId>,
    /// 宿主复制/粘贴使用的内部剪贴板。
    clipboard: Vec<PlotElement>,
    /// 元素级撤销栈。
    element_undo: Vec<ElementCommand>,
    /// 元素级重做栈。
    element_redo: Vec<ElementCommand>,
    /// 是否记录元素级历史；导入大批形状时临时关闭。
    record_history: bool,
    /// 已开始但未提交的事务快照。
    pending_element_edit: Option<Vec<PlotElement>>,
    /// 单调递增的元素 id 源，永不复用。
    next_element: u64,
    /// 任何编辑都会置位；[`PlotScene::update`] 消费它，确保样式或
    /// 可见性变化能到达 GPU 缓冲区。
    dirty: bool,
    /// Business-id visibility overrides owned by the host control tree.
    business_visibility: BusinessVisibilityMask,
    /// Per-element geometry revision. Any mutable element access bumps it;
    /// PlotScene uses it to reuse cached element geometry.
    element_revisions: HashMap<ElementId, u64>,
    /// Source of element geometry revisions.
    next_element_revision: u64,
}

impl PlotDocument {
    /// 用旧版形状构造文档，并按 [`ShapeKind::ALL`] 顺序分配 id。
    ///
    /// 先给所有点编号，再是折线、多边形、扇区；id 单调递增且永不复用，
    /// 因此只要文档存活，id 就能稳定标识形状。元素存储初始为空，图层
    /// 使用默认图层。
    // id 按点、折线、多边形、扇区的顺序连续分配；每个类型内部
    // 递增，因此 locate 可以对该类型的 id 表做二分查找。
    pub fn new(shapes: DemoShapes) -> Self {
        // id 从 0 开始，按点、折线、多边形、扇区的顺序连续分配；
        // 每个类型内部单调递增，因此 locate 可以二分。
        // id 从 0 开始，按类型连续分配；每个类型内部单调递增。
        let mut next_id = 0u64;
        // 两层循环：外层按类型，内层按该类型的数量；id 连续递增。
        let mut ids: [Vec<ShapeId>; ShapeKind::COUNT] = std::array::from_fn(|_| Vec::new());
        for kind in ShapeKind::ALL {
            let count = shapes.counts()[kind.slot()];
            let mut table = Vec::with_capacity(count);
            for _ in 0..count {
                table.push(ShapeId(next_id));
                next_id += 1;
            }
            ids[kind.slot()] = table;
        }
        Self {
            shapes,
            ids,
            selected: None,
            undo: Vec::new(),
            drag: None,
            pending_undo: None,
            edits: 0,
            layers: Layers::new(),
            elements: Vec::new(),
            index: HashMap::new(),
            business: HashMap::new(),
            image_patterns: HashMap::new(),
            hierarchy: ElementHierarchy::default(),
            selection: HashSet::new(),
            clipboard: Vec::new(),
            element_undo: Vec::new(),
            element_redo: Vec::new(),
            record_history: true,
            pending_element_edit: None,
            next_element: 0,
            dirty: false,
            business_visibility: BusinessVisibilityMask::default(),
            element_revisions: HashMap::new(),
            next_element_revision: 0,
        }
    }

    /// 构造默认演示文档（[`DemoShapes::demo`]）。
    // 演示文档是默认构造，保证 PlotDocument::default() 可见。
    pub fn demo() -> Self {
        // 默认演示文档是唯一需要 DemoShapes 的构造入口。
        Self::new(DemoShapes::demo())
    }

    /// 只读访问底层形状数据。
    pub fn shapes(&self) -> &DemoShapes {
        // 返回底层形状的只读借用；修改必须走 translate/delete 等接口。
        &self.shapes
    }

    /// 形状总数（四种类型之和）。
    pub fn len(&self) -> usize {
        // 四种类型的计数求和；每次调用都会重新计算，但只有 4 个元素。
        self.shapes.counts().iter().sum()
    }

    /// 是否没有任何形状。
    pub fn is_empty(&self) -> bool {
        self.shapes.counts().iter().all(|count| *count == 0)
    }

    /// 已提交的编辑次数（拖拽完成 + 删除），用于日志与测试。
    pub fn edits(&self) -> u64 {
        // 编辑计数只统计已提交的操作，不包含撤销/重做本身。
        self.edits
    }

    /// 形状撤销栈深度。
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// 当前选中的形状 id。
    pub fn selected(&self) -> Option<ShapeId> {
        // 形状选择与元素选择是两套独立状态。
        self.selected
    }

    /// 各类型的形状数量，顺序与 [`ShapeKind::ALL`] 一致。
    pub fn counts(&self) -> [usize; ShapeKind::COUNT] {
        self.shapes.counts()
    }

    /// 返回某类型中指定下标的形状 id。
    ///
    /// 下标越界或类型槽位非法时返回 `None`。
    pub fn id_at(&self, at: ShapeRef) -> Option<ShapeId> {
        self.ids
            .get(at.kind.slot())
            .and_then(|table| table.get(at.index).copied())
    }

    /// 查找形状 id 当前所在的位置。
    ///
    /// 每个类型的 id 表按分配顺序单调递增，因此用二分查找 O(log n)；
    /// 四种类型最多查四次。删除中间形状后索引会前移，所以返回值只在
    /// 调用瞬间有效。
    // 四种类型逐一二分查找；id 在类型内单调递增是构造时保证的，
    // 删除中间元素不会破坏剩余 id 的单调性。
    pub fn locate(&self, id: ShapeId) -> Option<ShapeRef> {
        // 逐类型二分：id 表按分配顺序递增，删除中间元素不会破坏单调性。
        for kind in ShapeKind::ALL {
            let table = &self.ids[kind.slot()];
            // 四次二分查找，最多 O(4 log n)。
            if let Ok(index) = table.binary_search(&id) {
                return Some(ShapeRef::new(kind, index));
            }
        }
        None
    }

    /// 返回当前选中形状的位置。
    pub fn selected_ref(&self) -> Option<ShapeRef> {
        // selected 是 ShapeId，需要先 locate 才能得到类型与下标。
        self.selected.and_then(|id| self.locate(id))
    }

    /// 返回形状在“展平序号空间”中的位置。
    ///
    /// 展平顺序为点、折线、多边形、扇区拼接，与 CLI `--select-plot`
    /// 使用的序号一致。复杂度 O(类型数 + log n)。
    pub fn ordinal_of(&self, id: ShapeId) -> Option<usize> {
        let at = self.locate(id)?;
        // 展平序号只用于 CLI 选择，不参与内部索引。
        let mut ordinal = 0;
        for kind in ShapeKind::ALL {
            if kind == at.kind {
                return Some(ordinal + at.index);
            }
            // 展平序号 = 前面所有类型的数量 + 当前类型内下标。
            ordinal += self.ids[kind.slot()].len();
        }
        None
    }

    /// 返回展平序号对应的形状 id。
    ///
    /// 与 [`Self::ordinal_of`] 互逆；序号越界返回 `None`。
    pub fn id_by_ordinal(&self, ordinal: usize) -> Option<ShapeId> {
        let mut remaining = ordinal;
        for kind in ShapeKind::ALL {
            let table = &self.ids[kind.slot()];
            if remaining < table.len() {
                return Some(table[remaining]);
            }
            remaining -= table.len();
        }
        None
    }

    /// 克隆文档中的一个形状。
    ///
    /// 点与扇区是 `Copy`，折线与多边形会深拷贝顶点；返回的 [`ShapeData`]
    /// 与文档解耦，修改它不会影响文档。
    pub fn data(&self, id: ShapeId) -> Option<ShapeData> {
        // 点与扇区是 Copy，直接复制；折线/多边形深拷贝顶点，避免共享。
        let at = self.locate(id)?;
        Some(match at.kind {
            ShapeKind::Point => ShapeData::Point(self.shapes.points[at.index]),
            ShapeKind::Polyline => ShapeData::Polyline(self.shapes.polylines[at.index].clone()),
            ShapeKind::Polygon => ShapeData::Polygon(self.shapes.polygons[at.index].clone()),
            ShapeKind::Sector => ShapeData::Sector(self.shapes.sectors[at.index]),
        })
    }

    /// 返回形状的地理锚点。
    ///
    /// 点/扇区取自身位置，折线/多边形取顶点平均值（[`ring_center`]），
    /// 因此跨越对经线的环也能得到合理中心。
    pub fn shape_center(&self, id: ShapeId) -> Option<[f64; 2]> {
        // 点/扇区取自身锚点；路径取顶点圆周均值，跨接缝也合理。
        let at = self.locate(id)?;
        // 路径中心取顶点圆周均值；点/扇区直接取自身坐标。
        Some(match at.kind {
            ShapeKind::Point => {
                let point = &self.shapes.points[at.index];
                [point.lon, point.lat]
            }
            ShapeKind::Polyline => ring_center(&self.shapes.polylines[at.index].points),
            ShapeKind::Polygon => ring_center(&self.shapes.polygons[at.index].ring),
            ShapeKind::Sector => {
                let sector = &self.shapes.sectors[at.index];
                [sector.lon, sector.lat]
            }
        })
    }

    /// 选择或清除形状选择，返回选择是否发生变化。
    ///
    /// 传入不存在的 id 会清空选择而不是报错；重复选择同一形状返回
    /// `false`，避免无谓的几何重建。
    pub fn select(&mut self, id: Option<ShapeId>) -> bool {
        let id = match id {
            Some(id) if self.locate(id).is_some() => Some(id),
            _ => None,
        };
        if self.selected == id {
            return false;
        }
        self.selected = id;
        true
    }

    /// 对形状、id 表与选择做一份完整快照。
    // 快照只复制形状、id 表与选择，元素/图层不在形状撤销范围内。
    pub fn snapshot(&self) -> PlotSnapshot {
        // 快照只复制形状、id 表与选择；图层/元素不在形状撤销范围内。
        PlotSnapshot {
            shapes: self.shapes.clone(),
            ids: self.ids.clone(),
            selected: self.selected,
        }
    }

    /// 从快照恢复形状、id 表与选择。
    ///
    /// 图层、分组与元素存储不在快照内，因此这里不会回滚元素级编辑；
    /// 元素撤销请用 [`Self::undo_element_edit`]。
    pub fn restore(&mut self, snapshot: &PlotSnapshot) {
        // 恢复只覆盖形状、id 表与选择；图层/元素不在形状快照内。
        self.shapes = snapshot.shapes.clone();
        self.ids = snapshot.ids.clone();
        self.selected = snapshot.selected;
    }

    /// 删除当前选中的形状，返回被删除的 id。
    ///
    /// 删除会同步移除对应类型的 id，并把删除前的完整快照压入撤销栈；
    /// 成功后清空选择。没有选中或 id 已失效时返回 `None`。
    // 删除前先拍整文档快照：形状、id 表与选择都要恢复，否则撤销后
    // 选择可能指向已不存在的形状。
    pub fn delete_selected(&mut self) -> Option<ShapeId> {
        let id = self.selected?;
        let at = self.locate(id)?;
        let snapshot = self.snapshot();
        match at.kind {
            ShapeKind::Point => {
                self.shapes.points.remove(at.index);
            }
            ShapeKind::Polyline => {
                self.shapes.polylines.remove(at.index);
            }
            ShapeKind::Polygon => {
                self.shapes.polygons.remove(at.index);
            }
            ShapeKind::Sector => {
                self.shapes.sectors.remove(at.index);
            }
        }
        // 删除形状后 ids 表同步删除，否则 locate 会命中错误下标。
        self.ids[at.kind.slot()].remove(at.index);
        // 删除形状后 id 表同步删除，保持下标对齐。
        self.selected = None;
        self.push_undo(snapshot);
        self.edits += 1;
        Some(id)
    }

    /// 从光标下的地理点开始拖拽指定形状，返回是否成功进入拖拽态。
    ///
    /// `anchor` 是按下时指针对应的经纬度；拖拽期间只应用相对增量，因此
    /// 长手势不会因逐帧累加而漂移。进入拖拽时保存一份快照，但只有真正
    /// 移动后才压入撤销栈。
    // 拖拽开始只保存快照而不入栈；如果手势没有移动，end_drag 会
    // 丢弃快照，因此单击不会污染撤销历史。
    pub fn begin_drag(&mut self, id: ShapeId, anchor: [f64; 2]) -> bool {
        let Some(at) = self.locate(id) else {
            return false;
        };
        let Some(origin) = self.data(id) else {
            return false;
        };
        self.pending_undo = Some(self.snapshot());
        self.drag = Some(ShapeDrag {
            id,
            at,
            origin,
            anchor,
            delta: [0.0; 2],
            moved: false,
        });
        true
    }

    /// 返回当前拖拽的起始地理锚点；没有拖拽时返回 `None`。
    pub fn drag_anchor(&self) -> Option<[f64; 2]> {
        self.drag.as_ref().map(|drag| drag.anchor)
    }

    /// 把被拖拽形状移动到 `origin + delta`，返回是否改写了文档。
    ///
    /// 增量是相对按下位置的地理度数，重复应用同一增量是幂等的；非有限
    /// 增量会被忽略。指针未移动（增量相同）时直接返回 `false`，避免每帧
    /// 重建几何。
    // 增量相对按下位置，而不是相对上一帧；重复应用同一增量是幂等
    // 的，长手势不会因逐帧累加产生漂移。
    pub fn drag_to(&mut self, delta: [f64; 2]) -> bool {
        if self.drag.as_ref().is_none_or(|drag| drag.delta == delta) {
            // 没有抓取目标，或指针确实没动：不需要重建几何。
            // 增量相同说明指针没动，直接返回 false，避免无谓重建。
            return false;
        }
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        let mut changed = false;
        if delta[0].is_finite()
            && delta[1].is_finite()
            && let Some(at) = self.locate(drag.id)
        {
            let mut data = drag.origin.clone();
            data.translate(delta[0], delta[1]);
            drag.at = at;
            drag.delta = delta;
            if delta[0] != 0.0 || delta[1] != 0.0 {
                drag.moved = true;
            }
            self.write(at, data);
            changed = true;
        }
        self.drag = Some(drag);
        changed
    }

    /// 结束拖拽，返回提交编辑的形状 id。
    ///
    /// 只有手势确实移动过（`moved`）才把预拖拽快照压入撤销栈并计数；
    /// 没移动的点击不产生撤销步骤。返回 `None` 表示没有拖拽或未移动。
    // 只有 moved 为真才提交：这同时覆盖“按下后原地释放”和“拖拽
    // 过程中被删除”两种情况。
    pub fn end_drag(&mut self) -> Option<ShapeId> {
        let drag = self.drag.take()?;
        let snapshot = self.pending_undo.take();
        if !drag.moved {
            return None;
        }
        if let Some(snapshot) = snapshot {
            self.push_undo(snapshot);
        }
        self.edits += 1;
        Some(drag.id)
    }

    /// 撤销最近一次形状编辑，返回是否成功。
    ///
    /// 撤销会先取消进行中的拖拽与待提交快照，再恢复整文档快照；因此
    /// 撤销后的选择也回到编辑前。栈空时返回 `false` 且不改动选择。
    // 撤销前取消进行中的拖拽：否则恢复快照后拖拽状态仍指向旧几何，
    // 下一次 drag_to 会把形状写回错误位置。
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.drag = None;
        self.pending_undo = None;
        self.restore(&snapshot);
        self.edits += 1;
        true
    }

    /// 一次性平移形状并立即提交为一次编辑。
    ///
    /// 这是脚本化编辑与测试的便捷入口；交互路径使用
    /// [`Self::begin_drag`] + [`Self::drag_to`] + [`Self::end_drag`]，
    /// 以便把整个手势合并成一个撤销步骤。
    pub fn translate_shape(&mut self, id: ShapeId, delta: [f64; 2]) -> bool {
        if !self.begin_drag(id, [0.0, 0.0]) {
            return false;
        }
        self.drag_to(delta);
        self.end_drag().is_some()
    }

    /// 把形状数据写回文档的指定槽位。
    ///
    /// 类型必须与槽位一致，否则拒绝写入并记录警告——这能防止 id 表与
    /// 形状向量错位。写入本身不记录撤销，由调用方决定何时快照。
    // 写入前校验类型：id 表与形状向量必须按类型对齐，错位写入会
    // 让后续所有 locate 失效。类型不符时只记警告并丢弃。
    fn write(&mut self, at: ShapeRef, data: ShapeData) {
        // 写入前先校验类型：id 表与形状向量必须按类型对齐。
        if data.kind() != at.kind {
            // 类型不符时只记警告并丢弃，绝不写错槽位。
            log::warn!(
                "plot document: refusing to write a {} into the {} slot",
                data.kind().label(),
                at.kind.label()
            );
            return;
        }
        match data {
            ShapeData::Point(point) => self.shapes.points[at.index] = point,
            ShapeData::Polyline(polyline) => self.shapes.polylines[at.index] = polyline,
            ShapeData::Polygon(polygon) => self.shapes.polygons[at.index] = polygon,
            ShapeData::Sector(sector) => self.shapes.sectors[at.index] = sector,
        }
    }

    /// 把快照压入撤销栈，并在超过 [`UNDO_DEPTH`] 时丢弃最旧条目。
    // 栈满时丢弃最旧条目；索引 0 是 O(n) 移动，但 UNDO_DEPTH 只有
    // 64，代价可以接受。
    fn push_undo(&mut self, snapshot: PlotSnapshot) {
        if self.undo.len() == UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
    }
}

impl Default for PlotDocument {
    /// 默认文档即演示文档，便于 `PlotDocument::default()` 直接得到可见
    /// 内容。
    fn default() -> Self {
        // 默认构造演示文档，保证 PlotDocument::default() 可见。
        Self::demo()
    }
}

/// 平移一整条路径的每个顶点：经度归一化、纬度直接相加。
///
/// 经度逐个归一化而不是整体平移，保证跨对经线的路径仍落在合法范围。
fn translate_path(points: &mut [[f64; 2]], dlon: f64, dlat: f64) {
    for point in points {
        point[0] = normalize_lon(point[0] + dlon);
        point[1] += dlat;
    }
}

/// 把经度归一化到 `[-180, 180)`。
///
/// 用 `rem_euclid` 而不是取余，保证负角度也落在正区间；极小负输入
/// 可能让结果恰好等于 360，因此再判一次 `>= 180` 并减一圈。
fn normalize_lon(lon: f64) -> f64 {
    let wrapped = (lon + 180.0).rem_euclid(360.0) - 180.0;
    // 极小负输入可能让 rem_euclid 返回恰好 360，需要再归一化一次。
    if wrapped >= 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

/// 返回与 `reference` 最接近的 `lon` 等价经度。
///
/// 结果可能超出 `[-180, 180)`（例如 179 的邻域会返回 181）；这是
/// 有意为之：构造跨越对经线的环时，连续的角度值比“合法范围”更
/// 重要，最终写回坐标时再统一归一化。
fn nearest_lon(lon: f64, reference: f64) -> f64 {
    lon + 360.0 * ((reference - lon) / 360.0).round()
}

/// 一段连续的绘制批次，属于同一图层与同一绘制相位。
///
/// 按顺序重放这些分组，才能让低序图层压在高序图层之下，即使两者
/// 使用不同的图元类型。`fill`/`lines`/`points` 是三个批次中的半开
/// 区间 `[start, end)`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawGroup {
    /// 图层 id 的原始数值，仅用于排序与调试。
    pub layer: u32,
    /// 绘制相位：点/线/填充在层内的固定先后。
    pub phase: u8,
    /// 该段使用的混合模式。
    pub blend: BlendMode,
    /// 填充顶点的区间 `[start, end)`。
    pub fill: (u32, u32),
    /// 线段实例的区间。
    pub lines: (u32, u32),
    /// 点实例的区间。
    pub points: (u32, u32),
}

impl DrawGroup {
    /// 判断三个区间是否都为空。
    ///
    /// 只有图标/标签的图层可能产生空分组，构建结束后会被过滤掉，避免
    /// 生成零长度的 draw call。
    fn is_empty(&self) -> bool {
        self.fill.0 == self.fill.1 && self.lines.0 == self.lines.1 && self.points.0 == self.points.1
    }
}

/// CPU 端三角化结果：三个批次，每个批次一次上传。
/// Cached geometry contribution of one element.
#[derive(Default)]
pub struct CachedElementGeometry {
    revision: u64,
    layer_opacity: f32,
    fill: Vec<PlotVertex>,
    lines: Vec<PlotLineInstance>,
    points: Vec<PlotPointInstance>,
}

/// Element-id keyed cache used by `PlotScene`.
#[derive(Default)]
pub struct ElementGeometryCache {
    entries: HashMap<ElementId, CachedElementGeometry>,
    hits: u64,
    misses: u64,
}

impl ElementGeometryCache {
    fn get(
        &mut self,
        id: ElementId,
        revision: u64,
        layer_opacity: f32,
    ) -> Option<&CachedElementGeometry> {
        let hit = self.entries.get(&id).is_some_and(|entry| {
            entry.revision == revision && entry.layer_opacity == layer_opacity
        });
        if hit {
            self.hits = self.hits.saturating_add(1);
        } else {
            self.misses = self.misses.saturating_add(1);
        }
        self.entries
            .get(&id)
            .filter(|entry| entry.revision == revision && entry.layer_opacity == layer_opacity)
    }

    fn insert(
        &mut self,
        id: ElementId,
        revision: u64,
        layer_opacity: f32,
        fill: &[PlotVertex],
        lines: &[PlotLineInstance],
        points: &[PlotPointInstance],
    ) {
        self.entries.insert(
            id,
            CachedElementGeometry {
                revision,
                layer_opacity,
                fill: fill.to_vec(),
                lines: lines.to_vec(),
                points: points.to_vec(),
            },
        );
    }

    fn retain_ids(&mut self, live: &HashSet<ElementId>) {
        self.entries.retain(|id, _| live.contains(id));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }
}

/// CPU tessellation result for the three plot batches.
#[derive(Clone, Debug, Default)]
pub struct PlotGeometry {
    /// 填充顶点。
    pub fill: Vec<PlotVertex>,
    /// 线段实例。
    pub lines: Vec<PlotLineInstance>,
    /// 点实例。
    pub points: Vec<PlotPointInstance>,
    /// 按绘制顺序排列的批次区间；空表示旧形状路径（整批一次绘制）。
    pub groups: Vec<DrawGroup>,
}

impl PlotGeometry {
    /// 返回三个批次在锚定平面米空间中的 x 范围 `[min, max]`。
    ///
    /// 只对 [`SceneMode::Plane`] 有意义（`z = 0`）；球面顶点是绝对 ECEF，
    /// 不能按 x 做世界副本裁剪。没有顶点时返回 `[0, 0]`。
    fn x_bounds(&self) -> [f64; 2] {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        // 闭包累加 min/max；遍历三个批次的所有端点。
        let mut include = |x: f32| {
            min = min.min(x as f64);
            max = max.max(x as f64);
        };
        for vertex in &self.fill {
            include(vertex.position[0]);
        }
        for line in &self.lines {
            include(line.a[0]);
            include(line.b[0]);
        }
        for point in &self.points {
            include(point.center[0]);
        }
        if min.is_finite() {
            [min, max]
        } else {
            [0.0, 0.0]
        }
    }

    /// 构造演示几何，不依赖文档。
    ///
    /// 保留为纯形状入口（验收工具与测试使用）；实时场景通过
    /// [`Self::from_document`] 重建，以便带上选择高亮与元素。
    #[allow(dead_code)]
    // 演示几何不读取文档，因此没有选择高亮与分层元素。
    pub fn demo(mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        // 演示几何不读取文档，因此没有选择高亮与分层元素。
        Self::from_shapes(&DemoShapes::demo(), mode, ellipsoid)
    }

    /// 对给定形状做三角化，不带任何选择高亮。
    #[allow(dead_code)]
    pub fn from_shapes(shapes: &DemoShapes, mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        // 纯形状入口不带选择；selected 传 None。
        Self::from_shapes_selected(shapes, None, mode, ellipsoid)
    }

    /// 三角化整个文档，并给选中的形状重新着色。
    ///
    /// 先构建旧版形状批次，再按绘制顺序追加元素；两类数据共享同一组
    /// 三个缓冲区，因此没有元素的文档与旧行为逐字节一致。
    pub fn from_document(document: &PlotDocument, mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        // 先形状后元素：旧路径的批次在前，元素追加在后。
        let mut geometry =
            Self::from_shapes_selected(document.shapes(), document.selected_ref(), mode, ellipsoid);
        geometry.push_elements(&Projector::new(mode, ellipsoid), document, None);
        geometry
    }

    /// Like [`Self::from_document`], but reuses per-element geometry from
    /// `cache` when its revision and layer opacity are unchanged.
    pub fn from_document_cached(
        document: &PlotDocument,
        mode: SceneMode,
        ellipsoid: Ellipsoid,
        cache: &mut ElementGeometryCache,
    ) -> Self {
        let mut geometry =
            Self::from_shapes_selected(document.shapes(), document.selected_ref(), mode, ellipsoid);
        geometry.push_elements(&Projector::new(mode, ellipsoid), document, Some(cache));
        geometry
    }

    /// 按绘制顺序追加分层元素。
    ///
    /// 点、线、面复用现有的三个批次；图标与标签由模型承载，但 GPU 通道
    /// 尚未接入，因此不产生几何，也不增加 draw call。
    ///
    /// 每个新的“图层 + 顺序 + 相位 + 混合模式”组合都会开启一个
    /// [`DrawGroup`]，批次因此是按顺序可重放的连续区间。
    // 分组键包含混合模式：同一图层切换混合模式时必须断组，
    // 否则相邻图元会被错误地按同一种混合方式绘制。
    fn push_elements(
        &mut self,
        projector: &Projector,
        document: &PlotDocument,
        mut cache: Option<&mut ElementGeometryCache>,
    ) {
        // 记录当前分组的键；键变化时关闭旧分组并开启新分组。
        // 当前分组键初始为空；第一个元素一定会触发“关闭旧组 + 开启新组”。
        // Order is not part of the key: draw_order already appends elements in
        // their exact order, so one draw can preserve ordering while covering
        // many different order values. Only layer/phase/blend force a new pass.
        let mut current: Option<(u32, u8, BlendMode)> = None;
        for index in document.draw_order() {
            let element = &document.elements()[index];
            let emphasis = element.emphasis();
            // 图层/相位变化意味着必须换一个绘制分组，否则混合模式会串到
            // 相邻图层。分组区间在开启时先记为空，绘制过程中由 close_group
            // 逐步扩展到当前长度。
            let layer = document.layers().layer(element.layer());
            let blend = layer
                .map(|layer| layer.blend_mode)
                .unwrap_or(BlendMode::Normal);
            let key = (element.layer().0, element.kind().phase(), blend);
            // 先关闭上一组（把 end 更新到当前长度），再开启新组。
            // 分组键变化时先扩展旧组终点，再以当前批次长度作为新组起点；
            // 区间是半开的，因此空组 start == end。
            if current != Some(key) {
                self.close_group();
                self.groups.push(DrawGroup {
                    layer: key.0,
                    phase: key.1,
                    blend: key.2,
                    fill: (self.fill.len() as u32, self.fill.len() as u32),
                    lines: (self.lines.len() as u32, self.lines.len() as u32),
                    points: (self.points.len() as u32, self.points.len() as u32),
                });
                current = Some(key);
            }
            // 图标/标签没有 GPU 几何，跳过；但分组已经在上面开启，最后会被
            // is_empty 过滤掉。
            if let PlotElement::Icon(_) | PlotElement::Label(_) = element {
                continue;
            }
            // 图层不透明度在编辑时可能越界，这里夹取到 [0,1] 后乘到 alpha。
            let opacity = layer
                .map(|layer| layer.opacity.clamp(0.0, 1.0))
                .unwrap_or(1.0);
            let dim = |color: [f32; 4]| [color[0], color[1], color[2], color[3] * opacity];
            let element_id = element.id();
            let revision = document.element_revision(element_id);
            // Point geometry is one tiny instance; caching it would add more
            // map/alloc overhead than it saves. Lines and fills are expensive
            // to tessellate, so they participate in the element cache.
            let cacheable = !matches!(element, PlotElement::Point(_));
            if cacheable
                && let Some(cache) = cache.as_deref_mut()
                && let Some(hit) = cache.get(element_id, revision, opacity)
            {
                self.fill.extend_from_slice(&hit.fill);
                self.lines.extend_from_slice(&hit.lines);
                self.points.extend_from_slice(&hit.points);
                continue;
            }
            let fill_start = self.fill.len();
            let line_start = self.lines.len();
            let point_start = self.points.len();
            match element {
                // 点：屏幕空间四边形，位置抬升 LIFT_POINT_M；强调级别只改变直径。
                // 点分支：位置抬升 LIFT_POINT_M，直径乘强调权重；形状编码进入
                // params.x，其余分量预留。
                PlotElement::Point(point) => {
                    let position = point.position();
                    let projected =
                        projector.project(position[0], position[1], 0.0, 0.0, LIFT_POINT_M);
                    self.points.push(PlotPointInstance {
                        center: [
                            projected[0],
                            projected[1],
                            projected[2],
                            point.size_px * emphasis.weight(),
                        ],
                        color: dim(point.resolved_stroke()),
                        params: [point.shape.code(), 0.0, 0.0, 0.0],
                    });
                }
                // 线：先把地理点转成相对中心的局部米制路径，再逐段实例化。
                // 线分支：局部路径逐段实例化，箭头头部单独走填充批次。
                PlotElement::Line(line) => {
                    if line.points.len() < 2 {
                        continue;
                    }
                    let center = ring_center(&line.points);
                    let local = local_path(projector, &line.points, center);
                    self.push_segments_styled(
                        projector,
                        center,
                        &local,
                        line.resolved_stroke_px(),
                        dim(line.resolved_stroke()),
                        line.dash,
                    );
                    // 箭头头部是独立三角形：尺寸为 0 或类型为 None 时跳过。
                    if line.arrow_size_m > 0.0 && line.arrows != LineArrow::None {
                        let color = dim(line.resolved_stroke());
                        if line.arrows.end() {
                            self.push_line_arrowhead(
                                projector,
                                center,
                                &local,
                                false,
                                line.arrow_size_m,
                                line.arrow_head_width_m,
                                color,
                            );
                        }
                        if line.arrows.start() {
                            self.push_line_arrowhead(
                                projector,
                                center,
                                &local,
                                true,
                                line.arrow_size_m,
                                line.arrow_head_width_m,
                                color,
                            );
                        }
                    }
                }
                // 面：填充 + 闭合描边；填充可能走位图路径或图案三角化。
                // 面分支：填充可能走位图路径；描边用闭合环，避免缺最后一条边。
                PlotElement::Area(area) => {
                    if area.ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&area.ring);
                    let local = local_path(projector, &area.ring, center);
                    if let Some((_image, tile, offset, rotation)) =
                        Self::image_for_fill(area.fill_style, document)
                    {
                        self.push_polygon_image_gpu(
                            projector, center, &local, tile, offset, rotation,
                        );
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(area.resolved_fill()),
                            area.fill_style,
                        );
                    }
                    // 描边用闭合环（首点追加到末尾），否则最后一条边会缺失。
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        area.resolved_stroke_px(),
                        dim(area.resolved_stroke()),
                        area.dash,
                    );
                }
                // 箭头轮廓本身是一个多边形，额外再画顶点箭头（如果启用）。
                // 箭头分支：轮廓按面填充，再按需在每个内部顶点叠加一个小箭头。
                PlotElement::Arrow(arrow) => {
                    let ring = arrow.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let Some((_image, tile, offset, rotation)) =
                        Self::image_for_fill(arrow.fill_style, document)
                    {
                        self.push_polygon_image_gpu(
                            projector, center, &local, tile, offset, rotation,
                        );
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(arrow.resolved_fill()),
                            arrow.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        arrow.resolved_stroke_px(),
                        dim(arrow.resolved_stroke()),
                        DashStyle::Solid,
                    );
                    // 每个内部顶点处画一个前向箭头，构成“沿线箭头”效果。
                    if arrow.vertex_heads && arrow.points.len() > 2 {
                        let color = dim(arrow.resolved_fill());
                        let size = arrow.head_length_m.max(arrow.width_m * 4.0);
                        let width = arrow.head_width_m.max(arrow.width_m * 1.6);
                        for index in 1..arrow.points.len() - 1 {
                            let pair = [arrow.points[index - 1], arrow.points[index]];
                            self.push_line_arrowhead(
                                projector, center, &pair, false, size, width, color,
                            );
                        }
                    }
                }
                // 矩形：与面相同的填充/描边路径，几何由矩形的 ring() 生成。
                // 矩形分支：几何由 rectangle.ring() 展开，填充/描边与面一致。
                PlotElement::Rectangle(rectangle) => {
                    let ring = rectangle.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let FillStyle::Image {
                        pattern,
                        tile,
                        offset,
                        rotation_deg,
                    } = rectangle.fill_style
                        && document.image_pattern(pattern).is_some()
                    {
                        self.push_polygon_image_gpu(
                            projector,
                            center,
                            &local,
                            tile,
                            offset,
                            rotation_deg,
                        );
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(rectangle.resolved_fill()),
                            rectangle.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        rectangle.resolved_stroke_px(),
                        dim(rectangle.resolved_stroke()),
                        rectangle.dash,
                    );
                }
                // 椭圆：ring() 已经按长短轴采样成多边形。
                // 椭圆分支：ring() 已按长短轴采样，后续处理与面完全相同。
                PlotElement::Ellipse(ellipse) => {
                    let ring = ellipse.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let Some((_image, tile, offset, rotation)) =
                        Self::image_for_fill(ellipse.fill_style, document)
                    {
                        self.push_polygon_image_gpu(
                            projector, center, &local, tile, offset, rotation,
                        );
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(ellipse.resolved_fill()),
                            ellipse.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        ellipse.resolved_stroke_px(),
                        dim(ellipse.resolved_stroke()),
                        ellipse.dash,
                    );
                }
                // 圆弧只有描边，没有填充；路径点由弧参数采样得到。
                // 圆弧分支：只有描边，path() 按起止角采样。
                PlotElement::Arc(arc) => {
                    let path = arc.path();
                    if path.len() < 2 {
                        continue;
                    }
                    let center = arc.position();
                    let local = local_path(projector, &path, center);
                    self.push_segments_styled(
                        projector,
                        center,
                        &local,
                        arc.resolved_stroke_px(),
                        dim(arc.resolved_stroke()),
                        arc.dash,
                    );
                }
                // 曲线：闭合曲线按面处理，开放曲线按线处理并可带箭头。
                // 曲线分支：开链按线处理并可带箭头，闭合链按面处理。
                PlotElement::Curve(curve) => {
                    let path = curve.path();
                    if path.len() < 2 {
                        continue;
                    }
                    let center = curve.position();
                    let local = local_path(projector, &path, center);
                    // is_closed 决定是否需要填充与闭合描边。
                    if curve.is_closed() {
                        if let Some((_image, tile, offset, rotation)) =
                            Self::image_for_fill(curve.fill_style, document)
                        {
                            self.push_polygon_image_gpu(
                                projector, center, &local, tile, offset, rotation,
                            );
                        } else {
                            self.push_fill_styled(
                                projector,
                                center,
                                &local,
                                true,
                                dim(curve.resolved_fill()),
                                curve.fill_style,
                            );
                        }
                        let mut outline = local.clone();
                        outline.push(local[0]);
                        self.push_segments_styled(
                            projector,
                            center,
                            &outline,
                            curve.resolved_stroke_px(),
                            dim(curve.resolved_stroke()),
                            curve.dash,
                        );
                    } else {
                        self.push_segments_styled(
                            projector,
                            center,
                            &local,
                            curve.resolved_stroke_px(),
                            dim(curve.resolved_stroke()),
                            curve.dash,
                        );
                        if curve.arrow_size_m > 0.0 && curve.arrows != LineArrow::None {
                            let color = dim(curve.resolved_stroke());
                            if curve.arrows.end() {
                                self.push_line_arrowhead(
                                    projector,
                                    center,
                                    &local,
                                    false,
                                    curve.arrow_size_m,
                                    curve.arrow_head_width_m,
                                    color,
                                );
                            }
                            if curve.arrows.start() {
                                self.push_line_arrowhead(
                                    projector,
                                    center,
                                    &local,
                                    true,
                                    curve.arrow_size_m,
                                    curve.arrow_head_width_m,
                                    color,
                                );
                            }
                        }
                    }
                }
                // 搜索区域：几何由 kind 在 ring() 中展开，这里只负责填充/描边。
                // 搜索区域分支：ring() 按 kind 展开，填充/描边与面一致。
                PlotElement::SearchArea(area) => {
                    let ring = area.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let Some((_image, tile, offset, rotation)) =
                        Self::image_for_fill(area.fill_style, document)
                    {
                        self.push_polygon_image_gpu(
                            projector, center, &local, tile, offset, rotation,
                        );
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(area.resolved_fill()),
                            area.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        area.resolved_stroke_px(),
                        dim(area.resolved_stroke()),
                        area.dash,
                    );
                }
                // 扇区：优先走位图填充，否则按平面/球面两种路径处理。
                // 扇区分支：位图优先；球面模式单独处理，避免极区局部坐标系。
                PlotElement::Sector(sector) => {
                    let ring = sector.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    // 位图填充需要 UV，扇区与普通面共用同一条 GPU 纹理路径。
                    if let Some((_image, tile, offset, rotation)) =
                        Self::image_for_fill(sector.fill_style, document)
                    {
                        let center = ring_center(&ring);
                        let local = local_path(projector, &ring, center);
                        self.push_polygon_image_gpu(
                            projector, center, &local, tile, offset, rotation,
                        );
                        let mut outline = local.clone();
                        outline.push(local[0]);
                        self.push_segments_styled(
                            projector,
                            center,
                            &outline,
                            sector.resolved_stroke_px(),
                            dim(sector.resolved_stroke()),
                            sector.dash,
                        );
                        continue;
                    }
                    // 球面扇区不能用局部东/北坐标系：极区该坐标系奇异且严重畸变，
                    // 因此直接用地理环投影到 ECEF。
                    if projector.mode == SceneMode::Globe {
                        self.push_globe_sector(
                            projector,
                            [sector.lon, sector.lat],
                            &ring,
                            sector.is_full_circle(),
                            dim(sector.resolved_fill()),
                            sector.fill_style,
                            dim(sector.resolved_stroke()),
                            sector.resolved_stroke_px(),
                            sector.dash,
                        );
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    self.push_fill_styled(
                        projector,
                        center,
                        &local,
                        true,
                        dim(sector.resolved_fill()),
                        sector.fill_style,
                    );
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        sector.resolved_stroke_px(),
                        dim(sector.resolved_stroke()),
                        sector.dash,
                    );
                }
                // 图标/标签已在上方 continue，这里只是让 match 完整。
                PlotElement::Icon(_) | PlotElement::Label(_) => {}
            }
            if cacheable && let Some(cache) = cache.as_deref_mut() {
                cache.insert(
                    element_id,
                    revision,
                    opacity,
                    &self.fill[fill_start..],
                    &self.lines[line_start..],
                    &self.points[point_start..],
                );
            }
        }
        self.close_group();
        // 移除只包含图标/标签的空分组，避免零长度 draw call。
        self.groups.retain(|group| !group.is_empty());
    }

    /// 把当前分组的结束位置扩展到三个批次的当前长度。
    ///
    /// 每遇到新的分组键或遍历结束都会调用；区间是半开的，因此空分组
    /// 的 start == end。
    fn close_group(&mut self) {
        // 区间终点取当前长度；start 在分组创建时记录。
        if let Some(group) = self.groups.last_mut() {
            group.fill.1 = self.fill.len() as u32;
            group.lines.1 = self.lines.len() as u32;
            group.points.1 = self.points.len() as u32;
        }
    }

    /// 把旧版形状三角化成三个批次，并给 `selected` 加高亮。
    ///
    /// 高亮不增加 draw call：选中的面改染填充与描边颜色，选中的线多画
    /// 一遍更宽的半透明光晕再加清晰描边，选中的点额外生成一个光晕
    /// 实例。全部仍落在同样的三个顶点/实例缓冲区里。
    // 高亮不新增批次：面改颜色、线加一层光晕、点加一个实例；
    // 因此选中态不会改变 draw call 数量。
    pub fn from_shapes_selected(
        shapes: &DemoShapes,
        selected: Option<ShapeRef>,
        mode: SceneMode,
        ellipsoid: Ellipsoid,
    ) -> Self {
        // 投影器同时决定平面/球面两种坐标空间。
        let projector = Projector::new(mode, ellipsoid);
        let mut geometry = Self::default();
        let is_selected =
            |kind: ShapeKind, index: usize| selected == Some(ShapeRef::new(kind, index));

        // 点：选中时先光晕后本体，利用实例顺序让亮色压在光晕上。
        // 点：选中时先生成光晕实例，再生成本体，利用实例顺序叠加。
        for (index, point) in shapes.points.iter().enumerate() {
            let position = projector.project(point.lon, point.lat, 0.0, 0.0, LIFT_POINT_M);
            if is_selected(ShapeKind::Point, index) {
                // 点管线按实例顺序混合，因此光晕先入队，本体后入队。
                geometry.points.push(PlotPointInstance {
                    center: [
                        position[0],
                        position[1],
                        position[2],
                        point.size_px * SELECT_POINT_HALO_SCALE,
                    ],
                    color: SELECT_GLOW,
                    params: [0.0, 0.0, 0.0, 0.0],
                });
                geometry.points.push(PlotPointInstance {
                    center: [
                        position[0],
                        position[1],
                        position[2],
                        point.size_px * SELECT_POINT_SCALE,
                    ],
                    color: SELECT_POINT,
                    params: [0.0, 0.0, 0.0, 0.0],
                });
            } else {
                geometry.points.push(PlotPointInstance {
                    center: [position[0], position[1], position[2], point.size_px],
                    color: point.color,
                    params: [0.0, 0.0, 0.0, 0.0],
                });
            }
        }

        // 折线：选中时画两层（宽光晕 + 清晰描边），否则一层。
        // 折线：选中时多画一层更宽的半透明光晕。
        for (index, polyline) in shapes.polylines.iter().enumerate() {
            let center = ring_center(&polyline.points);
            let local = local_path(&projector, &polyline.points, center);
            if is_selected(ShapeKind::Polyline, index) {
                geometry.push_segments(
                    &projector,
                    center,
                    &local,
                    polyline.width_px + SELECT_GLOW_BONUS_PX,
                    SELECT_GLOW,
                );
                geometry.push_segments(
                    &projector,
                    center,
                    &local,
                    polyline.width_px + SELECT_WIDTH_BONUS_PX,
                    SELECT_STROKE,
                );
            } else {
                geometry.push_segments(
                    &projector,
                    center,
                    &local,
                    polyline.width_px,
                    polyline.color,
                );
            }
        }

        // 多边形：先填充，再画闭合轮廓；高亮只改颜色与线宽。
        // 多边形：填充色在选中时替换，轮廓额外加一层光晕。
        for (index, polygon) in shapes.polygons.iter().enumerate() {
            let center = ring_center(&polygon.ring);
            let local = local_path(&projector, &polygon.ring, center);
            let highlighted = is_selected(ShapeKind::Polygon, index);
            let fill = if highlighted {
                SELECT_FILL
            } else {
                polygon.fill
            };
            geometry.push_fill(&projector, center, &local, true, fill);
            // 闭合轮廓：把首点追加到末尾，补上最后一条边。
            let mut outline = local.clone();
            outline.push(local[0]);
            if highlighted {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    polygon.width_px + SELECT_GLOW_BONUS_PX,
                    SELECT_GLOW,
                );
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    polygon.width_px + SELECT_WIDTH_BONUS_PX,
                    SELECT_STROKE,
                );
            } else {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    polygon.width_px,
                    polygon.stroke,
                );
            }
        }

        // 扇区：平面路径用局部米制环，球面路径用地理环。
        // 扇区：平面/球面两条路径，选中高亮都只增加线宽与颜色层。
        for (index, sector) in shapes.sectors.iter().enumerate() {
            let full = sector.is_full_circle();
            let center = [sector.lon, sector.lat];
            let highlighted = is_selected(ShapeKind::Sector, index);
            let fill = if highlighted {
                SELECT_FILL
            } else {
                sector.fill
            };
            let geographic = geosector_ring(sector);
            // 球面扇区的填充与描边分别处理，描边需要沿大圆插值细分。
            // 球面扇区的描边沿大圆插值，避免弦线穿过球体。
            if projector.mode == SceneMode::Globe {
                geometry.push_globe_sector_fill(
                    &projector,
                    center,
                    &geographic,
                    full,
                    fill,
                    FillStyle::Solid,
                );
                if highlighted {
                    geometry.push_globe_sector_stroke(
                        &projector,
                        &geographic,
                        sector.width_px + SELECT_GLOW_BONUS_PX,
                        SELECT_GLOW,
                        DashStyle::Solid,
                    );
                    geometry.push_globe_sector_stroke(
                        &projector,
                        &geographic,
                        sector.width_px + SELECT_WIDTH_BONUS_PX,
                        SELECT_STROKE,
                        DashStyle::Solid,
                    );
                } else {
                    geometry.push_globe_sector_stroke(
                        &projector,
                        &geographic,
                        sector.width_px,
                        sector.stroke,
                        DashStyle::Solid,
                    );
                }
                continue;
            }

            let ring = sector_ring(sector);
            geometry.push_fill(&projector, center, &ring, full, fill);

            // 平面扇区轮廓：整圆用闭合环，扇区额外连回圆心形成两条半径。
            let mut outline: Vec<[f64; 2]> = Vec::with_capacity(ring.len() + 2);
            if !full {
                outline.push([0.0, 0.0]);
            }
            outline.extend_from_slice(&ring);
            if full {
                outline.push(ring[0]);
            } else {
                outline.push([0.0, 0.0]);
            }
            if highlighted {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    sector.width_px + SELECT_GLOW_BONUS_PX,
                    SELECT_GLOW,
                );
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    sector.width_px + SELECT_WIDTH_BONUS_PX,
                    SELECT_STROKE,
                );
            } else {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    sector.width_px,
                    sector.stroke,
                );
            }
        }

        geometry
    }

    /// 把一条路径实例化为屏幕空间线段（不闭合）。
    // 无虚线样式等价于 Solid，相位从 0 开始累计。
    fn push_segments(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        path: &[[f64; 2]],
        width_px: f32,
        color: [f32; 4],
    ) {
        // 无虚线样式等价于 DashStyle::Solid，相位从 0 开始。
        self.push_segments_styled(projector, center, path, width_px, color, DashStyle::Solid);
    }

    /// 同 [`Self::push_segments`]，但带虚线样式。
    ///
    /// 相位沿路径按米累计，因此虚线图案跨越拐点连续，而不是每段
    /// 重新从 0 开始。
    fn push_segments_styled(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        path: &[[f64; 2]],
        width_px: f32,
        color: [f32; 4],
        dash: DashStyle,
    ) {
        // 实线段与间隔长度由样式给出；相位初值为 0。
        // 实线段/间隔长度只取一次；相位在整条路径上累计。
        let (dash_m, gap_m) = dash.metrics();
        let mut phase_m = 0.0_f32;
        for pair in path.windows(2) {
            self.push_segment_styled(
                projector,
                center,
                pair[0],
                pair[1],
                width_px,
                color,
                dash,
                dash_m,
                gap_m,
                &mut phase_m,
            );
        }
    }

    /// 以局部米制环生成填充扇形。
    ///
    /// `full` 为真时环闭合（整圆），否则保留扇区的两条径向边。
    // 纯色填充是带样式填充的简化入口。
    fn push_fill(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        color: [f32; 4],
    ) {
        // 纯色填充是带样式填充的简化入口。
        self.push_fill_styled(projector, center, ring, full, color, FillStyle::Solid);
    }

    /// 生成带样式参数的填充扇形。
    ///
    /// 环按 [`FILL_RADIAL_STEPS`] 层同心缩放后投影，每层再按角向顶点
    /// 连成三角形带；最内层退化为圆心，从而避免在球面上出现穿过球体
    /// 内部的长弦。
    ///
    /// 渐变填充先把顶点投影到渐变轴，再按投影范围归一化插值；纯色填充
    /// 则所有顶点同色，省去逐顶点计算。
    // 填充按同心环细分：t=0 收缩到圆心，t=1 是外环；每层之间
    // 用三角形带连接，保证球面上不会出现穿过球体的长弦。
    // 同心环数量至少 1；每层把外环按 t 收缩，最内层退化为圆心。
    fn push_fill_styled(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        color: [f32; 4],
        fill_style: FillStyle,
    ) {
        // 图案参数一次性取出，所有顶点共享同一组样式。
        let params = fill_style.params();
        let count = ring.len();
        if count < 3 {
            return;
        }
        // 只有线性渐变需要额外的轴投影；其他样式保持纯色。
        let gradient = match fill_style {
            FillStyle::LinearGradient {
                start,
                end,
                angle_deg,
            } => Some((start, end, angle_deg.to_radians())),
            _ => None,
        };
        let (axis_sin, axis_cos) = gradient
            .map(|(_, _, angle)| angle.sin_cos())
            .unwrap_or((0.0, 1.0));
        // 求环在渐变轴上的投影范围，用于把 t 归一化到 [0,1]。
        let (mut min_projection, mut max_projection) = (f64::INFINITY, f64::NEG_INFINITY);
        if gradient.is_some() {
            for offset in ring {
                let projection = offset[0] * axis_cos as f64 + offset[1] * axis_sin as f64;
                min_projection = min_projection.min(projection);
                max_projection = max_projection.max(projection);
            }
        }
        let gradient_color = |offset: [f64; 2]| {
            let (start, end) = gradient.map(|(start, end, _)| (start, end))?;
            let span = (max_projection - min_projection).max(1.0);
            let projection = offset[0] * axis_cos as f64 + offset[1] * axis_sin as f64;
            let t = ((projection - min_projection) / span).clamp(0.0, 1.0) as f32;
            Some([
                start[0] + (end[0] - start[0]) * t,
                start[1] + (end[1] - start[1]) * t,
                start[2] + (end[2] - start[2]) * t,
                start[3] + (end[3] - start[3]) * t,
            ])
        };
        // 至少一层，避免除零；+1 是包含圆心的最内层。
        let steps = FILL_RADIAL_STEPS.max(1);
        let mut local_rings: Vec<Vec<[f64; 2]>> = Vec::with_capacity(steps + 1);
        let mut rings: Vec<Vec<[f32; 3]>> = Vec::with_capacity(steps + 1);
        // 逐层缩放环：t=0 收缩到圆心，t=1 是原始外环。
        // 逐层投影：局部坐标先缩放再投影，因此每层都贴合椭球。
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let locals: Vec<[f64; 2]> = ring
                .iter()
                .map(|offset| [offset[0] * t, offset[1] * t])
                .collect();
            rings.push(
                locals
                    .iter()
                    .map(|offset| {
                        projector.project(center[0], center[1], offset[0], offset[1], LIFT_FILL_M)
                    })
                    .collect(),
            );
            local_rings.push(locals);
        }

        // 最内层所有顶点重合于圆心，三角形共享该点。
        let shared = rings[0][0];
        let shared_local = local_rings[0][0];
        // 整圆需要闭合最后一环，扇区则少一条边。
        let span = if full { count } else { count - 1 };
        for index in 0..span {
            let next = (index + 1) % count;
            if let Some(gradient) = gradient {
                // 渐变：逐顶点按轴向投影插值颜色。
                let _ = gradient;
                let c0 = gradient_color(shared_local).unwrap_or(color);
                let c1 = gradient_color(local_rings[1][index]).unwrap_or(color);
                let c2 = gradient_color(local_rings[1][next]).unwrap_or(color);
                // 扇心三角形：使用最内层（t=1/steps）而不是原点，保证圆心处
                // 也有正确的抬升与渐变采样。
                self.push_triangle_colored(
                    shared,
                    rings[1][index],
                    rings[1][next],
                    c0,
                    c1,
                    c2,
                    params,
                );
            } else {
                self.push_triangle(shared, rings[1][index], rings[1][next], color, params);
            }
            // 中间各层：每段四边形拆成两个三角形。
            // 中间层：每段四边形拆成两个三角形，顶点颜色按渐变轴插值。
            for step in 1..steps {
                let inner = &rings[step];
                let outer = &rings[step + 1];
                if let Some(_gradient) = gradient {
                    let c0 = gradient_color(local_rings[step][index]).unwrap_or(color);
                    let c1 = gradient_color(local_rings[step + 1][index]).unwrap_or(color);
                    let c2 = gradient_color(local_rings[step + 1][next]).unwrap_or(color);
                    let c3 = gradient_color(local_rings[step][next]).unwrap_or(color);
                    self.push_triangle_colored(
                        inner[index],
                        outer[index],
                        outer[next],
                        c0,
                        c1,
                        c2,
                        params,
                    );
                    self.push_triangle_colored(
                        inner[index],
                        outer[next],
                        inner[next],
                        c0,
                        c2,
                        c3,
                        params,
                    );
                } else {
                    self.push_triangle(inner[index], outer[index], outer[next], color, params);
                    self.push_triangle(inner[index], outer[next], inner[next], color, params);
                }
            }
        }
    }

    /// 推入一个逐顶点着色的三角形（用于渐变填充）。
    fn push_triangle_colored(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        ca: [f32; 4],
        cb: [f32; 4],
        cc: [f32; 4],
        params: [f32; 4],
    ) {
        // 三个顶点共享同一组图案参数，颜色分别写入。
        self.fill.push(PlotVertex {
            position: a,
            color: ca,
            params,
            uv: [0.0, 0.0],
        });
        self.fill.push(PlotVertex {
            position: b,
            color: cb,
            params,
            uv: [0.0, 0.0],
        });
        self.fill.push(PlotVertex {
            position: c,
            color: cc,
            params,
            uv: [0.0, 0.0],
        });
    }

    /// 推入一个带 UV 的三角形（用于位图填充）。
    ///
    /// 与逐顶点颜色版本分开，避免位图路径为每个顶点计算无用的颜色。
    #[allow(clippy::too_many_arguments)]
    fn push_triangle_uv(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        ca: [f32; 4],
        cb: [f32; 4],
        cc: [f32; 4],
        params: [f32; 4],
        ua: [f32; 2],
        ub: [f32; 2],
        uc: [f32; 2],
    ) {
        // UV 版本额外接收三个纹理坐标；颜色通常为白色以便纹理原色显示。
        self.fill.push(PlotVertex {
            position: a,
            color: ca,
            params,
            uv: ua,
        });
        self.fill.push(PlotVertex {
            position: b,
            color: cb,
            params,
            uv: ub,
        });
        self.fill.push(PlotVertex {
            position: c,
            color: cc,
            params,
            uv: uc,
        });
    }

    /// 推入一条屏幕空间线段，必要时在球面上细分。
    ///
    /// 平面模式一条线段即可；球面模式按 [`MAX_CHORD_M`] 把弦长切成
    /// 多段，避免线段中点沉到椭球内部。虚线相位按实际弧长累计。
    #[allow(clippy::too_many_arguments)]
    // 球面长线段按 MAX_CHORD_M 切分；平面模式保持一段，避免为
    // 每条边生成大量实例。
    fn push_segment_styled(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        from: [f64; 2],
        to: [f64; 2],
        width_px: f32,
        color: [f32; 4],
        dash: DashStyle,
        dash_m: f32,
        gap_m: f32,
        phase_m: &mut f32,
    ) {
        // 局部坐标下的欧氏长度，用于决定细分段数。
        let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
        // 球面按最大弦长切分；平面不需要，保持 1 段以省实例。
        // 球面按最大弦长切分；平面模式固定 1 段，避免无谓实例。
        let steps = if projector.mode == SceneMode::Globe {
            ((length / MAX_CHORD_M).ceil() as usize).max(1)
        } else {
            1
        };
        // 线宽以像素给出，着色器按半宽扩展成屏幕空间四边形。
        let half_width = width_px * 0.5;
        let params = [dash.code(), dash_m, gap_m, 0.0];
        // 起点先投影；以后每段只投影新增端点，复用上一段的结果。
        let mut previous = projector.project(center[0], center[1], from[0], from[1], LIFT_LINE_M);
        // 沿线段线性插值局部米制坐标，再逐点投影到球面。
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            let east = from[0] + (to[0] - from[0]) * t;
            let north = from[1] + (to[1] - from[1]) * t;
            let current = projector.project(center[0], center[1], east, north, LIFT_LINE_M);
            // 相位是本段起点沿路径的距离；着色器会换算成像素，从而在缩放下
            // 保持图案大小，同时让整条折线共享一段连续的虚线序列。
            self.lines.push(PlotLineInstance {
                a: [previous[0], previous[1], previous[2], half_width],
                b: [current[0], current[1], current[2], 0.0],
                color,
                params: [params[0], params[1], params[2], *phase_m],
            });
            previous = current;
            // 相位按本段实际长度累加，保证虚线跨段连续。
            *phase_m += (length / steps as f64) as f32;
        }
    }

    /// 把 [`FillStyle::Image`] 解析为活动图案与 UV 变换。
    ///
    /// 非图像样式或图案不存在时返回 `None`，调用方回退到图案/纯色
    /// 填充路径。
    // 只有 Image 样式才查图案；其他样式返回 None。
    fn image_for_fill(
        style: FillStyle,
        document: &PlotDocument,
    ) -> Option<(&ImagePattern, f32, [f32; 2], f32)> {
        // 只有 Image 样式才需要查图案；其他样式返回 None。
        match style {
            FillStyle::Image {
                pattern,
                tile,
                offset,
                rotation_deg,
            } => document
                .image_pattern(pattern)
                .map(|image| (image, tile, offset, rotation_deg)),
            _ => None,
        }
    }

    /// 位图填充的 GPU 路径：与 CPU 回退相同的“环内/环外”判断，
    /// 但输出 UV 和纹理样式参数，让片元着色器采样图像。
    ///
    /// 实现把环的包围盒切成 32×32 网格，只对中心落在环内的格子发两个
    /// 三角形；网格越密边缘越贴合，但顶点数按平方增长，32 是在演示
    /// 规模下的折中。
    // 位图填充的网格是固定的 32×32：只对中心落在环内的格子发
    // 三角形，边缘精度与顶点数之间取折中。
    fn push_polygon_image_gpu(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        tile: f32,
        offset: [f32; 2],
        uv_rotation_deg: f32,
    ) {
        if ring.len() < 3 {
            return;
        }
        // 先求局部包围盒，UV 以包围盒为参照归一化。
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in ring {
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        let width = (max[0] - min[0]).max(1.0);
        let height = (max[1] - min[1]).max(1.0);
        // 固定 32×32 网格：足以贴合演示形状，又不会让填充顶点爆炸。
        let cells = 32usize;
        let (uv_sin, uv_cos) = uv_rotation_deg.to_radians().sin_cos();
        let params = [5.0, 0.0, 0.0, 0.0];
        let color = [1.0, 1.0, 1.0, 1.0];
        // 逐格判断中心是否在环内，避免为整个包围盒生成三角形。
        // 32×32 网格逐格测试中心点，只为环内格子生成两个三角形。
        for row in 0..cells {
            for column in 0..cells {
                let u0 = column as f64 / cells as f64;
                let u1 = (column + 1) as f64 / cells as f64;
                let v0 = row as f64 / cells as f64;
                let v1 = (row + 1) as f64 / cells as f64;
                let x0 = min[0] + width * u0;
                let x1 = min[0] + width * u1;
                let y0 = min[1] + height * v0;
                let y1 = min[1] + height * v1;
                if !point_in_ring(ring, [(x0 + x1) * 0.5, (y0 + y1) * 0.5]) {
                    continue;
                }
                let a = projector.project(center[0], center[1], x0, y0, LIFT_FILL_M);
                let b = projector.project(center[0], center[1], x1, y0, LIFT_FILL_M);
                let c = projector.project(center[0], center[1], x1, y1, LIFT_FILL_M);
                let d = projector.project(center[0], center[1], x0, y1, LIFT_FILL_M);
                // UV 先绕中心旋转，再平移到 [0,1] 并按 tile 重复取小数部分。
                let uv = |u: f64, v: f64| {
                    let du = u as f32 - 0.5;
                    // UV 先绕中心旋转，再平移到 [0,1]，最后按 tile 取小数部分。
                    let dv = v as f32 - 0.5;
                    let ru = du * uv_cos - dv * uv_sin + 0.5 + offset[0];
                    let rv = du * uv_sin + dv * uv_cos + 0.5 + offset[1];
                    [(ru * tile).rem_euclid(1.0), (rv * tile).rem_euclid(1.0)]
                };
                let (ua, ub, uc, ud) = (uv(u0, v0), uv(u1, v0), uv(u1, v1), uv(u0, v1));
                self.push_triangle_uv(a, b, c, color, color, color, params, ua, ub, uc);
                self.push_triangle_uv(a, c, d, color, color, color, params, ua, uc, ud);
            }
        }
    }

    /// 在路径端点生成一个箭头三角形。
    ///
    /// `start` 为真时取前两个点，否则取最后两个点；三角形以端点为尖、
    /// 沿反方向后退 `size_m`，翼展由 `head_width_m` 决定（为 0 时按
    /// 尺寸比例取默认值）。
    fn push_line_arrowhead(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        path: &[[f64; 2]],
        start: bool,
        size_m: f64,
        head_width_m: f64,
        color: [f32; 4],
    ) {
        // 路径少于 2 点无法确定朝向，直接跳过。
        if path.len() < 2 {
            return;
        }
        // 端点与相邻点决定朝向；退化路径（长度接近 0）会被 max 保护。
        let (tip, previous) = if start {
            (path[0], path[1])
        } else {
            (path[path.len() - 1], path[path.len() - 2])
        };
        let dx = tip[0] - previous[0];
        let dy = tip[1] - previous[1];
        let length = dx.hypot(dy).max(1.0e-9);
        let ux = dx / length;
        let uy = dy / length;
        let base = [tip[0] - ux * size_m, tip[1] - uy * size_m];
        // 未显式给头宽时按长度比例给一个视觉上合理的翼展。
        let wing_width = if head_width_m > 0.0 {
            head_width_m * 0.5
        } else {
            size_m * 0.55
        };
        let wing = [-uy * wing_width, ux * wing_width];
        let a = projector.project(
            center[0],
            center[1],
            base[0] + wing[0],
            base[1] + wing[1],
            LIFT_FILL_M,
        );
        let b = projector.project(center[0], center[1], tip[0], tip[1], LIFT_FILL_M);
        let c = projector.project(
            center[0],
            center[1],
            base[0] - wing[0],
            base[1] - wing[1],
            LIFT_FILL_M,
        );
        self.push_triangle(a, b, c, color, FillStyle::Solid.params());
    }

    /// 在地球上绘制地理扇区/圆。
    ///
    /// 环已经是经纬度且跨极区仍然有效，因此直接投影到 ECEF，而不是
    /// 经过局部东/北坐标系。
    // 球面扇区直接使用地理环：极区局部东/北坐标系奇异，不能用来
    // 生成扇区轮廓。
    // 球面扇区：填充与描边共享同一个地理环，但描边需要单独细分。
    fn push_globe_sector(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        fill: [f32; 4],
        fill_style: FillStyle,
        stroke: [f32; 4],
        stroke_px: f32,
        dash: DashStyle,
    ) {
        self.push_globe_sector_fill(projector, center, ring, full, fill, fill_style);
        self.push_globe_sector_stroke(projector, ring, stroke_px, stroke, dash);
    }

    /// 地球扇区填充：以圆心为扇心，对地理环做三角扇。
    ///
    /// 非整圆且环首点就是圆心时跳过该点，避免退化三角形。
    // 非整圆且环首点为圆心时跳过该点，避免退化三角形。
    fn push_globe_sector_fill(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        fill: [f32; 4],
        fill_style: FillStyle,
    ) {
        // 圆心单独投影；外环逐点投影后连成扇形。
        // 圆心与每个外环顶点连成三角形；整圆时环首尾自然闭合。
        let center_xyz = projector.project_lonlat(center[0], center[1], LIFT_FILL_M);
        let outer = if !full && ring.first().copied() == Some(center) {
            &ring[1..]
        } else {
            ring
        };
        if outer.len() < 3 {
            return;
        }
        let params = fill_style.params();
        let mut points = Vec::with_capacity(outer.len());
        for [lon, lat] in outer {
            points.push(projector.project_lonlat(*lon, *lat, LIFT_FILL_M));
        }
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            self.push_triangle(center_xyz, points[index], points[next], fill, params);
        }
    }

    /// 地球扇区描边：沿地理环逐段投影，并在大圆上插值细分。
    ///
    /// 直接对两个 ECEF 端点做球面线性插值再归一化到平均半径，避免
    /// 弦线穿过球体；相位同样按米累计。
    // 描边沿大圆插值：两端 ECEF 线性插值后归一化，再缩放到平均半径。
    fn push_globe_sector_stroke(
        &mut self,
        projector: &Projector,
        ring: &[[f64; 2]],
        stroke_px: f32,
        stroke: [f32; 4],
        dash: DashStyle,
    ) {
        // 少于 2 点没有线段可画。
        if ring.len() < 2 {
            return;
        }
        // 闭合环：首点追加到末尾，补上最后一条边。
        let mut path: Vec<[f64; 2]> = ring.to_vec();
        path.push(path[0]);
        let (dash_m, gap_m) = dash.metrics();
        let mut phase_m = 0.0_f32;
        for pair in path.windows(2) {
            let from = pair[0];
            let to = pair[1];
            // 按最大弦长决定细分段数，至少一段。
            let length_m = distance_m(from, to);
            let steps = ((length_m / MAX_CHORD_M).ceil() as usize).max(1);
            let a = projector.project_lonlat(from[0], from[1], LIFT_LINE_M);
            let b = projector.project_lonlat(to[0], to[1], LIFT_LINE_M);
            let a = Vec3::from_array(a);
            let b = Vec3::from_array(b);
            // 用两端半径的平均值保持抬升高度一致。
            let radius = (a.length() + b.length()) * 0.5;
            let mut previous = a;
            for step in 1..=steps {
                let t = step as f64 / steps as f64;
                // 球面插值后归一化，再缩放到平均半径。
                let current = a.lerp(b, t as f32).normalize() * radius;
                self.lines.push(PlotLineInstance {
                    a: [previous.x, previous.y, previous.z, stroke_px * 0.5],
                    b: [current.x, current.y, current.z, 0.0],
                    // 球面插值后归一化到平均半径，避免弦线穿入椭球。
                    color: stroke,
                    params: [dash.code(), dash_m, gap_m, phase_m],
                });
                previous = current;
                phase_m += (length_m / steps as f64) as f32;
            }
        }
    }

    /// 推入一个纯色三角形（三个顶点同色）。
    // 三个顶点共享颜色与图案参数。
    fn push_triangle(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        color: [f32; 4],
        params: [f32; 4],
    ) {
        // 三个顶点同色，等价于纯色三角形。
        for position in [a, b, c] {
            self.fill.push(PlotVertex {
                position,
                color,
                params,
                uv: [0.0, 0.0],
            });
        }
    }
}

// ---------------------------------------------------------------------------
// 坐标系统与投影约定
// ---------------------------------------------------------------------------
// 本文件同时服务两种渲染空间，所有几何函数都必须先明确自己在哪一套
// 坐标里：
//
// * 地理坐标：`[lon, lat]`，单位度，经度允许暂时超出 ±180°（为了跨
//   对经线连续），写回文档时再归一化；
// * 平面坐标：等距圆柱投影，`x = R·lon_rad`、`y = R·lat_rad`，单位米，
//   以演示中心为锚点；
// * 局部坐标：相对某个形状中心的东/北米制偏移，用于填充扇形和线段
//   细分；
// * ECEF：地心直角坐标，单位米，球面模式的绝对坐标。
//
// 关键不变量：
// * 平面模式下所有顶点的 `z = 0`；
// * 球面模式所有顶点都在椭球面之上至少 LIFT_FILL_M；
// * 局部坐标只在单个图元内部有意义，不能跨图元复用；
// * 经度展开只改变表示，不改变地理位置。
/// 把地理坐标映射到某一模式的渲染空间。
///
/// “局部坐标”指相对形状中心的东/北米制偏移。把地理环转成局部偏移、
/// 再投影回渲染空间，在两种模式下都是精确的，这正是填充与其描边
/// 能共用同一个环的原因。
#[derive(Clone, Copy, Debug)]
struct Projector {
    /// 当前场景模式，决定平面还是 ECEF 投影。
    mode: SceneMode,
    /// 2D 渲染原点（平面米），固定为演示中心。
    anchor: [f64; 2],
    /// 参考椭球，决定 ECEF 坐标与局部曲率半径。
    ellipsoid: Ellipsoid,
}

impl Projector {
    /// 构造投影器：平面模式预先算出固定锚点，球面模式只保存椭球。
    fn new(mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        // 平面锚点在构造时算一次；球面模式不使用它。
        Self {
            mode,
            anchor: lonlat_to_plane(DEMO_CENTER_LON, DEMO_CENTER_LAT),
            ellipsoid,
        }
    }

    /// 返回地理点相对 `center` 的局部东/北米制偏移。
    ///
    /// 经度先向 `center` 展开（[`nearest_lon`]），因此跨越对经线的环会
    /// 得到连续的局部坐标，而不是绕地球一圈的长路径。
    // 关键：先把经度展开到离中心最近的等价值，再做差；否则
    // 179 与 -179 会相差 358° 而不是 2°。
    fn local(&self, lon: f64, lat: f64, center: [f64; 2]) -> [f64; 2] {
        // 把经度展开到离中心最近的等价值，解决 ±180° 接缝处的跳变。
        // 经度展开是跨接缝正确性的关键；展开后再算差，避免 358° 长路径。
        let lon = nearest_lon(lon, center[0]);
        match self.mode {
            // 平面模式：等距圆柱投影，直接用两点的平面坐标差。
            SceneMode::Plane => {
                let point = lonlat_to_plane(lon, lat);
                let origin = lonlat_to_plane(center[0], center[1]);
                [point[0] - origin[0], point[1] - origin[1]]
            }
            // 球面模式：用该纬度的两个曲率半径把“角度差”换算成米。
            SceneMode::Globe => {
                let (prime_vertical, meridian) = local_radii(self.ellipsoid, center[1]);
                let lat_rad = center[1].to_radians();
                [
                    (lon - center[0]).to_radians() * prime_vertical * lat_rad.cos(),
                    (lat - center[1]).to_radians() * meridian,
                ]
            }
        }
    }

    /// 返回从 `(lon, lat)` 出发、偏移 `(east_m, north_m)` 米并抬升
    /// `lift_m` 后的渲染空间位置。
    ///
    /// 平面模式把偏移直接加到锚定平面坐标上（`z` 恒 0）；球面模式先
    /// 在椭球上解出目标经纬度，再取 ECEF 并沿法线抬升。
    // 平面分支只做加法；球面分支要把米制偏移反解成经纬度，再取
    // ECEF，因此两条路径的输入相同但计算量差异很大。
    fn project(&self, lon: f64, lat: f64, east_m: f64, north_m: f64, lift_m: f64) -> [f32; 3] {
        match self.mode {
            SceneMode::Plane => {
                // 平面：局部米制偏移与平面米同尺度，直接相加。
                // 平面分支：局部米制偏移与平面米同尺度，直接相加。
                let origin = lonlat_to_plane(lon, lat);
                [
                    (origin[0] - self.anchor[0] + east_m) as f32,
                    (origin[1] - self.anchor[1] + north_m) as f32,
                    0.0,
                ]
            }
            SceneMode::Globe => {
                // 球面：先把米制偏移反解成经纬度，再取该点的 ECEF。
                let (target_lon, target_lat) =
                    geodetic_offset(self.ellipsoid, lon, lat, east_m, north_m);
                let point = self.ellipsoid.point(target_lon, target_lat, lift_m);
                [point[0] as f32, point[1] as f32, point[2] as f32]
            }
        }
    }
}

impl Projector {
    /// 返回地理点的渲染空间位置（不带局部偏移）。
    ///
    /// 这是 [`Self::project`] 在 `east = north = 0` 时的快捷路径，避免
    /// 无意义的偏移计算。
    fn project_lonlat(&self, lon: f64, lat: f64, lift_m: f64) -> [f32; 3] {
        // 平面分支与 project 相同，只是没有局部偏移。
        match self.mode {
            SceneMode::Plane => {
                let origin = lonlat_to_plane(lon, lat);
                [
                    (origin[0] - self.anchor[0]) as f32,
                    (origin[1] - self.anchor[1]) as f32,
                    0.0,
                ]
            }
            SceneMode::Globe => {
                let point = self.ellipsoid.point(lon, lat, lift_m);
                [point[0] as f32, point[1] as f32, point[2] as f32]
            }
        }
    }
}

/// 返回椭球在给定纬度的两个局部曲率半径（卯酉圈、子午圈）。
///
/// 这两个半径把米制东/北偏移换算成经纬度差；在极区卯酉圈半径趋于
/// 定义良好，但经度对米的换算会因 `cos(lat)` 变小而放大，因此球面
/// 扇区在极区改用地理环直接投影。
// 两个曲率半径都只与纬度有关；极区 cos(lat) 很小，经度方向
// 的米制换算会被放大，这也是球面扇区绕开局部坐标的原因。
fn local_radii(ellipsoid: Ellipsoid, lat_deg: f64) -> (f64, f64) {
    let e2 = ellipsoid.e2();
    let sin = lat_deg.to_radians().sin();
    let w = (1.0 - e2 * sin * sin).sqrt();
    (ellipsoid.a / w, ellipsoid.a * (1.0 - e2) / (w * w * w))
}

/// 把平面上的局部东/北米制偏移抬回经纬度。
///
/// 平面定义为 `x = R·lon_rad, y = R·lat_rad`，因此米制偏移等价于
/// 角度偏移；这是 [`Projector::project`] 平面分支的地理逆变换，
/// CPU 拾取用它重建扇区轮廓。
// 平面投影下米制偏移等价于角度偏移，因此直接用 plane_to_lonlat
// 反解即可，不需要迭代。
pub(crate) fn plane_offset(center: [f64; 2], east_m: f64, north_m: f64) -> (f64, f64) {
    let origin = lonlat_to_plane(center[0], center[1]);
    plane_to_lonlat(origin[0] + east_m, origin[1] + north_m)
}

/// 把椭球上的局部东/北米制偏移换算成目标经纬度。
///
/// `cos(lat)` 被限制在 `1e-6` 以上，避免极点附近除零；这也意味着
/// 极点的经度方向不再有物理意义，调用方应改用地理环路径。
pub(crate) fn geodetic_offset(
    ellipsoid: Ellipsoid,
    lon: f64,
    lat: f64,
    east_m: f64,
    north_m: f64,
) -> (f64, f64) {
    // 曲率半径只与纬度有关，因此同一纬度上的换算系数一致。
    // 经度方向除以 (卯酉圈半径 × cos(lat))，纬度方向除以子午圈半径。
    let (prime_vertical, meridian) = local_radii(ellipsoid, lat);
    let cos_lat = lat.to_radians().cos().max(1.0e-6);
    (
        lon + (east_m / (prime_vertical * cos_lat)).to_degrees(),
        lat + (north_m / meridian).to_degrees(),
    )
}

/// 构造旧版 [`GeoSector`] 的地理环。
///
/// 局部圆弧先按 [`sector_ring`] 采样，再逐点用 [`sphere_offset`] 抬
/// 回经纬度；非整圆会在环首插入圆心，形成两条径向边。返回的环在
/// 极区仍然合法（纬度不会越界），供球面路径直接投影。
// 局部弧先采样再抬回经纬度；非整圆在环首插入圆心，形成两条
// 径向边。这样得到的环在极区仍然合法。
pub(crate) fn geosector_ring(sector: &GeoSector) -> Vec<[f64; 2]> {
    let full = sector.is_full_circle();
    let arc = sector_ring(sector);
    let mut ring = Vec::with_capacity(arc.len() + 1);
    if !full {
        ring.push([sector.lon, sector.lat]);
    }
    ring.extend(arc.into_iter().map(|[east, north]| {
        let (lon, lat) = sphere_offset(sector.lon, sector.lat, east, north);
        [lon, lat]
    }));
    ring
}

/// 构造旧版 [`GeoSector`] 的局部东/北米制环。
///
/// 整圆使用固定的 [`CIRCLE_SEGMENTS`] 段；扇区按扫描角比例取段数，
/// 且至少 8 段，保证小角度扇区也有可见的弧线。返回的环不重复首点。
pub(crate) fn sector_ring(sector: &GeoSector) -> Vec<[f64; 2]> {
    // 整圆用固定段数，扇区按扫描角比例取段数。
    // 整圆固定段数；扇区按扫描角比例取段数，至少 8 段。
    // 整圆固定段数；扇区至少 8 段。
    let full = sector.is_full_circle();
    let sweep = (sector.end_deg - sector.start_deg).abs();
    let segments = if full {
        CIRCLE_SEGMENTS
    } else {
        ((sweep / 360.0) * CIRCLE_SEGMENTS as f64).ceil().max(8.0) as usize
    };
    arc_offsets(sector.radius_m, sector.start_deg, sector.end_deg, segments)
}

// 先算扫描角与段数，再委托 arc_offsets 采样。
/// 在局部东/北米制空间采样一段圆弧。
///
/// 整圆（扫描角接近 2π）省略重复的终点，环由调用方通过取模闭合；
/// 非整圆保留终点，因此点数比分段数多 1。
// 整圆省略重复终点；非整圆保留终点。段数按扫描角比例取，
// 小角度至少 8 段，保证弧线可见。
fn arc_offsets(radius_m: f64, start_deg: f64, end_deg: f64, segments: usize) -> Vec<[f64; 2]> {
    let sweep = (end_deg - start_deg).to_radians();
    // 用 2π 容差判断是否整圆，容忍调用方传入的浮点误差。
    let full = (sweep.abs() - std::f64::consts::TAU).abs() < 1.0e-6;
    let count = if full { segments } else { segments + 1 };
    let segments = segments.max(1) as f64;
    // 整圆不生成重复终点；非整圆需要包含终点。
    (0..count)
        .map(|index| {
            let angle = start_deg.to_radians() + sweep * (index as f64 / segments);
            [radius_m * angle.cos(), radius_m * angle.sin()]
        })
        .collect()
}

/// 判断点是否在环内（奇偶规则）。
///
/// 标准射线法：向右发射水平射线，统计与环边的交叉次数。奇数次在
/// 内、偶数次在外；自相交环按奇偶区域填充。环的经纬度必须是连续
/// 的（跨对经线时先展开），否则叉积方向会错。
// 射线法：只统计“点在边的右侧”且边跨越射线高度的交叉；
// 自相交环按奇偶规则填充。
fn point_in_ring(ring: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    // 从最后一个点开始，保证首尾边也被处理。
    // 射线法：从最后一个点开始，保证首尾边也被统计。
    let mut previous = ring.len() - 1;
    for current in 0..ring.len() {
        let a = ring[current];
        let b = ring[previous];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

/// 返回环的经纬度中心。
///
/// 经度使用以首点为参照的圆周均值：跨对经线的环会落在接缝（180°）
/// 附近而不是 0°；纬度直接取算术平均。空环返回 `[0, 0]`。
// 经度用圆周均值：以首点为参照展开后求平均，再归一化；
// 这样跨对经线的环中心落在接缝上而不是 0°。
pub(crate) fn ring_center(ring: &[[f64; 2]]) -> [f64; 2] {
    if ring.is_empty() {
        return [0.0, 0.0];
    }
    // 以首点为参照展开所有经度，避免 179 与 -179 直接平均成 0。
    let reference = ring[0][0];
    let mut lon = 0.0;
    let mut lat = 0.0;
    for point in ring {
        lon += nearest_lon(point[0], reference);
        lat += point[1];
    }
    let count = ring.len() as f64;
    // 平均后再归一化回 [-180, 180)。
    [normalize_lon(lon / count), lat / count]
}

/// 把地理路径转换成相对 `center` 的局部米制路径。
fn local_path(projector: &Projector, points: &[[f64; 2]], center: [f64; 2]) -> Vec<[f64; 2]> {
    // 逐点转换；经度展开在 projector.local 内部完成。
    points
        .iter()
        .map(|point| projector.local(point[0], point[1], center))
        .collect()
}

/// 返回两个屏幕点之间的欧氏距离（像素）。
fn distance_px(a: [f32; 2], b: [f32; 2]) -> f32 {
    // 平方和开方；像素空间距离，不需要考虑地球曲率。
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// 返回点到线段的最近距离（像素）。
///
/// 把点投影到线段参数 `t` 并夹取到 `[0,1]`，因此端点外侧退化为到
/// 端点的距离；零长度线段直接按点距处理，避免除零。
fn segment_distance_px(a: [f32; 2], b: [f32; 2], point: [f32; 2]) -> f32 {
    // 投影参数 t 夹取到 [0,1]，因此端点外侧退化为端点距离。
    let ab = [b[0] - a[0], b[1] - a[1]];
    let length2 = ab[0] * ab[0] + ab[1] * ab[1];
    if length2 <= 1.0e-6 {
        return distance_px(a, point);
    }
    let t = (((point[0] - a[0]) * ab[0] + (point[1] - a[1]) * ab[1]) / length2).clamp(0.0, 1.0);
    distance_px([a[0] + ab[0] * t, a[1] + ab[1] * t], point)
}

/// 判断屏幕点是否命中折线（距离小于容差）。
///
/// 投影失败的顶点会被跳过；只有一个可见点时退化为点命中。复杂度
/// O(顶点数)。
// 投影失败的顶点会被 filter_map 丢弃；若只剩一个点，退化为
// 点命中，避免空窗口导致误判。
fn polyline_hit<F>(points: &[[f64; 2]], point: [f32; 2], project: &F, tolerance: f32) -> bool
where
    F: Fn([f64; 2]) -> Option<[f32; 2]>,
{
    // filter_map 丢弃投影失败的点；若只剩一个点则按点命中处理。
    let projected: Vec<[f32; 2]> = points.iter().filter_map(|each| project(*each)).collect();
    if projected.len() == 1 {
        return distance_px(projected[0], point) <= tolerance;
    }
    projected
        .windows(2)
        .any(|window| segment_distance_px(window[0], window[1], point) <= tolerance)
}

/// 判断屏幕点是否落在投影后的环内。
///
/// 先把经纬度投影到像素空间，再对像素环做奇偶射线测试；投影失败或
/// 有效点少于 3 个时返回 `false`。
// 先投影到像素空间再做奇偶测试；投影后的环可能自交，但奇偶
// 规则仍然给出确定的内部区域。
fn area_hit<F>(ring: &[[f64; 2]], point: [f32; 2], project: &F) -> bool
where
    F: Fn([f64; 2]) -> Option<[f32; 2]>,
{
    // 投影失败或有效点不足 3 个时无法形成面，直接返回 false。
    // 先投影；有效点不足 3 个时无法形成面。
    // 有效点不足 3 个时无法形成面。
    let projected: Vec<[f32; 2]> = ring.iter().filter_map(|each| project(*each)).collect();
    if projected.len() < 3 {
        return false;
        // 投影后的环可能自交，但奇偶规则仍给出确定的内部区域。
    }
    let mut inside = false;
    let mut previous = projected.len() - 1;
    for current in 0..projected.len() {
        let (a, b) = (projected[current], projected[previous]);
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let crossing = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < crossing {
                inside = !inside;
            }
        }
        previous = current;
    }
    inside
}

/// 返回 `[0, 1)` 内的确定性伪随机值。
///
/// 使用整数位混合而不是三角函数，保证所有平台得到完全相同的演示
/// 数据；这对截图基线与跨平台测试很重要。
// 整数位混合：避免平台相关的 sin 实现差异，保证截图基线稳定。
fn hash01(seed: u32) -> f64 {
    let mut x = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    (x >> 8) as f64 / 16_777_216.0
}

/// 生成演示点集：20×10 的抖动网格。
///
/// 每个点先落在网格单元中心，再用 [`hash01`] 做确定性抖动，使批次
/// 看起来像散点而不是规则点阵；尺寸、颜色和透明度同样由哈希决定。
// 演示点：网格中心 + 确定性抖动；尺寸、颜色、透明度也由哈希
// 决定，因此每次运行完全一致。
fn demo_points() -> Vec<GeoPoint> {
    // 演示点调色板：6 种高对比度颜色，保证在深色底图上可读。
    const PALETTE: [[f32; 3]; 6] = [
        [0.35, 0.86, 1.00],
        [1.00, 0.72, 0.25],
        [0.55, 1.00, 0.62],
        [1.00, 0.40, 0.55],
        [0.78, 0.68, 1.00],
        [1.00, 0.95, 0.80],
    ];
    // 网格列数；总行数由点数推导，避免两个常量不一致。
    const COLS: usize = 20;
    const ROWS: usize = DEMO_POINT_COUNT / COLS;
    // 预分配精确容量，避免 200 个点的多次扩容。
    let mut points = Vec::with_capacity(DEMO_POINT_COUNT);
    for index in 0..DEMO_POINT_COUNT {
        let col = (index % COLS) as f64;
        let row = (index / COLS) as f64;
        // 先取网格单元中心，再做确定性抖动，让批次看起来像散点而不是点阵。
        let cell_lon = (col + 0.5) / COLS as f64 - 0.5;
        let cell_lat = (row + 0.5) / ROWS as f64 - 0.5;
        // 两个独立种子分别扰动经度与纬度，避免出现斜向条纹。
        let jitter_lon = hash01(index as u32 * 2 + 1) - 0.5;
        // 颜色索引用哈希取模，避免每种颜色连续出现。
        let jitter_lat = hash01(index as u32 * 2 + 2) - 0.5;
        let lon = DEMO_CENTER_LON + cell_lon * 11.0 + jitter_lon * 0.24;
        let lat = DEMO_CENTER_LAT + cell_lat * 8.4 + jitter_lat * 0.20;
        let size_px = 4.0 + hash01(index as u32 * 7 + 3) * 7.0;
        let color = PALETTE[(hash01(index as u32 * 13 + 5) * 6.0) as usize % PALETTE.len()];
        let alpha = 0.80 + 0.20 * hash01(index as u32 * 17 + 7) as f32;
        points.push(GeoPoint {
            lon,
            lat,
            size_px: size_px as f32,
            color: [color[0], color[1], color[2], alpha],
        });
    }
    points
}

/// 生成演示折线：一条带正弦拱起的 12 点开放路径。
fn demo_polyline() -> GeoPolyline {
    // 折线采样段数：12 段足以看出正弦拱形，又不会让演示数据过密。
    const STEPS: usize = 12;
    // 12 个采样点，t 从 0 到 1 均匀分布。
    // t 从 0 到 1 均匀采样，经度线性铺开，纬度叠加正弦拱起。
    let mut points = Vec::with_capacity(STEPS);
    for step in 0..STEPS {
        // t 从 0 到 1 均匀采样，经度线性铺开、纬度叠加正弦与线性下降。
        let t = step as f64 / (STEPS - 1) as f64;
        let lon = DEMO_CENTER_LON - 5.6 + 11.2 * t;
        let lat = DEMO_CENTER_LAT + 2.9 + 2.8 * (t * std::f64::consts::PI).sin() - 4.6 * t;
        points.push([lon, lat]);
    }
    GeoPolyline {
        points,
        width_px: DEMO_LINE_WIDTH_PX,
        color: [0.32, 0.96, 1.00, 0.95],
    }
}

/// 生成演示多边形：24 个顶点的不规则环。
///
/// 半径叠加三次与五次谐波，产生分叶轮廓；东西向再乘 1.08、南北向
/// 乘 0.88，让环略呈椭圆而不是正圆。
fn demo_polygon() -> GeoPolygon {
    // 多边形顶点数：24 个顶点在不规则半径下仍能保持轮廓平滑。
    const VERTICES: usize = 24;
    // 圆心稍微偏左下，避免与折线完全重叠。
    // 圆心略偏左下，避免与折线完全重叠。
    let center = [DEMO_CENTER_LON - 3.8, DEMO_CENTER_LAT - 3.3];
    let mut ring = Vec::with_capacity(VERTICES);
    for index in 0..VERTICES {
        // 半径 = 基准 × (1 + 3 次谐波 + 5 次谐波)，形成不规则分叶。
        let angle = std::f64::consts::TAU * index as f64 / VERTICES as f64;
        // 不规则环：半径叠加分叶，再给东西向一点偏置，避免正圆。
        // 半径叠加三次/五次谐波，形成不规则分叶轮廓。
        let radius = 2.05 * (1.0 + 0.24 * (3.0 * angle).sin() + 0.10 * (5.0 * angle).cos());
        ring.push([
            center[0] + radius * angle.cos() * 1.08,
            center[1] + radius * angle.sin() * 0.88,
        ]);
    }
    GeoPolygon {
        ring,
        fill: [1.00, 0.62, 0.22, 0.30],
        stroke: [1.00, 0.80, 0.45, 0.95],
        width_px: 2.0,
    }
}

/// 持有三个动态批次、可编辑文档与重建策略。
///
/// `update` 是唯一写缓冲区的入口：模式/椭球变化或文档编辑时重建，
/// 相机变化只更新 uniform。这样平移和环绕不会触发三角化。
// 场景不持有相机：几何是锚定/绝对的，相机只影响每帧 uniform。
pub struct PlotScene {
    /// 填充顶点缓冲区。
    pub fill_buffer: wgpu::Buffer,
    /// 线段实例缓冲区。
    pub line_buffer: wgpu::Buffer,
    /// 点实例缓冲区。
    pub point_buffer: wgpu::Buffer,
    /// 当前填充顶点数。
    pub fill_vertex_count: u32,
    /// 填充缓冲容量（字节）；容量足够时原地写入，避免每次重建都重新分配。
    fill_capacity_bytes: u64,
    /// 线段实例缓冲容量（字节）。
    line_capacity_bytes: u64,
    /// 点实例缓冲容量（字节）。
    point_capacity_bytes: u64,
    /// 当前线段实例数。
    pub line_instance_count: u32,
    /// 当前点实例数。
    pub point_instance_count: u32,
    /// 按绘制顺序排列的批次区间；空表示旧形状路径（整批一次绘制）。
    pub groups: Vec<DrawGroup>,
    /// 一组世界副本需要的 draw call 数。
    draw_calls: u32,
    /// 最近一次重建的统计信息。
    pub stats: PlotStats,
    /// 2D 渲染原点（平面米）；uniform 把平面相机平移
    /// `anchor - camera ground point`。
    pub anchor_plane: [f64; 2],
    /// 平面模式下三个批次的 x 范围（相对 `anchor_plane`），用于判断
    /// 视口跨越对经线时需要绘制哪些世界副本。
    plane_x_bounds: [f64; 2],
    /// 背后的可编辑文档。
    document: PlotDocument,
    /// 上次构建对应的（模式，椭球）；用于跳过无变化的重建。
    built: Option<(SceneMode, Ellipsoid)>,
    /// 文档编辑置位；下一次 [`Self::update`] 必须重建。
    dirty: bool,
    /// 累计 GPU 缓冲区重新分配次数，用于验证容量复用。
    buffer_reallocs: u64,
    /// Per-element tessellation cache.
    element_cache: ElementGeometryCache,
    /// Image-pattern revision associated with the cache.
    cached_image_revision: Option<u64>,
}

/// 计算与视口相交的世界副本的平面 x 偏移。
///
/// `x_bounds` 是相对 `anchor_plane` 的批次范围，因此绝对范围是
/// `anchor_plane[0] + x_bounds`。把该范围整体平移整数个地球周长，
/// 与视口 x 区间重叠的副本就需要绘制。
///
/// 独立函数（而不是 `PlotScene` 方法）便于在没有 GPU 的情况下做
/// 单元测试。最多返回 3 个偏移（-1、0、+1 个世界）。
// 只检查 -1、0、+1 三个世界副本：相机中心被夹在 ±180°，一个
// 视口最多跨两个世界，第三个副本不可能可见。
pub(crate) fn world_copies_in_view(
    anchor_plane: [f64; 2],
    x_bounds: [f64; 2],
    camera: &PlaneCamera,
    aspect: f64,
) -> Vec<f64> {
    // 平面相机的半宽由纵横比与视高决定；中心经度换算成平面米。
    // 半宽由相机高度与纵横比共同决定。
    // 视口半宽由相机高度与纵横比决定；中心经度先换算成平面米。
    let half_width = camera.half_extent(aspect).0;
    let center_x = lonlat_to_plane(camera.center_lon, camera.center_lat)[0];
    let view_min = center_x - half_width;
    let view_max = center_x + half_width;
    // 批次绝对范围加上锚点偏移。
    let min_x = anchor_plane[0] + x_bounds[0];
    let max_x = anchor_plane[0] + x_bounds[1];
    let mut offsets = Vec::with_capacity(3);
    // 只考虑相邻三个世界副本：相机中心被夹在 ±180° 内，跨两个世界
    // 已是极限。
    for copy in -1..=1 {
        let offset = copy as f64 * EARTH_CIRCUMFERENCE;
        if max_x + offset >= view_min && min_x + offset <= view_max {
            offsets.push(offset);
        }
    }
    offsets
}

// ---------------------------------------------------------------------------
// 渲染契约
// ---------------------------------------------------------------------------
// `PlotScene` 与渲染器之间的约定：
//
// 1. `update` 是唯一写 GPU 缓冲区的入口；返回 true 表示三个批次与
//    `groups` 都已更新，渲染器可以重新绑定缓冲区。
// 2. `fill_buffer`/`line_buffer`/`point_buffer` 的容量可能为 4 字节
//    （空批次），渲染器必须先检查对应的 `*_count` 再提交 draw。
// 3. `groups` 为空表示旧形状路径：三个批次各画一次；非空时按分组
//    顺序提交，每组使用自己的混合模式与图层顺序。
// 4. 相机 uniform 每帧通过 `camera_plane`/`camera_plane_at`/
//    `camera_globe` 生成，不修改场景状态，也不触发重建。
// 5. 平面模式可能返回多个世界副本偏移；渲染器对每个偏移调用一次
//    `camera_plane_at` 并重复提交同一组缓冲区。
// 6. 球面模式的顶点是绝对 ECEF，直接使用地球的视图投影矩阵。
// 7. 标签与图标由模型承载，但当前不产生几何；渲染器不应假设它们
//    出现在三个批次中。
//
// 生命周期：
//
// * `with_document` 构造后立即可绘制；
// * `replace_document` 只置脏，下一次 `update` 才生效；
// * `document_mut` 用于标签偏移等屏幕空间元数据，不保证重建；
// * 任何几何/样式修改都必须经过场景方法或显式 `touch`。
impl PlotScene {
    /// 用默认演示文档构造场景。
    pub fn new(gpu: &GpuContext, mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        // 默认场景使用演示文档。
        // 默认场景使用演示文档；构造时立即 update 一次。
        Self::with_document(gpu, PlotDocument::demo(), mode, ellipsoid)
        // 构造时立即重建一次，保证返回的场景可直接绘制。
    }

    /// 用已编辑的文档构造场景（测试与未来的战术叠加层）。
    ///
    /// 构造时立即执行一次 [`Self::update`]，因此缓冲区与计数在返回时
    /// 已经可用。
    pub fn with_document(
        gpu: &GpuContext,
        document: PlotDocument,
        mode: SceneMode,
        ellipsoid: Ellipsoid,
    ) -> Self {
        // 先构造空缓冲区，再调用 update 填充；update 内部会重新分配。
        // 先分配空缓冲区，再交给 update 统一填充。
        let mut scene = Self {
            fill_buffer: dynamic_vertex_buffer(gpu, "ew_gis plot fill vertices", 0),
            line_buffer: dynamic_vertex_buffer(gpu, "ew_gis plot line instances", 0),
            point_buffer: dynamic_vertex_buffer(gpu, "ew_gis plot point instances", 0),
            fill_vertex_count: 0,
            fill_capacity_bytes: 4,
            line_capacity_bytes: 4,
            point_capacity_bytes: 4,
            line_instance_count: 0,
            point_instance_count: 0,
            groups: Vec::new(),
            draw_calls: 0,
            stats: PlotStats::default(),
            anchor_plane: lonlat_to_plane(DEMO_CENTER_LON, DEMO_CENTER_LAT),
            plane_x_bounds: [0.0, 0.0],
            document,
            built: None,
            dirty: true,
            buffer_reallocs: 0,
            element_cache: ElementGeometryCache::default(),
            cached_image_revision: None,
        };
        scene.update(gpu, mode, ellipsoid);
        scene
    }

    /// 返回背后的文档（只读）。
    ///
    /// 编辑必须走 `select`/`drag`/`delete`/`undo`，否则场景不会安排重建。
    pub fn document(&self) -> &PlotDocument {
        // 只读借用；编辑必须走场景方法以安排重建。
        &self.document
    }

    /// 返回文档的可变引用。
    ///
    /// 仅用于标签屏幕偏移等**不**影响几何的元数据；若修改了样式或几何，
    /// 必须自行调用 [`PlotDocument::touch`]，否则下一帧不会重建。
    pub fn document_mut(&mut self) -> &mut PlotDocument {
        &mut self.document
    }

    /// 用新文档替换当前文档。
    ///
    /// 场景保留缓冲区与重建策略，下一次 [`Self::update`] 会重写三个
    /// 批次。选择与撤销历史属于文档，因此替换后从空历史开始。
    pub fn replace_document(&mut self, document: PlotDocument) {
        // 替换文档后置脏，下一次 update 会重写三个批次。
        self.document = document;
        self.dirty = true;
    }

    /// 在模式/椭球变化或文档被编辑时重建 CPU 三角化与三个缓冲区。
    ///
    /// 返回是否真的重写了缓冲区。没有相机参数是有意设计：顶点已经
    /// 锚定（2D）或绝对（3D），平移/环绕无需重建；相机只贡献每帧的
    /// 裁剪矩阵（[`Self::camera_plane`] / [`Self::camera_globe`]）。
    // 重建条件：模式/椭球变化、场景脏、文档脏。三者都只与编辑数据
    // 有关，与相机无关，因此平移环绕不会触发三角化。
    pub fn update(&mut self, gpu: &GpuContext, mode: SceneMode, ellipsoid: Ellipsoid) -> bool {
        // 同时消费场景自身的脏标记与文档的脏标记；任一为真都要重建。
        // 同时消费两个脏标记：场景自身（替换文档）与文档（编辑）。
        let document_dirty = self.document.take_dirty();
        // 模式、椭球、场景、文档四者都没变时直接返回，避免无谓上传。
        if self.built == Some((mode, ellipsoid)) && !self.dirty && !document_dirty {
            return false;
        }
        let started = std::time::Instant::now();
        let mode_changed = self.built != Some((mode, ellipsoid));
        if mode_changed {
            self.element_cache.clear();
        }
        let image_revision = self
            .document
            .first_image_pattern()
            .map(|(_, pattern)| pattern.revision());
        if self.cached_image_revision != image_revision {
            self.element_cache.clear();
            self.cached_image_revision = image_revision;
        }
        if self.element_cache.len() > 0 {
            let live: HashSet<ElementId> = self
                .document
                .draw_order()
                .into_iter()
                .map(|index| self.document.elements()[index].id())
                .collect();
            self.element_cache.retain_ids(&live);
        }
        let geometry = PlotGeometry::from_document_cached(
            &self.document,
            mode,
            ellipsoid,
            &mut self.element_cache,
        );
        // 平面模式记录批次 x 范围用于世界副本裁剪；球面模式不需要。
        self.plane_x_bounds = if mode == SceneMode::Plane {
            geometry.x_bounds()
        } else {
            [0.0, 0.0]
        };
        let tessellate_ms = started.elapsed().as_secs_f64() * 1000.0;

        // Buffers are persistent: only grow when the new geometry exceeds the
        // current capacity. Rebuilding unchanged sizes reuses the existing GPU
        // allocation, so repeated edits do not churn buffer objects.
        let mut reallocated = 0u64;
        let fill_bytes = geometry.fill.len() * size_of::<PlotVertex>();
        let line_bytes = geometry.lines.len() * size_of::<PlotLineInstance>();
        let point_bytes = geometry.points.len() * size_of::<PlotPointInstance>();
        if fill_bytes as u64 > self.fill_capacity_bytes {
            self.fill_capacity_bytes = (fill_bytes.max(4) as u64).next_power_of_two();
            reallocated += 1;
            self.fill_buffer = dynamic_vertex_buffer(
                gpu,
                "ew_gis plot fill vertices",
                self.fill_capacity_bytes as usize,
            );
        }
        if line_bytes as u64 > self.line_capacity_bytes {
            self.line_capacity_bytes = (line_bytes.max(4) as u64).next_power_of_two();
            reallocated += 1;
            self.line_buffer = dynamic_vertex_buffer(
                gpu,
                "ew_gis plot line instances",
                self.line_capacity_bytes as usize,
            );
        }
        if point_bytes as u64 > self.point_capacity_bytes {
            self.point_capacity_bytes = (point_bytes.max(4) as u64).next_power_of_two();
            reallocated += 1;
            self.point_buffer = dynamic_vertex_buffer(
                gpu,
                "ew_gis plot point instances",
                self.point_capacity_bytes as usize,
            );
        }

        // 空批次跳过 write_buffer：wgpu 对零长度写入会 panic。
        if !geometry.fill.is_empty() {
            gpu.queue
                // 空批次跳过上传，避免 wgpu 对零长度写入报错。
                // 零长度写入在 wgpu 中非法，因此空批次必须跳过。
                .write_buffer(&self.fill_buffer, 0, bytemuck::cast_slice(&geometry.fill));
        }
        if !geometry.lines.is_empty() {
            gpu.queue
                .write_buffer(&self.line_buffer, 0, bytemuck::cast_slice(&geometry.lines));
        }
        if !geometry.points.is_empty() {
            gpu.queue.write_buffer(
                &self.point_buffer,
                0,
                bytemuck::cast_slice(&geometry.points),
            );
        }

        self.buffer_reallocs = self.buffer_reallocs.saturating_add(reallocated);
        self.fill_vertex_count = geometry.fill.len() as u32;
        self.line_instance_count = geometry.lines.len() as u32;
        self.point_instance_count = geometry.points.len() as u32;
        self.groups = geometry.groups;
        // 没有分层分组时退回旧行为：三个批次各一次 draw call。
        // 无分组时退回旧行为：每个非空批次各一次 draw call。
        // 没有分组时退回旧行为：每个非空批次各一次 draw call。
        self.draw_calls = if self.groups.is_empty() {
            u32::from(!geometry.fill.is_empty())
                + u32::from(!geometry.lines.is_empty())
                + u32::from(!geometry.points.is_empty())
        } else {
            // 否则逐组统计非空区间，空分组在构建阶段已经被过滤。
            self.groups
                .iter()
                .map(|group| {
                    u32::from(group.fill.0 != group.fill.1)
                        + u32::from(group.lines.0 != group.lines.1)
                        + u32::from(group.points.0 != group.points.1)
                })
                .sum()
        };
        log::debug!(
            "plot draw groups: {} ({} draw calls): {:?}",
            self.groups.len(),
            self.draw_calls,
            self.groups
        );
        self.stats = PlotStats {
            points: geometry.points.len(),
            segments: geometry.lines.len(),
            fill_triangles: geometry.fill.len() / 3,
            fill_vertices: geometry.fill.len(),
            rebuilds: self.stats.rebuilds + 1,
            rebuild_ms: started.elapsed().as_secs_f64() * 1000.0,
            tessellate_ms,
            buffer_reallocs: self.buffer_reallocs,
            cache_hits: self.element_cache.hits(),
            cache_misses: self.element_cache.misses(),
        };
        // 记录本次构建的（模式，椭球），作为下次跳过的依据。
        self.built = Some((mode, ellipsoid));
        self.dirty = false;

        log::info!(
            "plot geometry rebuilt for {}: {} fill triangles ({} vertices), {} segments, {} points, {:.3} ms (tessellation {:.3} ms)",
            mode.label(),
            self.stats.fill_triangles,
            self.stats.fill_vertices,
            self.stats.segments,
            self.stats.points,
            self.stats.rebuild_ms,
            self.stats.tessellate_ms
        );
        true
    }

    /// 选择形状（或传 `None` 清除），选择变化时安排重建。
    pub fn select(&mut self, id: Option<ShapeId>) -> bool {
        // 文档没有变化时 changed 为 false，不会置脏。
        let changed = self.document.select(id);
        self.dirty |= changed;
        changed
    }

    /// 删除选中的形状；确实删除时安排重建。
    pub fn delete_selected(&mut self) -> Option<ShapeId> {
        // 删除返回 Some 才需要重建。
        let removed = self.document.delete_selected();
        self.dirty |= removed.is_some();
        removed
    }

    /// 撤销最近一次已提交的形状编辑；栈非空时安排重建。
    pub fn undo(&mut self) -> bool {
        // 撤销返回 true 才需要重建。
        let undone = self.document.undo();
        // 撤销返回 true 才需要重建。
        self.dirty |= undone;
        undone
    }

    /// 开始拖拽指定形状，返回是否成功。
    pub fn begin_drag(&mut self, id: ShapeId, anchor: [f64; 2]) -> bool {
        // 开始拖拽不置脏：还没写几何。
        self.document.begin_drag(id, anchor)
    }

    /// 移动被拖拽形状；真正写入文档时安排重建。
    pub fn drag_to(&mut self, delta: [f64; 2]) -> bool {
        // drag_to 返回 true 表示几何被改写，需要重建。
        let changed = self.document.drag_to(delta);
        self.dirty |= changed;
        changed
    }

    /// 结束拖拽，返回提交了编辑步骤的形状 id。
    pub fn end_drag(&mut self) -> Option<ShapeId> {
        // 结束拖拽本身不改几何，因此不置脏。
        self.document.end_drag()
    }

    /// 一次性平移形状并提交为一次编辑（脚本化 `--move-plot` 路径）。
    pub fn translate_shape(&mut self, id: ShapeId, delta: [f64; 2]) -> bool {
        // 脚本化平移会真正写几何，changed 为 true 时置脏。
        let changed = self.document.translate_shape(id, delta);
        self.dirty |= changed;
        changed
    }

    /// 返回当前文档在一次世界副本中需要的 draw call 数
    /// （文档为空时为 0）。
    pub fn draw_calls(&self) -> u32 {
        // draw_calls 在 update 中计算并缓存。
        self.draw_calls
    }

    /// 构造平面模式的相机 uniform。
    // 平面 uniform 的关键是把“以相机地面点为原点”的矩阵平移到
    // “以 anchor_plane 为原点”，否则标绘会整体偏移。
    pub fn camera_plane(&self, camera: &PlaneCamera, aspect: f64, screen: [f32; 2]) -> PlotCamera {
        // 平面 uniform 由相机矩阵左乘平移得到。
        self.camera_plane_at(camera, aspect, screen, 0.0)
    }

    /// 在平面 x 方向平移 `offset_m` 后的相机 uniform，用于视口跨越
    /// 对经线时绘制多个世界副本。
    pub fn camera_plane_at(
        &self,
        camera: &PlaneCamera,
        aspect: f64,
        screen: [f32; 2],
        offset_m: f64,
    ) -> PlotCamera {
        // 平面相机以“地面点”为中心，而顶点以 anchor_plane 为原点；
        // 因此需要把矩阵平移 anchor - ground，才能让两者对齐。
        // 相机地面点与锚点可能不同，需要平移矩阵对齐。
        // 把相机矩阵从“地面点为原点”平移到“anchor_plane 为原点”。
        // 平移矩阵让锚定顶点落在相机注视的地面点上。
        let ground = lonlat_to_plane(camera.center_lon, camera.center_lat);
        let shift = Vec3::new(
            (self.anchor_plane[0] + offset_m - ground[0]) as f32,
            (self.anchor_plane[1] - ground[1]) as f32,
            0.0,
        );
        PlotCamera {
            view_proj: camera.view_proj(aspect) * Mat4::from_translation(shift),
            eye: camera.eye(),
            screen,
            depth_bias: plane_depth_bias(camera.height, camera.near),
        }
    }

    /// 返回批次在平面米空间中的 x 范围（相对 `anchor_plane`）。
    pub fn plane_x_bounds(&self) -> [f64; 2] {
        // 相对 anchor_plane 的 x 范围；球面模式为 [0,0]。
        self.plane_x_bounds
    }

    /// 返回需要绘制世界副本的平面 x 偏移。
    ///
    /// 相机中心被夹在 ±180°，一个视口最多跨两个世界，因此最多两个
    /// 锚定副本可见；空结果表示整个叠加层在屏幕外。
    pub fn plane_copy_offsets(&self, camera: &PlaneCamera, aspect: f64) -> Vec<f64> {
        // 纯函数，便于无 GPU 单测。
        // 纯函数，便于无 GPU 单测；最多三个世界副本。
        world_copies_in_view(self.anchor_plane, self.plane_x_bounds, camera, aspect)
    }

    /// 构造 3D 地球的相机 uniform。
    ///
    /// 顶点已经是绝对 ECEF，因此直接使用地球的裁剪矩阵，不加平移。
    pub fn camera_globe(&self, view: &GlobeView, screen: [f32; 2]) -> PlotCamera {
        // 球面顶点已是绝对 ECEF，直接复用地球矩阵。
        PlotCamera {
            view_proj: view.view_proj_f32(),
            eye: view.eye_relative,
            screen,
            depth_bias: GLOBE_BIAS,
        }
    }
}

/// 计算 2D 平面的裁剪空间深度偏置（`w` 的比例）。
///
/// 标绘与瓦片严格共面，而 9,000 km 视高下一个 f32 深度步长约等于
/// 10 km 地面距离，因此必须人造一个分离量。两个边界决定取值：
///
/// * 至少几个 f32 深度 ULP，保证瓦片/标绘的舍入误差不会决定胜负
///   （两条路径以不同顺序计算同一个矩阵乘积）；
/// * 至多图标叠加层高度的一半，因为图标在填充之后绘制且不写深度，
///   不能被标绘“顶穿”。
// 偏置随视高平方反比缩放：近处小到几米、远处大到数公里，
// 始终让标绘稳定压在瓦片之上而不顶掉图标。
fn plane_depth_bias(height: f64, near: f32) -> [f32; 3] {
    // 偏置上界随视高平方衰减，近处只相当于几米。
    let height = height.max(1.0);
    // 低于 1 米的高度没有现实意义，夹到 1 避免除零。
    // 视高至少 1 米；净空取图标高度的一半，防止标绘顶掉图标。
    let clearance = 0.5 * demo_altitude(height as f32) as f64;
    // 预留出图标高度的一半作为净空，再换算成裁剪空间偏置。
    // 净空取图标高度的一半，防止标绘顶掉图标叠加层。
    let cap = clearance * near.max(1.0) as f64 / (height * height);
    // 上界随视高平方衰减：越近偏置越小，越远越大但仍受 MIN/MAX 限制。
    let base = (cap as f32).clamp(PLANE_BIAS_MIN, PLANE_BIAS_MAX);
    [base, base + PLANE_BIAS_STEP, base + 2.0 * PLANE_BIAS_STEP]
}

/// 创建一个动态顶点/实例缓冲区，大小至少 4 字节。
///
/// `wgpu` 不允许零尺寸缓冲区，因此空批次也分配 4 字节；`COPY_DST`
/// 让 CPU 可以每帧写入，`VERTEX` 让它可以绑定到管线。
fn dynamic_vertex_buffer(gpu: &GpuContext, label: &str, size: usize) -> wgpu::Buffer {
    // 零尺寸缓冲区非法，至少分配 4 字节。
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(4) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

// ===========================================================================
// 单元测试
// ===========================================================================
// 测试集中在文档模型、三角化与绘制分组三块；GPU 资源不在单测范围内，
// 因此所有断言都通过 `PlotGeometry` 或文档 API 观察结果。测试命名统一
// 采用 `should_<期望>_when_<条件>` 或陈述句，便于按行为筛选。
// ---------------------------------------------------------------------------
// 测试覆盖矩阵
// ---------------------------------------------------------------------------
// 1. 文档模型：增删改查、选择、分组、层级、撤销/重做、业务键 upsert；
// 2. 几何生成：平面/球面、跨对经线、极区、位图/渐变/图案填充、
//    箭头、虚线相位、深度偏置；
// 3. 性能边界：1 千批量样式、1 万批量增删、10 万批量增删；
// 4. 拾取与框选：点/线/面命中、包围盒相交、隐藏元素仍可框选。
//
// 数值断言统一使用容差而非精确相等，原因是：
// * 经纬度经过归一化与局部展开，末位可能有 1e-12 量级差异；
// * 球面投影涉及三角函数，跨平台实现可能有 1 ulp 差异；
// * 深度偏置是 f32，边界比较必须留出 STEP 的余量。
//
// 所有测试都不创建 GPU 资源；几何结果通过 `PlotGeometry` 的
// 顶点/实例数组观察，因此可以在无显卡的 CI 上运行。
// ---------------------------------------------------------------------------
// 数值容差与稳定性约定
// ---------------------------------------------------------------------------
// * 经纬度比较使用 1e-12 容差：归一化与展开会引入末位误差；
// * 像素/米制比较使用 1e-6 或更大的绝对容差：f32 在百万量级只有
//   约 0.1 米分辨率；
// * 球面投影比较允许 1 ulp 差异，测试用公里级容差而不是精确相等；
// * 深度偏置是 f32 且依赖视高，边界断言必须留出 PLANE_BIAS_STEP；
// * 演示数据的随机抖动使用整数哈希，保证跨平台完全一致。
// ---------------------------------------------------------------------------
// 实现细节与常见陷阱
// ---------------------------------------------------------------------------
// 这一节记录维护本文件时最容易踩的坑，测试无法完全覆盖的约束也放在
// 这里，避免后来者从代码反推设计意图。
//
// 1. 为什么形状用整文档快照，而元素用命令式撤销？
//    旧版形状只有四个平行向量与一张 id 表，整份快照最多几百 KB，
//    克隆成本远低于维护四套增量命令；元素则可能上万个，每个都带有
//    样式、分组与图层，整份快照会随文档线性增长，因此只克隆被事务
//    触及的元素。
//
// 2. id 分配与索引一致性
//    * `ShapeId` 在 `PlotDocument::new` 时一次性分配，按类型连续；
//    * `ElementId` 由 `next_element` 单调分配，删除后不复用；
//    * `index` 是 id -> 下标的哈希表，删除元素后必须 `rebuild_index`；
//    * `ShapeRef` 是“当前下标”，删除中间形状后会失效，不能长期缓存。
//
// 3. 经度、对经线与极区
//    * 所有写入文档的经度都会归一化到 [-180, 180)；
//    * 局部坐标计算前先用 `nearest_lon` 展开，保证跨接缝只差 2°；
//    * 球面扇区不能使用局部东/北坐标系：极区该坐标系奇异，必须直接
//      投影地理环；
//    * 纬度在扇区平移时夹取到 [-90, 90]，避免锚点越界。
//
// 4. 平面与球面的差异
//    * 平面顶点 z 恒为 0，锚定在演示中心；
//    * 球面顶点是绝对 ECEF，并抬升 250–420 米；
//    * 平面用裁剪空间偏置分离深度，球面用固定常数偏置；
//    * 平面需要世界副本裁剪（跨对经线时画 2–3 份），球面不需要。
//
// 5. 绘制分组
//    * 分组键 =（图层 id、元素 order、种类相位、混合模式）；
//    * 键变化时必须关闭旧组，否则相邻图层会被错误地合并；
//    * 空组（只有图标/标签）在构建结束时过滤，避免零长度 draw call；
//    * 没有元素时 `groups` 为空，渲染层退回“三个批次各一次”的旧行为。
//
// 6. 三角化与精度
//    * 填充按 3 层同心环细分，弦高从 ~800 m 降到 ~100 m；
//    * 球面线段按 40 km 弦长切分，避免中点沉入椭球；
//    * 位图填充把包围盒切成 32×32 网格，边缘精度与顶点数折中；
//    * 所有比较使用容差，禁止对浮点几何做精确相等断言。
//
// 7. 选择与光标
//    * 形状选择（`selected`）与元素选择（`selection`）是两套状态；
//    * 拾取按绘制顺序逆序，先命中上层；
//    * 框选不考虑可见性，隐藏元素仍会被报告；
//    * 标签不参与几何拾取，由调用方根据布局盒判断。
//
// 8. 复杂度速查
//    * `element`/`parent`/`is_element_selected`：O(1) 期望；
//    * `locate`：O(log n)，四种类型各二分一次；
//    * `draw_order`/`box_select`/`roots`：O(n) 或 O(n log n)；
//    * `remove_element`/`clear_layer`：O(n)，因为要重建索引；
//    * `descendants`/`subtree_depth`：O(子树大小)。
//
// 9. 测试为何不建 GPU 资源
//    几何结果完全体现在 `PlotGeometry` 的三个数组与 `groups` 中，
//    GPU 只负责上传与绘制。把三角化与上传解耦后，绝大多数回归可以
//    在无显卡的 CI 上运行；只有管线/着色器变更才需要截图测试。
// ---------------------------------------------------------------------------
// 评审与改动清单
// ---------------------------------------------------------------------------
// 修改本文件时建议按以下顺序检查，避免只改一处导致其他路径失配：
//
// 1. 新增图元：
//    * 在 `PlotElement` 增加变体，并补齐 `Element` trait 的四个方法；
//    * 在 `PlotElement::label_anchor`/`bounds`/`translate` 增加分支；
//    * 在 `PlotGeometry::push_elements` 增加绘制分支；
//    * 在 `PlotDocument::pick_element` 增加命中分支；
//    * 在 `element_vertices`/`insert/remove/move_vertex` 增加顶点编辑；
//    * 若支持业务 id，再增加 `upsert_*` 包装。
//
// 2. 修改图层/分组语义：
//    * `Layers::is_drawable` 与 `draw_order` 必须一致；
//    * 分组隐藏/禁用要同时影响元素绘制与框选提示；
//    * 混合模式必须进入 `DrawGroup`，否则相邻图元会被合并。
//
// 3. 修改撤销行为：
//    * 形状级用整文档快照，元素级用命令；
//    * 新增/删除必须记录父链与业务映射；
//    * 事务提交时 after 必须从文档回读，不能沿用旧克隆；
//    * 任何新命令都要同时实现 undo 与 redo 两个方向。
//
// 4. 修改投影/几何：
//    * 平面顶点保持 z=0，球面顶点保持抬升；
//    * 跨对经线的路径先用 nearest_lon 展开；
//    * 球面长线段按 MAX_CHORD_M 细分；
//    * 填充保持至少 3 层同心环；
//    * 所有新几何都要有“顶点有限、半径合理”的测试。
//
// 5. 修改测试：
//    * 数值断言使用容差，禁止精确相等；
//    * 性能测试给出明确预算与失败信息；
//    * 新增错误分支必须同时断言错误类型。
#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个包含全部元素种类的文档，返回文档与按创建顺序排列的 id。
    ///
    /// 图层取默认图层，坐标固定在 116E/39N 附近，覆盖点、线、面、扇区、
    /// 图标与标签；需要逐类型分派的测试直接复用这份 fixture。
    fn all_element_kinds() -> (PlotDocument, Vec<ElementId>) {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let ids = vec![
            document.add_point(layer, 116.0, 39.0, 5.0),
            document.add_line(layer, vec![[116.0, 39.0], [117.0, 40.0]]),
            document.add_area(layer, vec![[116.0, 39.0], [117.0, 39.0], [117.0, 40.0]]),
            document.add_sector(layer, 116.0, 39.0, 20_000.0, 0.0, 90.0),
            document.add_icon(layer, 116.0, 39.0, 12.0, IconAssetId::new(1, 1)),
            document.add_label(layer, 116.0, 39.0, LabelSpec::simple("target")),
        ];
        (document, ids)
    }

    /// 验证所有元素种类都暴露一致的公共状态 API。
    ///
    /// 场景：对点、线、面、扇区、图标、标签逐一套用 `Element` trait 的
    /// 可见性、启用、分组与样式访问器。
    ///
    /// 断言：
    /// * `set_enabled`/`set_visible` 与对应 getter 一致；
    /// * 分组的增删清空行为一致；
    /// * 样式写入后能通过 `style()`/`style_mut()` 读回。
    ///
    /// 该测试防止新增图元时漏实现某个公共方法，导致批量操作静默失效。
    #[test]
    // 六种图元逐一验证公共 API；新增图元若漏实现某个方法，
    // 这里会直接编译失败或断言失败。
    // 这个循环同时覆盖 6 种图元的公共状态；任何一个方法签名不一致
    // 都会在编译期暴露。
    fn should_expose_the_same_common_state_api_on_every_element() {
        let (mut document, ids) = all_element_kinds();
        // 用覆盖全部种类的文档做 API 一致性检查：每个元素都逐一调用
        // setter 与 getter，避免只测到某个类型就误判所有类型都通过。
        // 分组先建好，循环内反复 add/remove，验证状态不会在类型间串味。
        // 用全种类文档做 API 一致性检查，避免只测到某一类型。
        let group = document.layers_mut().add_group("g");
        // 循环内不做任何清空/重建，确保状态修改在元素之间相互独立；
        // 如果某个 setter 意外清掉其他字段，会在下一种类型的断言中暴露。
        for id in &ids {
            let element = document.element_mut(*id).unwrap();
            element.set_enabled(false);
            assert!(!element.is_enabled());
            element.set_enabled(true);
            assert!(element.enabled());

            element.set_visible(false);
            assert!(!element.is_visible());
            element.set_visible(true);
            assert!(element.is_visible());

            element.add_group(group);
            assert_eq!(element.groups(), &[group]);
            element.remove_group(group);
            assert!(element.groups().is_empty());
            element.add_group(group);
            element.clear_groups();
            assert!(element.groups().is_empty());

            element.set_fill([0.1, 0.2, 0.3, 0.4]);
            element.set_stroke([0.5, 0.6, 0.7, 0.8]);
            element.set_stroke_px(3.5);
            assert_eq!(element.style().fill, [0.1, 0.2, 0.3, 0.4]);
            assert_eq!(element.style().stroke, [0.5, 0.6, 0.7, 0.8]);
            assert_eq!(element.style().stroke_px, 3.5);
            element.style_mut().stroke_px = 4.5;
            assert_eq!(element.style().stroke_px, 4.5);
        }
    }

    /// 验证每种图元都提供可用的几何 setter 与查询。
    ///
    /// 场景：分别对点、线、面、扇区、图标、标签调用位置/尺寸/文本等
    /// setter，再读取 `position`、`bounds`、`label_anchor`。
    ///
    /// 断言：位置更新生效；点/图标/标签的包围盒退化为单点；线与面的
    /// 包围盒非空；标签的文本、优先级与像素偏移同步更新。
    ///
    /// 注意线的 `position()` 取最后一个顶点，这是标签锚点的约定。
    // 线的 position() 取最后一个顶点；这是标签锚点约定，不是 bug。
    #[test]
    fn should_expose_geometry_setters_and_queries_on_each_kind() {
        // 六个 match 分支逐类型解构；任何一个分支的 setter 行为不同都会
        // 在这里被单独断言，而不是被前一个类型的通过结果掩盖。
        let (mut document, ids) = all_element_kinds();
        // 逐类型解构，确保每个分支都执行到；`unreachable!` 同时充当
        // 类型断言，若枚举新增变体而测试未更新，会在这里暴露。
        let [point, line, area, sector, icon, label] = ids.as_slice() else {
            unreachable!()
        };
        match document.element_mut(*point).unwrap() {
            PlotElement::Point(point) => {
                point.set_position(100.0, 20.0);
                point.set_size_px(9.0);
                assert_eq!(point.position(), [100.0, 20.0]);
                assert_eq!(point.bounds(), Some([100.0, 20.0, 100.0, 20.0]));
                assert_eq!(point.label_anchor(), Some([100.0, 20.0]));
            }
            _ => unreachable!(),
        }
        match document.element_mut(*line).unwrap() {
            PlotElement::Line(line) => {
                line.set_points(vec![[1.0, 2.0], [3.0, 4.0]]);
                line.points_mut().push([5.0, 6.0]);
                assert_eq!(line.position(), [3.0, 4.0]);
                assert_eq!(line.label_anchor(), Some([3.0, 4.0]));
                assert!(line.bounds().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*area).unwrap() {
            PlotElement::Area(area) => {
                area.set_ring(vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]]);
                area.ring_mut().push([0.0, 2.0]);
                assert_eq!(area.position(), [1.0, 1.0]);
                assert!(area.bounds().is_some());
                assert!(area.label_anchor().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*sector).unwrap() {
            PlotElement::Sector(sector) => {
                sector.set_center(10.0, 20.0);
                sector.set_radius_m(50_000.0);
                sector.set_sweep(10.0, 80.0);
                assert_eq!(sector.position(), [10.0, 20.0]);
                assert!(sector.bounds().is_some());
                assert!(sector.label_anchor().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*icon).unwrap() {
            PlotElement::Icon(icon) => {
                icon.set_position(30.0, 40.0);
                icon.set_size_px(24.0);
                icon.set_rotation_deg(45.0);
                icon.set_asset(IconAssetId::new(1, 7));
                assert_eq!(icon.asset, Some(IconAssetId::new(1, 7)));
                assert_eq!(icon.position(), [30.0, 40.0]);
                assert_eq!(icon.bounds(), Some([30.0, 40.0, 30.0, 40.0]));
                assert!(icon.label_anchor().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*label).unwrap() {
            PlotElement::Label(label) => {
                label.set_position(50.0, 60.0);
                label.set_text("updated");
                label.set_priority(12);
                label.set_offset_px(4.0, -3.0);
                assert_eq!(label.position(), [50.0, 60.0]);
                assert_eq!(label.bounds(), Some([50.0, 60.0, 50.0, 60.0]));
                assert_eq!(label.label_anchor(), Some([50.0, 60.0]));
                assert_eq!(label.label().unwrap().text, "updated");
                assert_eq!(label.label().unwrap().priority, 12);
                assert_eq!(label.label().unwrap().offset_px, [4.0, -3.0]);
            }
            _ => unreachable!(),
        }
    }

    /// 验证业务 id 与文档级样式包装方法。
    ///
    /// 场景：用 `upsert_point` 以字符串业务 id 插入点，再调用文档的
    /// `set_element_fill`/`set_element_stroke`/`set_element_stroke_px`/
    /// `set_element_style`。
    ///
    /// 断言：`business_id()` 返回原始字符串；四个样式写入都返回 `true`。
    ///
    /// 该测试覆盖宿主最常用的“按业务键更新样式”路径。
    #[test]
    fn should_expose_business_id_and_document_style_wrappers() {
        // 业务键使用字符串字面量，文档内部会转成 BusinessId；
        // 这里同时验证 Into 转换与查询路径。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 只关心业务键与样式包装：使用空文档和默认图层，避免演示数据
        // 影响元素计数。
        let layer = document.layers().default_layer();
        let id = document.upsert_point("target-1", layer, 116.0, 39.0, 4.0);
        assert_eq!(
            document
                .element(id)
                .unwrap()
                .business_id()
                .map(|id| id.as_str()),
            Some("target-1")
        );
        assert!(document.set_element_fill(id, [1.0, 0.0, 0.0, 1.0]));
        assert!(document.set_element_stroke(id, [0.0, 1.0, 0.0, 1.0]));
        assert!(document.set_element_stroke_px(id, 3.0));
        assert!(document.set_element_style(id, CommonStyle::default()));
    }

    /// 验证建组与拆组都可撤销、可重做。
    ///
    /// 场景：先清空历史，把两个点放进同一分组；随后撤销、重做、拆组、
    /// 再撤销拆组。
    ///
    /// 断言：
    /// * 撤销建组后成员不再包含该组，分组定义也从图层表消失；
    /// * 重做后成员与分组定义同时恢复；
    /// * 撤销拆组后分组重新出现在两者中。
    ///
    /// 分组同时写元素与图层表，因此必须整组回滚，不能只回滚一侧。
    #[test]
    fn should_undo_and_redo_group_and_ungroup() {
        // 先建两个点再建组，确保组内成员数量足够验证“整组回滚”。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 先清空历史：建组/拆组的撤销断言依赖“栈里只有本次操作”。
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        document.clear_element_history();
        let group = document.group_elements(&[a, b]).unwrap();
        assert!(document.element(a).unwrap().groups().contains(&group));
        assert!(document.undo_element_edit());
        assert!(document.element(a).unwrap().groups().is_empty());
        assert!(document.layers().group(group).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(a).unwrap().groups().contains(&group));
        assert!(document.layers().group(group).is_some());

        document.clear_element_history();
        assert_eq!(document.ungroup_elements(group), 2);
        assert!(document.element(a).unwrap().groups().is_empty());
        assert!(document.undo_element_edit());
        assert!(document.element(a).unwrap().groups().contains(&group));
        assert!(document.layers().group(group).is_some());
    }

    /// 验证新增元素记录为一步撤销，并可重做。
    ///
    /// 场景：清空历史后 `add_point`，检查撤销栈深度为 1。
    ///
    /// 断言：撤销后元素消失；重做后元素与其 id 恢复。
    ///
    /// 新增路径通过 `record_set_edit` 记录，而不是整文档快照。
    #[test]
    fn should_undo_and_redo_an_added_element() {
        // 新增路径的撤销只应移除元素，不应影响图层或其他元素。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 清空历史后再新增，确保撤销栈深度为 1 而不是被 fixture 污染。
        let layer = document.layers().default_layer();
        document.clear_element_history();
        let id = document.add_point(layer, 3.0, 4.0, 5.0);
        assert_eq!(document.element_undo_depth(), 1);
        assert!(document.element(id).is_some());
        assert!(document.undo_element_edit());
        assert!(document.element(id).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(id).is_some());
    }

    /// 验证复制与删除都各记录一步撤销。
    ///
    /// 场景：清空历史后复制一个点，再撤销/重做；随后删除源点，再撤销/
    /// 重做。
    ///
    /// 断言：复制体在撤销后消失、重做后出现；源点在删除撤销后恢复、
    /// 重做后再次消失。
    ///
    /// 覆盖 `ElementCommand::Set` 的两个方向（新增与删除）。
    #[test]
    fn should_undo_and_redo_duplicate_and_remove() {
        // 复制体与源元素使用同一图层；偏移量只影响几何，不影响 id。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 复制和删除各清空一次历史，分别验证两类命令的撤销方向。
        let layer = document.layers().default_layer();
        let source = document.add_point(layer, 1.0, 2.0, 5.0);
        document.clear_element_history();
        let copies = document.duplicate_elements(&[source], [1.0, 1.0]);
        assert_eq!(copies.len(), 1);
        assert!(document.element(copies[0]).is_some());
        assert!(document.undo_element_edit());
        assert!(document.element(copies[0]).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(copies[0]).is_some());

        document.clear_element_history();
        assert!(document.remove_element(source));
        assert!(document.element(source).is_none());
        assert!(document.undo_element_edit());
        assert!(document.element(source).is_some());
        assert!(document.redo_element_edit());
        assert!(document.element(source).is_none());
    }

    /// 验证粘贴操作可撤销、可重做。
    ///
    /// 场景：选中源点、复制到剪贴板、清空历史，再以偏移量粘贴。
    ///
    /// 断言：粘贴产生一个元素；撤销后消失；重做后重新出现。
    ///
    /// 剪贴板保存的是克隆，因此撤销不会影响源元素。
    #[test]
    fn should_undo_a_paste() {
        // 剪贴板保存的是克隆，因此粘贴后修改源元素不会影响粘贴结果。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 复制到剪贴板后清空历史，使粘贴成为唯一可撤销的操作。
        let layer = document.layers().default_layer();
        let source = document.add_point(layer, 0.0, 0.0, 4.0);
        document.select_elements([source], SelectionMode::Replace);
        document.copy_selected();
        document.clear_element_history();
        let pasted = document.paste_clipboard([2.0, 2.0]);
        assert_eq!(pasted.len(), 1);
        assert!(document.element(pasted[0]).is_some());
        assert!(document.undo_element_edit());
        assert!(document.element(pasted[0]).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(pasted[0]).is_some());
    }

    /// 验证线/面的顶点插入、移动、删除及错误分支。
    ///
    /// 场景：对两点线依次执行中间插入、移动、删除，再尝试删到少于 2 点、
    /// 以及越界插入；对面执行追加与删除；对扇区执行顶点编辑。
    ///
    /// 断言：
    /// * 插入后顶点顺序正确，删除后长度减一；
    /// * 低于最小点数返回 `TooFewVertices`；
    /// * 越界返回 `IndexOutOfBounds`；
    /// * 不支持的图元返回 `WrongKind`，未知 id 返回 `NotFound`。
    ///
    /// 线/面的最小点数分别是 2 与 3。
    #[test]
    // 两条错误分支都必须显式覆盖：少于最小点数、索引越界。
    fn should_edit_line_and_area_vertices() {
        // 线从两个点开始，插入中间点后仍保持点数递增。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 线从 2 点开始，便于验证“删到少于 2 点”的错误分支。
        let layer = document.layers().default_layer();
        let line = document.add_line(layer, vec![[0.0, 0.0], [1.0, 1.0]]);
        assert_eq!(document.insert_element_vertex(line, 1, [0.5, 0.25]), Ok(()));
        assert_eq!(
            document.element_vertices(line),
            Some(vec![[0.0, 0.0], [0.5, 0.25], [1.0, 1.0]])
        );
        assert_eq!(document.move_element_vertex(line, 0, [-1.0, -1.0]), Ok(()));
        assert_eq!(document.remove_element_vertex(line, 1), Ok(()));
        assert_eq!(document.element_vertices(line).unwrap().len(), 2);
        assert_eq!(
            document.remove_element_vertex(line, 0),
            Err(VertexEditError::TooFewVertices)
        );
        assert_eq!(
            document.insert_element_vertex(line, 9, [9.0, 9.0]),
            Err(VertexEditError::IndexOutOfBounds)
        );

        let area = document.add_area(layer, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
        assert_eq!(document.insert_element_vertex(area, 3, [0.0, 1.0]), Ok(()));
        assert_eq!(document.element_vertices(area).unwrap().len(), 4);
        assert_eq!(document.remove_element_vertex(area, 0), Ok(()));
        assert_eq!(
            document.remove_element_vertex(area, 0),
            Err(VertexEditError::TooFewVertices)
        );

        let sector = document.add_sector(layer, 0.0, 0.0, 1_000.0, 0.0, 90.0);
        assert_eq!(
            document.move_element_vertex(sector, 0, [0.0, 0.0]),
            Err(VertexEditError::WrongKind)
        );
        assert_eq!(
            document.move_element_vertex(ElementId(999), 0, [0.0, 0.0]),
            Err(VertexEditError::NotFound)
        );
    }

    /// 验证事务内的顶点编辑只产生一步撤销。
    ///
    /// 场景：清空历史，`begin_element_edit` 后移动线的第一个顶点，
    /// 再提交事务。
    ///
    /// 断言：提交后顶点为新值；撤销后回到旧值，且只撤销一步。
    ///
    /// 若没有事务，每次 `move_element_vertex` 都会单独入栈。
    #[test]
    fn should_undo_a_vertex_edit_inside_a_transaction() {
        // 事务只包裹一次顶点移动；提交后撤销栈应只有一条命令。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 事务内只改一个顶点；提交时才生成 Modified 命令。
        let layer = document.layers().default_layer();
        let line = document.add_line(layer, vec![[0.0, 0.0], [1.0, 1.0]]);
        document.clear_element_history();
        assert_eq!(document.begin_element_edit([line]), 1);
        document.move_element_vertex(line, 0, [5.0, 5.0]).unwrap();
        assert!(document.commit_element_edit());
        assert_eq!(document.element_vertices(line).unwrap()[0], [5.0, 5.0]);
        assert!(document.undo_element_edit());
        assert_eq!(document.element_vertices(line).unwrap()[0], [0.0, 0.0]);
    }

    /// 验证样式修改事务的撤销与重做。
    ///
    /// 场景：清空历史，在事务内修改填充色与描边宽度，提交后撤销再重做。
    ///
    /// 断言：撤销恢复原始样式且撤销栈清空、重做栈为 1；重做恢复新样式
    /// 且重做栈清空。
    ///
    /// 该测试同时验证 `before`/`after` 配对没有错位。
    #[test]
    fn should_undo_and_redo_an_element_transaction() {
        // 原始样式在事务前读取，作为撤销后的比较基准。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 记录原始样式，撤销后逐字段比较，避免只比较某一个字段。
        let layer = document.layers().default_layer();
        let id = document.add_point(layer, 1.0, 2.0, 5.0);
        document.clear_element_history();
        let original = document.element(id).unwrap().style();
        assert_eq!(document.begin_element_edit([id]), 1);
        document.set_element_fill(id, [1.0, 0.0, 0.0, 1.0]);
        document.set_element_stroke_px(id, 7.0);
        assert!(document.commit_element_edit());
        assert_eq!(document.element_undo_depth(), 1);

        assert!(document.undo_element_edit());
        assert_eq!(document.element(id).unwrap().style(), original);
        assert_eq!(document.element_undo_depth(), 0);
        assert_eq!(document.element_redo_depth(), 1);

        assert!(document.redo_element_edit());
        assert_eq!(document.element(id).unwrap().style().stroke_px, 7.0);
        assert_eq!(document.element_redo_depth(), 0);
    }

    /// 验证删除元素后 id 索引仍保持一致。
    ///
    /// 场景：连续添加 a/b/c 三个点，删除中间的 b，再添加 d。
    ///
    /// 断言：删除后 c 仍可访问且图层不变；a/c/d 都存在。
    ///
    /// 下标在删除后会前移，`rebuild_index` 必须整体重建，否则 c 会指向
    /// 已删除元素或越界。
    #[test]
    fn should_keep_the_element_index_consistent_after_removal() {
        // 三个点按顺序创建；删除中间元素用于验证索引重建。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 三个点按 a/b/c 插入，删除中间元素后检查后续 id 仍然可查。
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        let c = document.add_point(layer, 2.0, 2.0, 4.0);
        assert_eq!(document.element(c).unwrap().layer(), layer);
        assert!(document.remove_element(b));
        assert!(document.element(b).is_none());
        assert_eq!(document.element(c).unwrap().layer(), layer);
        let d = document.add_point(layer, 3.0, 3.0, 4.0);
        assert!(document.element(a).is_some());
        assert!(document.element(c).is_some());
        assert!(document.element(d).is_some());
    }

    /// 验证 1000 个元素的批量样式更新足够快且只记一步撤销。
    ///
    /// 场景：创建 1000 个点，清空历史，用 `set_elements_style` 批量改样式。
    ///
    /// 断言：返回命中数 1000；耗时低于 250 ms；所有元素样式一致；撤销栈
    /// 深度为 1；撤销后样式回到旧值。
    ///
    /// 该测试防止批量接口退化成逐元素 O(n²) 查找。
    #[test]
    fn should_update_many_elements_in_one_batch() {
        // 1000 个点足以暴露 O(n²) 实现，又不会让测试运行过久。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 1000 个点足以让 O(n²) 实现明显超时，又不会拖慢测试套件。
        let layer = document.layers().default_layer();
        let ids: Vec<_> = (0..1_000)
            .map(|index| document.add_point(layer, index as f64 * 0.1, 39.0, 4.0))
            .collect();
        document.clear_element_history();
        let style = CommonStyle {
            fill: [1.0, 0.0, 0.0, 1.0],
            stroke: [0.0, 1.0, 0.0, 1.0],
            stroke_px: 5.0,
        };
        let started = std::time::Instant::now();
        assert_eq!(document.set_elements_style(ids.clone(), style), 1_000);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        assert!(elapsed < 250.0, "batch style took {elapsed:.1} ms");
        assert!(
            ids.iter()
                .all(|id| document.element(*id).unwrap().style() == style)
        );
        assert_eq!(document.element_undo_depth(), 1);
        assert!(document.undo_element_edit());
        assert!(
            ids.iter()
                .all(|id| document.element(*id).unwrap().style() != style)
        );
    }

    /// 验证 10 万元素的插入、平移、删除都能在预算内完成。
    ///
    /// 场景：批量插入 100,000 个点，整体平移，再批量删除，最后撤销删除。
    ///
    /// 断言：插入/平移/删除各低于 5 s；删除后撤销能恢复全部元素。
    ///
    /// 这是规模回归测试：批量路径必须保持 O(n)，不能因逐个按 id 查找而
    /// 退化。
    #[test]
    // 10 万规模测试使用宽松预算（5 s），主要防止 O(n²) 退化；
    // 正常实现通常在几十毫秒内完成。
    // 三段计时分别对应插入、平移、删除；任意一段超预算都说明批量
    // 路径退化成逐元素操作。
    // 三段计时：插入、平移、删除；任一段超预算都说明退化为 O(n²)。
    fn should_handle_one_hundred_thousand_elements_in_a_batch() {
        // 10 万规模使用宽松预算，主要防止复杂度退化而不是卡死 CI。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 10 万规模只做插入/平移/删除三段，避免测试时间过长。
        let layer = document.layers().default_layer();
        document.clear_element_history();
        let elements = (0..100_000).map(|index| {
            PlotElement::Point(PointElement::new(
                ElementId(0),
                layer,
                (index % 360) as f64 - 180.0,
                (index / 360) as f64 * 0.1 - 80.0,
                4.0,
            ))
        });
        let started = std::time::Instant::now();
        let ids = document.add_elements(elements);
        let insert_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(ids.len(), 100_000);
        assert!(insert_ms < 5_000.0, "100k insert took {insert_ms:.1} ms");

        let started = std::time::Instant::now();
        assert_eq!(document.translate_elements(ids.clone(), 1.0, 0.5), 100_000);
        let translate_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert!(
            translate_ms < 5_000.0,
            "100k translate took {translate_ms:.1} ms"
        );

        let started = std::time::Instant::now();
        assert_eq!(document.remove_elements(ids), 100_000);
        let remove_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert!(remove_ms < 5_000.0, "100k remove took {remove_ms:.1} ms");
        assert!(document.undo_element_edit());
        assert_eq!(document.elements().len(), 100_000);
    }

    /// 验证 1 万元素的批量插入与删除只产生一步撤销。
    ///
    /// 场景：`add_elements` 插入 10,000 个点，再 `remove_elements` 删除。
    ///
    /// 断言：插入后长度为 10,000、撤销栈深度为 1；插入与删除各低于
    /// 1 s；撤销删除后恢复 10,000 个元素。
    ///
    /// 与 10 万测试共享同一条批量路径，但预算更严格，便于定位性能回退。
    #[test]
    fn should_insert_and_remove_elements_in_one_batch() {
        // 1 万规模使用更严格预算，便于定位性能回退。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 1 万规模使用更严格的 1 s 预算，便于定位性能回退。
        let layer = document.layers().default_layer();
        document.clear_element_history();
        let elements = (0..10_000).map(|index| {
            PlotElement::Point(PointElement::new(
                ElementId(0),
                layer,
                (index % 360) as f64 - 180.0,
                (index / 360) as f64 - 80.0,
                4.0,
            ))
        });
        let started = std::time::Instant::now();
        let ids = document.add_elements(elements);
        let insert_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(ids.len(), 10_000);
        assert_eq!(document.elements().len(), 10_000);
        assert_eq!(document.element_undo_depth(), 1);
        assert!(insert_ms < 1_000.0, "batch insert took {insert_ms:.1} ms");

        let started = std::time::Instant::now();
        assert_eq!(document.remove_elements(ids), 10_000);
        let remove_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert!(document.elements().is_empty());
        assert!(remove_ms < 1_000.0, "batch remove took {remove_ms:.1} ms");
        assert!(document.undo_element_edit());
        assert_eq!(document.elements().len(), 10_000);
    }

    /// 验证扇区可以用位图图案填充。
    ///
    /// 场景：创建 2×2 RGBA 图案，把 90° 扇区的填充样式设为 `Image`，
    /// 再三角化平面几何。
    ///
    /// 断言：填充三角形数大于 100。
    ///
    /// 位图路径把包围盒切成 32×32 网格，因此顶点数远高于纯色扇形。
    #[test]
    // 位图填充走 32×32 网格，因此三角形数远高于纯色扇形。
    fn should_fill_a_sector_with_a_bitmap_pattern() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 2×2 图案只有 4 个像素，足以验证 UV 与样式编码，不依赖外部资源。
        let pattern = document
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
                ],
            )
            .unwrap();
        let layer = document.layers().default_layer();
        let id = document.add_sector(layer, 116.0, 39.0, 100_000.0, 0.0, 90.0);
        if let Some(PlotElement::Sector(sector)) = document.element_mut(id) {
            sector.set_fill_style(FillStyle::Image {
                pattern,
                tile: 1.0,
                offset: [0.0, 0.0],
                rotation_deg: 0.0,
            });
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(geometry.fill.len() / 3 > 100);
    }

    /// 验证面积与椭圆都能走位图填充路径。
    ///
    /// 场景：同一图案分别用于矩形面与椭圆，三角化后检查 UV 与参数。
    ///
    /// 断言：
    /// * 填充顶点存在多于一种 UV（说明确实生成了纹理坐标）；
    /// * 所有顶点的填充样式编码为 5（位图）；
    /// * 三角形数大于 100。
    ///
    /// 若 UV 全相同，片元着色器只会采到一个像素，填充会退化成纯色。
    #[test]
    // UV 多样性是位图路径的关键断言：UV 全相同意味着只采到一个像素。
    fn should_fill_area_and_ellipse_with_a_bitmap_pattern() {
        // 同一图案用于面与椭圆，验证两条填充分支都生成 UV。
        use std::collections::HashSet;
        // 同一图案同时用于面与椭圆，验证两条填充分支都支持位图。
        let mut document = PlotDocument::new(DemoShapes::empty());
        let pattern = document
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
                ],
            )
            .unwrap();
        let layer = document.layers().default_layer();
        let area = document.add_area(layer, vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
        if let Some(PlotElement::Area(area)) = document.element_mut(area) {
            area.set_fill_style(FillStyle::Image {
                pattern,
                tile: 1.0,
                offset: [0.0, 0.0],
                rotation_deg: 0.0,
            });
        }
        let ellipse = document.add_ellipse(layer, 5.0, 5.0, 30_000.0, 15_000.0);
        if let Some(PlotElement::Ellipse(ellipse)) = document.element_mut(ellipse) {
            ellipse.set_fill_style(FillStyle::Image {
                pattern,
                tile: 1.0,
                offset: [0.0, 0.0],
                rotation_deg: 0.0,
            });
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let uvs: HashSet<[u32; 2]> = geometry
            .fill
            .iter()
            .map(|vertex| vertex.uv.map(f32::to_bits))
            .collect();
        assert!(uvs.len() > 1);
        assert!(geometry.fill.iter().all(|vertex| vertex.params[0] == 5.0));
        assert!(geometry.fill.len() / 3 > 100);
    }

    /// 验证矩形可以用位图图案填充。
    ///
    /// 场景：2×2 图案 + 100 km × 50 km 矩形，检查 UV 多样性、样式编码
    /// 与三角形数量。
    ///
    /// 断言与面积/椭圆测试一致，但矩形走的是自己的 `ring()` 与填充分支，
    /// 因此单独覆盖。
    #[test]
    fn should_fill_a_rectangle_with_a_bitmap_pattern() {
        use std::collections::HashSet;
        // 矩形单独覆盖：它有自己的 ring() 与填充分支，不能只测面。
        let mut document = PlotDocument::new(DemoShapes::empty());
        let pattern = document
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
                ],
            )
            .expect("pattern");
        let layer = document.layers().default_layer();
        let id = document.add_rectangle(layer, 116.0, 39.0, 100_000.0, 50_000.0);
        if let Some(PlotElement::Rectangle(rect)) = document.element_mut(id) {
            rect.set_fill_style(FillStyle::Image {
                pattern,
                tile: 1.0,
                offset: [0.0, 0.0],
                rotation_deg: 0.0,
            });
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let uvs: HashSet<[u32; 2]> = geometry
            .fill
            .iter()
            .map(|vertex| vertex.uv.map(f32::to_bits))
            .collect();
        assert!(uvs.len() > 1);
        assert!(geometry.fill.iter().all(|vertex| vertex.params[0] == 5.0));
        assert!(geometry.fill.len() / 3 > 100);
    }

    /// 验证替换活动图案时 id 不变、修订号递增。
    ///
    /// 场景：添加 1×1 黑色图案，记录修订号；再添加 1×1 白色图案。
    ///
    /// 断言：两次返回的 id 都是 0；第二次的修订号不同于第一次。
    ///
    /// 文档只保留一个图案槽位；修订号用于让 GPU 侧判断纹理是否需要
    /// 重新上传。
    #[test]
    fn replacing_the_active_image_pattern_changes_its_revision() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 先取第一次的修订号，再用同尺寸新图案替换，比较修订号变化。
        let first = document
            .add_image_pattern_rgba(1, 1, vec![0, 0, 0, 255])
            .expect("first pattern");
        let first_revision = document.image_pattern(first).unwrap().revision();
        let second = document
            .add_image_pattern_rgba(1, 1, vec![255, 255, 255, 255])
            .expect("second pattern");
        assert_eq!(first, second);
        assert_ne!(
            document.image_pattern(second).unwrap().revision(),
            first_revision
        );
    }

    /// 验证棋盘填充的着色器参数编码。
    ///
    /// 断言：样式编码为 4，参数为 `[4, 12, 0, 0]`（间距 12 像素）。
    ///
    /// 这是着色器与 CPU 之间的约定，改动编码会破坏渲染。
    #[test]
    fn checker_fill_exposes_shader_parameters() {
        let style = FillStyle::Checker { cell_px: 12.0 };
        // 棋盘样式是纯参数约定，不需要三角化即可断言编码。
        assert_eq!(style.code(), 4.0);
        assert_eq!(style.params(), [4.0, 12.0, 0.0, 0.0]);
    }

    /// 验证线性渐变填充会产生逐顶点插值颜色。
    ///
    /// 场景：给矩形设置红到蓝、0° 的线性渐变，三角化后统计不同颜色数。
    ///
    /// 断言：颜色数大于 1。
    ///
    /// 纯色路径所有顶点同色；渐变路径必须按渐变轴投影插值。
    #[test]
    // 纯色路径所有顶点同色；渐变路径必须产生多于一种颜色。
    fn should_interpolate_a_linear_gradient_fill() {
        // 红到蓝渐变，0° 表示沿水平轴插值。
        use std::collections::HashSet;
        // 红到蓝的水平渐变；颜色数大于 1 即说明逐顶点插值生效。
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_rectangle(layer, 116.0, 39.0, 100_000.0, 50_000.0);
        if let Some(PlotElement::Rectangle(rect)) = document.element_mut(id) {
            rect.set_fill_style(FillStyle::LinearGradient {
                start: [1.0, 0.0, 0.0, 1.0],
                end: [0.0, 0.0, 1.0, 1.0],
                angle_deg: 0.0,
            });
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let colors: HashSet<[u32; 4]> = geometry
            .fill
            .iter()
            .map(|vertex| vertex.color.map(f32::to_bits))
            .collect();
        assert!(
            colors.len() > 1,
            "gradient produced {} colors",
            colors.len()
        );
    }

    /// 验证曲线端点箭头会同时产生填充与线段几何。
    ///
    /// 场景：四点基数样条，设置双向箭头，尺寸 20 km。
    ///
    /// 断言：填充批次非空（箭头三角形），线段批次非空（曲线本体）。
    ///
    /// 箭头是独立三角形，不依赖曲线的描边批次。
    #[test]
    fn should_render_curve_end_arrowheads() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 四点曲线，双向箭头；填充来自箭头三角形，线段来自曲线本体。
        let layer = document.layers().default_layer();
        let id = document.add_curve(
            layer,
            vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5], [119.0, 40.5]],
            CurveKind::Cardinal,
        );
        if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
            curve.set_arrows(LineArrow::Both, 20_000.0);
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());
    }

    /// 验证四种搜索区域都能生成渲染几何，且按业务 id 更新。
    ///
    /// 场景：依次创建多边形、平行带、扇区、聚类圆四种搜索区域，平面
    /// 三角化；随后用同一业务 id 从聚类圆更新为扇区。
    ///
    /// 断言：
    /// * 每个元素种类都是 `SearchArea`；
    /// * 填充与线段批次都非空；
    /// * 平行带的控制点数量为 2；
    /// * 同一业务 id 更新后仍是同一个元素，且内部 `kind` 变成扇区。
    ///
    /// 搜索区域的几何在 `ring()` 中按 `kind` 展开，测试同时覆盖“形状
    /// 变体”和“业务键 upsert”两条路径。
    #[test]
    // 四种搜索区域共用同一套填充/描边出口，但 ring() 的展开方式不同。
    fn should_add_render_search_areas() {
        // 四种搜索区域共用填充/描边出口，但 ring() 展开方式不同。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 四种 kind 依次创建，确保 ring() 的每个分支都被三角化。
        let layer = document.layers().default_layer();
        let kinds = [
            SearchAreaKind::polygon(vec![[116.0, 39.0], [117.0, 39.0], [117.0, 40.0]]),
            SearchAreaKind::parallel(vec![[116.0, 39.0], [117.0, 40.0]], 20_000.0),
            SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
            SearchAreaKind::cluster(116.0, 39.0, 50_000.0),
        ];
        for kind in kinds {
            let id = document.add_search_area(layer, kind);
            assert_eq!(
                document.element(id).unwrap().kind(),
                ElementKind::SearchArea
            );
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let parallel = document.add_search_area(
            layer,
            SearchAreaKind::parallel(vec![[0.0, 0.0], [1.0, 1.0]], 10_000.0),
        );
        assert_eq!(document.element_vertices(parallel).unwrap().len(), 2);
        let first = document.upsert_search_area(
            "search-1",
            layer,
            SearchAreaKind::cluster(0.0, 0.0, 10_000.0),
        );
        let second = document.upsert_search_area(
            "search-1",
            layer,
            SearchAreaKind::sector(1.0, 1.0, 20_000.0, 0.0, 180.0),
        );
        assert_eq!(first, second);
        assert!(matches!(
            document.element(second),
            Some(PlotElement::SearchArea(SearchAreaElement {
                kind: SearchAreaKind::Sector { .. },
                ..
            }))
        ));
    }

    /// 验证开放曲线只产生线段、闭合曲线额外产生填充。
    ///
    /// 场景：同一组四点分别创建 `Cardinal` 开放曲线与 `Closed` 闭合曲线。
    ///
    /// 断言：开放曲线 `lines` 非空且 `fill` 为空；闭合曲线 `fill` 非空。
    ///
    /// 随后用业务 id 从 `Bezier` 更新为 `Closed`，断言仍是同一元素且
    /// `is_closed()` 为真，并检查两条曲线的控制点数量未丢失。
    #[test]
    fn should_add_render_and_edit_curves() {
        // 同一组点分别构造开放与闭合曲线，比较批次差异。
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 同一组点分别构造开放/闭合曲线，比较批次差异。
        let layer = document.layers().default_layer();
        let points = vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5], [119.0, 40.5]];
        let open = document.add_curve(layer, points.clone(), CurveKind::Cardinal);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.lines.is_empty());
        assert!(geometry.fill.is_empty());

        let closed = document.add_curve(layer, points, CurveKind::Closed);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());

        let first = document.upsert_curve(
            "curve-1",
            layer,
            vec![[0.0, 0.0], [1.0, 1.0]],
            CurveKind::Bezier,
        );
        let second = document.upsert_curve(
            "curve-1",
            layer,
            vec![[0.0, 0.0], [1.0, 0.0], [2.0, 1.0]],
            CurveKind::Closed,
        );
        assert_eq!(first, second);
        assert!(matches!(
            document.element(second),
            Some(PlotElement::Curve(curve)) if curve.is_closed()
        ));
        assert_eq!(document.element_vertices(open).unwrap().len(), 4);
        assert_eq!(document.element_vertices(closed).unwrap().len(), 4);
    }

    /// 验证圆弧的创建、渲染与按业务 id 更新。
    ///
    /// 场景：创建半径 100 km、0°–90° 的圆弧并三角化。
    ///
    /// 断言：种类为 `Arc`；线段批次非空；填充批次为空（圆弧只有描边）。
    ///
    /// 随后两次 upsert 同一业务 id，断言 id 不变、位置与半径更新为最新
    /// 一次的值。
    #[test]
    fn should_add_render_and_upsert_an_arc() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 圆弧只有描边，因此断言 lines 非空、fill 为空。
        let layer = document.layers().default_layer();
        let id = document.add_arc(layer, 116.0, 39.0, 100_000.0, 0.0, 90.0);
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Arc);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.lines.is_empty());
        assert!(geometry.fill.is_empty());

        let first = document.upsert_arc("arc-1", layer, 117.0, 40.0, 80_000.0, 30.0, 120.0);
        let second = document.upsert_arc("arc-1", layer, 118.0, 41.0, 60_000.0, 10.0, 80.0);
        assert_eq!(first, second);
        if let Some(PlotElement::Arc(arc)) = document.element(second) {
            assert_eq!(arc.position(), [118.0, 41.0]);
            assert_eq!(arc.radius_m, 60_000.0);
        } else {
            panic!("expected arc");
        }
    }

    /// 验证椭圆的创建、渲染与按业务 id 更新。
    ///
    /// 场景：创建长短轴 100 km/40 km 的椭圆并三角化。
    ///
    /// 断言：种类为 `Ellipse`；填充与描边批次都非空。
    ///
    /// 随后两次 upsert，断言 id 不变、中心与长半轴更新。
    #[test]
    fn should_add_render_and_upsert_an_ellipse() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 椭圆同时有填充与描边，两个批次都应非空。
        let layer = document.layers().default_layer();
        let id = document.add_ellipse(layer, 116.0, 39.0, 100_000.0, 40_000.0);
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Ellipse);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let first = document.upsert_ellipse("ellipse-1", layer, 117.0, 40.0, 80_000.0, 30_000.0);
        let second = document.upsert_ellipse("ellipse-1", layer, 118.0, 41.0, 60_000.0, 20_000.0);
        assert_eq!(first, second);
        if let Some(PlotElement::Ellipse(ellipse)) = document.element(second) {
            assert_eq!(ellipse.position(), [118.0, 41.0]);
            assert_eq!(ellipse.semi_major_m, 60_000.0);
        } else {
            panic!("expected ellipse");
        }
    }

    /// 验证矩形的创建、渲染与按业务 id 更新。
    ///
    /// 场景：创建 100 km × 50 km 矩形并三角化。
    ///
    /// 断言：种类为 `Rectangle`；填充与描边批次都非空。
    ///
    /// 随后两次 upsert，断言 id 不变、中心与宽度更新。
    #[test]
    fn should_add_render_and_upsert_a_rectangle() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 矩形同时有填充与描边；宽高使用米制，避免经纬度比例干扰。
        let layer = document.layers().default_layer();
        let id = document.add_rectangle(layer, 116.0, 39.0, 100_000.0, 50_000.0);
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Rectangle);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let first = document.upsert_rectangle("box-1", layer, 117.0, 40.0, 80_000.0, 40_000.0);
        let second = document.upsert_rectangle("box-1", layer, 118.0, 41.0, 60_000.0, 30_000.0);
        assert_eq!(first, second);
        if let Some(PlotElement::Rectangle(rect)) = document.element(second) {
            assert_eq!(rect.position(), [118.0, 41.0]);
            assert_eq!(rect.width_m, 60_000.0);
        } else {
            panic!("expected rectangle");
        }
    }

    /// 验证折线端点箭头的开关会改变填充几何。
    ///
    /// 场景：同一折线先设置 `End` 箭头，再改为 `Both` 并加宽箭头头部，
    /// 最后关闭箭头。
    ///
    /// 断言：
    /// * 有箭头时填充批次非空、线段批次非空；
    /// * `Both` 的填充三角形数多于 `End`；
    /// * 关闭后填充批次为空（只剩线段）。
    ///
    /// 箭头三角形走填充批次，因此可以直接用填充数量判断头部个数。
    #[test]
    fn should_render_line_end_arrowheads() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 先 End 再 Both，比较填充三角形数量即可判断箭头个数。
        let layer = document.layers().default_layer();
        let id = document.add_line(layer, vec![[116.0, 39.0], [118.0, 40.0]]);
        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::End, 20_000.0);
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::Both, 20_000.0);
            line.set_arrow_head_width_m(30_000.0);
        }
        let both = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(both.fill.len() > geometry.fill.len());

        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::None, 0.0);
        }
        let none = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(none.fill.is_empty());
    }

    /// 验证箭头默认头部与自定义头部的区别。
    ///
    /// 场景：`add_arrow_with_head` 创建双向箭头，`add_arrow` 创建默认箭头。
    ///
    /// 断言：前者 `head == Both`，后者 `head == End`（默认只有终点箭头）。
    #[test]
    fn should_add_a_double_headed_arrow() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 两个构造入口的默认头部不同：with_head 用传入值，add_arrow 用 End。
        let layer = document.layers().default_layer();
        let id = document.add_arrow_with_head(
            layer,
            vec![[116.0, 39.0], [118.0, 40.0]],
            20_000.0,
            ArrowHead::Both,
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element(id) {
            assert_eq!(arrow.head, ArrowHead::Both);
        } else {
            panic!("expected arrow");
        }
        let single = document.add_arrow(layer, vec![[116.0, 39.0], [118.0, 40.0]], 20_000.0);
        if let Some(PlotElement::Arrow(arrow)) = document.element(single) {
            assert_eq!(arrow.head, ArrowHead::End);
        }
    }

    /// 验证箭头的渲染与事务内顶点编辑。
    ///
    /// 场景：三点箭头在球面模式三角化，确认填充与线段都非空；随后清空
    /// 历史，在事务内移动中间顶点并提交。
    ///
    /// 断言：提交后顶点为新坐标；撤销后恢复旧坐标。
    ///
    /// 箭头是多边形轮廓 + 顶点箭头，因此两种批次都应出现。
    #[test]
    fn should_add_render_and_edit_an_arrow() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 箭头是多边形轮廓 + 顶点箭头，因此 fill 与 lines 都应出现。
        let layer = document.layers().default_layer();
        let id = document.add_arrow(
            layer,
            vec![[116.0, 39.0], [117.0, 39.5], [118.0, 40.0]],
            20_000.0,
        );
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Arrow);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Globe, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let vertices = document.element_vertices(id).expect("arrow vertices");
        assert_eq!(vertices.len(), 3);
        document.clear_element_history();
        assert_eq!(document.begin_element_edit([id]), 1);
        document
            .move_element_vertex(id, 1, [117.5, 39.7])
            .expect("move vertex");
        assert!(document.commit_element_edit());
        assert_eq!(document.element_vertices(id).unwrap()[1], [117.5, 39.7]);
        assert!(document.undo_element_edit());
        assert_eq!(document.element_vertices(id).unwrap()[1], vertices[1]);
    }

    /// 验证箭头可以按业务 id 更新几何。
    ///
    /// 场景：同一业务 id 连续 upsert 两次，第二次完全替换控制点与线宽。
    ///
    /// 断言：两次返回同一 id；顶点列表等于第二次传入的值（旧几何没有
    /// 残留）。
    #[test]
    fn should_upsert_an_arrow_by_business_id() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 第二次 upsert 完全替换控制点，断言旧几何没有残留。
        let layer = document.layers().default_layer();
        let first = document.upsert_arrow(
            "axis-1",
            layer,
            vec![[116.0, 39.0], [117.0, 40.0]],
            10_000.0,
        );
        let second = document.upsert_arrow(
            "axis-1",
            layer,
            vec![[118.0, 40.0], [119.0, 41.0]],
            30_000.0,
        );
        assert_eq!(first, second);
        assert_eq!(
            document.element_vertices(second).unwrap(),
            vec![[118.0, 40.0], [119.0, 41.0]]
        );
    }

    /// 验证同层内 `order` 控制绘制顺序。
    ///
    /// 场景：两个点分别设置 order = 10 与 -10。
    ///
    /// 断言：绘制列表为 `[second, first]`（-10 在前）；未知 id 返回 false。
    ///
    /// 绘制排序键中 order 位于图层之后、种类相位之前。
    #[test]
    fn should_order_elements_inside_a_layer() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 同层内 order 越小越先画；id 只作为最后一级排序键。
        let layer = document.layers().default_layer();
        let first = document.add_point(layer, 0.0, 0.0, 4.0);
        let second = document.add_point(layer, 1.0, 1.0, 4.0);
        assert!(document.set_element_order(first, 10));
        assert!(document.set_element_order(second, -10));
        assert_eq!(document.draw_list(), vec![second, first]);
        assert!(!document.set_element_order(ElementId(999), 0));
    }

    /// 验证选择集的替换、追加、取反与清空。
    ///
    /// 场景：先 `Replace` 选 a/b，再 `Add` 选 c，再 `Toggle` b 与一个
    /// 不存在的 id。
    ///
    /// 断言：替换只保留本批；追加保留旧选择；取反移除已选项并忽略
    /// 不存在的 id；`clear_element_selection` 清空。
    ///
    /// 选择顺序按元素插入顺序返回，而不是 HashSet 迭代顺序。
    #[test]
    fn should_replace_add_and_toggle_the_element_selection() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 依次验证 Replace/Add/Toggle 与未知 id 的过滤。
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        let c = document.add_point(layer, 2.0, 2.0, 4.0);

        document.select_elements([a, b], SelectionMode::Replace);
        assert_eq!(document.selected_elements(), vec![a, b]);
        document.select_elements([c], SelectionMode::Add);
        assert_eq!(document.selected_elements(), vec![a, b, c]);
        document.select_elements([b, ElementId(999)], SelectionMode::Toggle);
        assert_eq!(document.selected_elements(), vec![a, c]);
        assert!(document.is_element_selected(a));
        document.select_elements([b], SelectionMode::Replace);
        assert_eq!(document.selected_elements(), vec![b]);
        document.clear_element_selection();
        assert!(document.selected_elements().is_empty());
    }

    /// 验证复制元素时内部父子关系被正确重映射。
    ///
    /// 场景：父点 + 子点建立父子关系，整批复制并偏移；再单独复制子点。
    ///
    /// 断言：
    /// * 复制体数量为 2，且复制子元素的父是复制父元素；
    /// * 复制体业务 id 被清空；
    /// * 复制体成为当前选择；
    /// * 单独复制子元素时，因父不在复制集合中，新元素没有父。
    ///
    /// 这条规则防止复制体挂到原文档的父节点上。
    #[test]
    // 父点用业务键创建，子点普通创建；复制整批后检查父链重映射。
    fn should_duplicate_elements_and_copy_the_internal_hierarchy() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 父点使用业务键，子点普通创建；复制整批后检查父链重映射。
        let layer = document.layers().default_layer();
        let parent = document.upsert_point("parent", layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();

        let copies = document.duplicate_elements(&[parent, child], [2.0, 3.0]);
        assert_eq!(copies.len(), 2);
        assert_eq!(document.parent(copies[1]), Some(copies[0]));
        assert_eq!(document.element(copies[0]).unwrap().business_id(), None);
        assert_eq!(document.selected_elements(), copies);
        assert_ne!(copies[0], parent);

        let child_only = document.duplicate_elements(&[child], [0.0, 0.0]);
        assert_eq!(child_only.len(), 1);
        assert_eq!(document.parent(child_only[0]), None);
    }

    /// 验证选中、复制、粘贴的完整链路。
    ///
    /// 场景：选中两个点，`copy_selected` 返回 2，再以偏移量粘贴。
    ///
    /// 断言：粘贴产生 2 个元素；它们成为新选择；两个 id 都能在文档中
    /// 查到。
    #[test]
    fn should_copy_and_paste_the_selection() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 选中两个点后复制，剪贴板应包含两份克隆。
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        document.select_elements([a, b], SelectionMode::Replace);
        assert_eq!(document.copy_selected(), 2);
        let pasted = document.paste_clipboard([5.0, 6.0]);
        assert_eq!(pasted.len(), 2);
        assert_eq!(document.selected_elements(), pasted);
        assert!(document.element(pasted[0]).is_some());
        assert!(document.element(pasted[1]).is_some());
    }

    /// 验证建组、隐藏分组、拆组的可见性与计数。
    ///
    /// 场景：两点建组；隐藏分组并 `touch`；恢复可见后拆组。
    ///
    /// 断言：建组后成员都带该组；隐藏分组时两点都不在绘制列表；拆组
    /// 返回 2，分组定义消失，成员分组列表清空。
    ///
    /// 分组可见性通过图层表级联，因此修改后必须 `touch` 才会重建。
    #[test]
    // 建组后先隐藏分组，再恢复并拆组，覆盖“隐藏”和“删除”两条路径。
    fn should_group_and_ungroup_elements() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 建组后隐藏分组，验证成员从绘制列表消失；拆组恢复。
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        let group = document.group_elements(&[a, b]).expect("group");
        assert_eq!(document.element(a).unwrap().groups(), &[group]);
        assert_eq!(document.element(b).unwrap().groups(), &[group]);

        document.layers_mut().set_group_visible(group, false);
        document.touch();
        assert!(!document.draw_list().contains(&a));
        assert!(!document.draw_list().contains(&b));

        document.layers_mut().set_group_visible(group, true);
        document.touch();
        assert_eq!(document.ungroup_elements(group), 2);
        assert!(document.layers().group(group).is_none());
        assert!(document.element(a).unwrap().groups().is_empty());
    }

    /// 验证同时选中父与子时只删除一次。
    ///
    /// 场景：父点 + 子点建立父子关系，同时选中两者，调用
    /// `delete_selected_elements`。
    ///
    /// 断言：返回 2（不是 3）；父子都不存在；选择清空。
    ///
    /// 删除父会级联子，若不去重会把子计算两次。
    #[test]
    fn should_delete_selected_descendants_once() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 同时选中父子，删除时后代集合去重，计数应为 2。
        let layer = document.layers().default_layer();
        let parent = document.add_point(layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();
        document.select_elements([parent, child], SelectionMode::Replace);
        assert_eq!(document.delete_selected_elements(), 2);
        assert!(document.element(parent).is_none());
        assert!(document.element(child).is_none());
        assert!(document.selected_elements().is_empty());
    }

    /// 验证旧版扇区在极点附近仍能生成合法几何。
    ///
    /// 场景：构造纬度 -89.95°、半径 350 km 的整圆扇区，分别走地理环
    /// 与球面三角化。
    ///
    /// 断言：
    /// * 地理环的纬度都在 `[-90, 90]`；
    /// * 填充与线段批次非空；
    /// * 所有顶点坐标都是有限值（没有 NaN/Inf）。
    ///
    /// 极区是局部东/北坐标系的奇异点，因此球面路径必须直接投影地理环。
    #[test]
    fn should_render_a_legacy_sector_at_the_pole() {
        let mut shapes = DemoShapes::empty();
        // 纬度 -89.95° 接近极点，专门压测局部坐标系的奇异区域。
        shapes.sectors.push(GeoSector {
            lon: 0.0,
            lat: -89.95,
            radius_m: 350_000.0,
            start_deg: 0.0,
            end_deg: 360.0,
            fill: [0.2, 0.9, 0.7, 0.4],
            stroke: [0.4, 1.0, 0.8, 1.0],
            width_px: 2.0,
        });
        let ring = geosector_ring(&shapes.sectors[0]);
        assert!(
            ring.iter()
                .all(|point| point[1] >= -90.0 && point[1] <= 90.0)
        );
        let geometry = PlotGeometry::from_shapes(&shapes, SceneMode::Globe, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());
        assert!(
            geometry
                .fill
                .iter()
                .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        );
    }

    /// 验证父子树的查询、成环拒绝与摘除。
    ///
    /// 场景：root -> child -> grandchild 三层；查询父/子/后代/根；尝试
    /// 让 root 挂到 grandchild 下、挂到自己、挂到不存在的 id；最后摘除
    /// grandchild。
    ///
    /// 断言：查询结果正确；分别返回 `Cycle`、`SelfParent`、`NotFound`；
    /// 摘除后父为 `None`，child 的子列表为空。
    #[test]
    // 三层树：root -> child -> grandchild；同时验证查询与错误分支。
    // 三层链足够覆盖父/子/后代/根查询与成环拒绝。
    fn should_manage_a_bounded_parent_tree() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 三层链足够覆盖父/子/后代/根查询，以及成环与自环错误。
        let layer = document.layers().default_layer();
        let root = document.add_point(layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        let grandchild = document.add_point(layer, 2.0, 2.0, 4.0);

        document.set_parent(child, Some(root)).unwrap();
        document.set_parent(grandchild, Some(child)).unwrap();
        assert_eq!(document.parent(child), Some(root));
        assert_eq!(document.children(root), &[child]);
        assert_eq!(document.descendants(root), vec![child, grandchild]);
        assert_eq!(document.roots(), vec![root]);

        assert_eq!(
            document.set_parent(root, Some(grandchild)),
            Err(HierarchyError::Cycle)
        );
        assert_eq!(
            document.set_parent(root, Some(root)),
            Err(HierarchyError::SelfParent)
        );
        assert_eq!(
            document.set_parent(child, Some(ElementId(999))),
            Err(HierarchyError::NotFound)
        );

        document.set_parent(grandchild, None).unwrap();
        assert_eq!(document.parent(grandchild), None);
        assert_eq!(document.children(child), &[] as &[ElementId]);
    }

    /// 验证层级深度上限。
    ///
    /// 场景：从根开始连续挂接 8 层（达到上限），再尝试挂第 9 层。
    ///
    /// 断言：第 9 层返回 `TooDeep`。
    ///
    /// 上限同时约束“父深度 + 子树深度”，因此不是简单的层数计数。
    #[test]
    // 连续挂 8 层达到上限，第 9 层必须被拒绝。
    fn should_enforce_the_hierarchy_depth_limit() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 连续挂 8 层达到上限，第 9 层必须失败。
        let layer = document.layers().default_layer();
        let mut parent = document.add_point(layer, 0.0, 0.0, 4.0);
        for index in 1..=MAX_HIERARCHY_DEPTH {
            let child = document.add_point(layer, index as f64, 0.0, 4.0);
            document.set_parent(child, Some(parent)).unwrap();
            parent = child;
        }
        let too_deep = document.add_point(layer, 10.0, 0.0, 4.0);
        assert_eq!(
            document.set_parent(too_deep, Some(parent)),
            Err(HierarchyError::TooDeep)
        );
    }

    /// 验证可见性与启用状态会沿父链级联。
    ///
    /// 场景：面积父元素 + 点状子元素；先隐藏父，再禁用父。
    ///
    /// 断言：
    /// * 隐藏父后子元素不可见且不在绘制列表；
    /// * 恢复后可见；
    /// * 禁用父后子元素既不可见也不可用；
    /// * 恢复启用后可用。
    ///
    /// `enabled` 与 `visible` 分别级联，但任一为假都会让元素不绘制。
    #[test]
    // 父用面积、子用点：不同图元也能级联可见性。
    fn should_cascade_visibility_and_enabled_from_ancestors() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 父用面积、子用点：两种不同图元也能级联可见性。
        let layer = document.layers().default_layer();
        let parent = document.add_area(layer, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
        let child = document.add_point(layer, 0.5, 0.5, 4.0);
        document.set_parent(child, Some(parent)).unwrap();

        assert!(document.is_effectively_visible(child));
        document.set_element_visible(parent, false);
        assert!(!document.is_effectively_visible(child));
        assert!(!document.draw_list().contains(&child));
        document.set_element_visible(parent, true);
        assert!(document.is_effectively_visible(child));

        document.set_element_enabled(parent, false);
        assert!(!document.is_effectively_visible(child));
        assert!(!document.is_effectively_enabled(child));
        document.set_element_enabled(parent, true);
        assert!(document.is_effectively_enabled(child));
    }

    /// 验证父元素所在图层隐藏时，子元素即使在不同图层也会被隐藏。
    ///
    /// 场景：父在默认图层、子在 order 更高的图层；隐藏父图层。
    ///
    /// 断言：子元素的 `is_effectively_visible` 变为 false。
    ///
    /// 这说明可见性按元素父子链求与，而不是只看元素自身图层。
    #[test]
    fn should_cascade_parent_layer_visibility_to_other_layers() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 父子位于不同图层，验证可见性按父链而不是按自身图层判断。
        let parent_layer = document.layers().default_layer();
        let child_layer = document.layers_mut().add_layer("child", 10);
        let parent = document.add_point(parent_layer, 0.0, 0.0, 4.0);
        let child = document.add_point(child_layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();
        assert!(document.is_effectively_visible(child));
        document.layers_mut().set_layer_visible(parent_layer, false);
        document.touch();
        assert!(!document.is_effectively_visible(child));
    }

    /// 验证删除父元素会级联删除后代，而 upsert 更新父不会破坏父链。
    ///
    /// 场景：业务键父点 + 普通子点建立父子关系；用同一业务键更新父点；
    /// 再删除父点。
    ///
    /// 断言：
    /// * upsert 返回同一 id，子元素的父仍是该 id；
    /// * 删除父后父子都不存在，父的子列表为空。
    ///
    /// upsert 原地替换元素，因此不会重建层级。
    #[test]
    fn should_cascade_remove_descendants_and_preserve_parent_on_upsert() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // upsert 原地替换父元素，父链应保持不变；删除父时子被级联。
        let layer = document.layers().default_layer();
        let parent = document.upsert_point("parent", layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();

        let updated = document.upsert_point("parent", layer, 2.0, 2.0, 6.0);
        assert_eq!(parent, updated);
        assert_eq!(document.parent(child), Some(parent));

        assert!(document.remove_element(parent));
        assert!(document.element(parent).is_none());
        assert!(document.element(child).is_none());
        assert!(document.children(parent).is_empty());
    }

    /// 验证按业务 id 更新不会分配新元素。
    ///
    /// 场景：同一业务键连续 upsert 两次点。
    ///
    /// 断言：两次 id 相同；元素总数为 1；`element_by_business` 指向该
    /// id；元素坐标与尺寸更新为第二次的值。
    #[test]
    fn should_upsert_without_allocating_again() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 同一业务键更新两次，元素总数仍为 1。
        let layer = document.layers().default_layer();
        let first = document.upsert_point("target-1", layer, 116.4, 39.9, 8.0);
        let second = document.upsert_point("target-1", layer, 117.0, 40.0, 10.0);
        assert_eq!(first, second);
        assert_eq!(document.elements().len(), 1);
        assert_eq!(
            document.element_by_business(&BusinessId::from("target-1")),
            Some(first)
        );
        let element = document.element(first).unwrap();
        match element {
            PlotElement::Point(point) => {
                assert_eq!(point.lon, 117.0);
                assert_eq!(point.lat, 40.0);
                assert_eq!(point.size_px, 10.0);
            }
            other => panic!("expected a point, got {other:?}"),
        }
    }

    /// 验证 upsert 可以在保持元素 id 的同时替换图元种类。
    ///
    /// 场景：先以业务键插入点，再用同一业务键插入线。
    ///
    /// 断言：两次返回同一 id；元素现在是 `Line`。
    ///
    /// 宿主因此可以用稳定 id 表达“目标从点变成轨迹”。
    #[test]
    fn should_replace_element_kind_but_keep_element_id() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 从点更新为线，id 不变但种类改变。
        let layer = document.layers().default_layer();
        let id = document.upsert_point("track-1", layer, 0.0, 0.0, 4.0);
        let same = document.upsert_line("track-1", layer, vec![[0.0, 0.0], [1.0, 1.0]]);
        assert_eq!(id, same);
        assert!(matches!(document.element(id), Some(PlotElement::Line(_))));
    }

    /// 验证按业务 id 删除元素与按图层清空文档。
    ///
    /// 场景：业务键 a 插入点后删除；再插入业务键 b，然后 `clear_layer`。
    ///
    /// 断言：删除后元素与业务映射都不存在；清空图层返回 1，元素消失。
    #[test]
    fn should_remove_by_business_and_clear_layers() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 业务键删除后映射也应消失；clear_layer 只删该层元素。
        let layer = document.layers().default_layer();
        let id = document.upsert_point("a", layer, 1.0, 2.0, 3.0);
        assert!(document.remove_by_business(&BusinessId::from("a")));
        assert!(document.element(id).is_none());
        assert!(
            document
                .element_by_business(&BusinessId::from("a"))
                .is_none()
        );

        let other = document.upsert_point("b", layer, 3.0, 4.0, 5.0);
        assert_eq!(document.clear_layer(layer), 1);
        assert!(document.element(other).is_none());
    }

    /// 验证扇区的创建、整圆判断、几何与 upsert。
    ///
    /// 场景：创建 0°–360° 的整圆扇区并检查包围盒；随后两次 upsert 同一
    /// 业务 id 为普通扇区。
    ///
    /// 断言：
    /// * 种类为 `Sector`，`is_full_circle()` 为真，环点数大于 16；
    /// * 包围盒经度跨越中心；
    /// * upsert 后中心与半径更新，且不再是整圆。
    #[test]
    // 先整圆再 upsert 为普通扇区，验证形态切换与 id 复用。
    fn should_add_and_upsert_a_sector() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 整圆扫描 360°，再 upsert 为普通扇区，验证两种形态切换。
        let layer = document.layers().default_layer();
        let id = document.add_sector(layer, 116.0, 39.0, 120_000.0, 0.0, 360.0);
        let element = document.element(id).unwrap();
        assert_eq!(element.kind(), ElementKind::Sector);
        match element {
            PlotElement::Sector(sector) => {
                assert!(sector.is_full_circle());
                assert!(sector.ring().len() > 16);
                let bounds = sector.bounds().unwrap();
                assert!(bounds[0] < 116.0 && bounds[2] > 116.0);
            }
            other => panic!("expected a sector, got {other:?}"),
        }

        let same = document.upsert_sector("sector-1", layer, 117.0, 40.0, 50_000.0, 30.0, 120.0);
        let again = document.upsert_sector("sector-1", layer, 118.0, 41.0, 60_000.0, 10.0, 80.0);
        assert_eq!(same, again);
        match document.element(same).unwrap() {
            PlotElement::Sector(sector) => {
                assert_eq!(sector.lon, 118.0);
                assert_eq!(sector.radius_m, 60_000.0);
                assert!(!sector.is_full_circle());
            }
            other => panic!("expected a sector, got {other:?}"),
        }
    }

    /// 验证图层混合模式会写入绘制分组。
    ///
    /// 场景：把默认图层设为 `Additive`，添加一个点并三角化。
    ///
    /// 断言：至少有一个分组的 `blend == Additive`。
    ///
    /// 混合模式按图层分段，不能整批统一设置。
    #[test]
    fn should_put_blend_mode_on_draw_group() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 混合模式写入 DrawGroup，供渲染层按组切换管线状态。
        let layer = document.layers().default_layer();
        assert!(
            document
                .layers_mut()
                .set_layer_blend_mode(layer, BlendMode::Additive)
        );
        document.add_point(layer, 116.0, 39.0, 4.0);
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(
            geometry
                .groups
                .iter()
                .any(|group| group.blend == BlendMode::Additive)
        );
    }

    /// 验证图层不透明度设置与脏标记。
    ///
    /// 场景：设置默认图层不透明度 0.25；对不存在的图层再设置一次。
    ///
    /// 断言：第一次返回 true 且读回 0.25；第二次返回 false。
    ///
    /// 值未变化或图层不存在时不应触发重建。
    #[test]
    fn should_set_layer_opacity_and_mark_dirty() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 不透明度只影响图层，不改变元素样式；未知图层返回 false。
        let layer = document.layers().default_layer();
        assert!(document.set_layer_opacity(layer, 0.25));
        assert_eq!(document.layers().layer(layer).unwrap().opacity, 0.25);
        assert!(!document.set_layer_opacity(LayerId(99), 0.5));
    }

    /// 验证 `clear_document` 清空元素与业务映射。
    ///
    /// 场景：插入一个业务键点后调用 `clear_document`。
    ///
    /// 断言：元素列表为空；业务键查不到。
    ///
    /// 图层表本身保留，因此仍可在默认图层上继续编辑。
    #[test]
    fn should_clear_the_whole_document() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        // 清空文档应同时清掉元素与业务映射，但保留图层表。
        let layer = document.layers().default_layer();
        document.upsert_point("a", layer, 1.0, 2.0, 3.0);
        document.clear_document();
        assert!(document.elements().is_empty());
        assert!(
            document
                .element_by_business(&BusinessId::from("a"))
                .is_none()
        );
    }
    use crate::math::geo::EARTH_RADIUS;

    /// 验证演示数据符合规格。
    ///
    /// 场景：构造 [`DemoShapes::demo`] 并检查数量与关键尺寸。
    ///
    /// 断言：
    /// * 点数为 [`DEMO_POINT_COUNT`]，折线/多边形各 1 条且顶点数足够；
    /// * 折线线宽等于 [`DEMO_LINE_WIDTH_PX`]；
    /// * 多边形填充半透明（alpha < 1）；
    /// * 存在一个半径约 200 km 的整圆；
    /// * 存在一个 30°–120° 的扇区。
    ///
    /// 这是截图与验收工具共享的基准数据，改动演示形状会同时影响它们。
    #[test]
    // 演示数据是截图与验收工具的基准，数量/尺寸改动会同时影响它们。
    fn demo_shapes_match_the_spec() {
        let shapes = DemoShapes::demo();
        // 演示数据是验收基准：数量、线宽、半透明填充、圆/扇区参数。
        assert_eq!(shapes.points.len(), DEMO_POINT_COUNT);
        assert_eq!(shapes.polylines.len(), 1);
        assert!(shapes.polylines[0].points.len() >= 8);
        assert_eq!(shapes.polylines[0].width_px, DEMO_LINE_WIDTH_PX);
        assert_eq!(shapes.polygons.len(), 1);
        assert!(shapes.polygons[0].ring.len() >= 3);
        assert!(shapes.polygons[0].fill[3] < 1.0, "fill must be translucent");

        let circle = shapes
            .sectors
            .iter()
            .find(|sector| sector.is_full_circle())
            .expect("demo circle");
        assert!((circle.radius_m - 200_000.0).abs() < 1.0);

        let sector = shapes
            .sectors
            .iter()
            .find(|sector| !sector.is_full_circle())
            .expect("demo sector");
        assert_eq!(sector.start_deg, 30.0);
        assert_eq!(sector.end_deg, 120.0);
    }

    /// 验证两种模式下所有演示点都进入点批次。
    ///
    /// 场景：分别用平面与球面模式三角化演示数据。
    ///
    /// 断言：点实例数等于 [`DEMO_POINT_COUNT`]；每个点直径 ≥ 4 像素；
    /// 每个点 alpha > 0。
    ///
    /// 点批次不做视锥剔除，因此数量必须与输入严格一致。
    #[test]
    fn point_markers_all_come_through() {
        for mode in [SceneMode::Plane, SceneMode::Globe] {
            // 两种模式都跑一遍，确保点投影没有分支遗漏。
            let geometry = PlotGeometry::demo(mode, Ellipsoid::WGS84);
            assert_eq!(geometry.points.len(), DEMO_POINT_COUNT);
            assert!(geometry.points.iter().all(|point| point.center[3] >= 4.0));
            assert!(geometry.points.iter().all(|point| point.color[3] > 0.0));
        }
    }

    /// 验证跨对经线时选择“近路”经度。
    ///
    /// 场景：对四组输入调用 [`nearest_lon`]：普通情况、179/-179 两个
    /// 方向、以及 -170/175。
    ///
    /// 断言：结果分别是 10、181、-181、190；后三者刻意超出 ±180°，
    /// 以保持与参考点连续。
    #[test]
    // 179/-179 两个方向都返回超出 ±180° 的连续值，这是预期行为。
    fn nearest_lon_chooses_the_short_way_across_the_seam() {
        assert_eq!(nearest_lon(10.0, 5.0), 10.0);
        // 四组输入覆盖普通、两个方向的接缝、以及更远的跨接缝。
        assert_eq!(nearest_lon(-179.0, 179.0), 181.0);
        assert_eq!(nearest_lon(179.0, -179.0), -181.0);
        assert_eq!(nearest_lon(-170.0, 175.0), 190.0);
    }

    /// 验证环中心在跨对经线时落在接缝上。
    ///
    /// 场景：环 `[179, -179, -178]`，纬度 10 附近。
    ///
    /// 断言：
    /// * 经度中心约为 -179.333°（圆周均值归一化后的结果）；
    /// * 纬度中心为 10.0；
    /// * 以该中心展开后，环的经度跨度是 2° 而不是 358°。
    ///
    /// 若直接算术平均，经度会错误地落在 0° 附近。
    #[test]
    // 圆周均值 179/181/182 归一化后落在 -179.333°，而不是 0°。
    fn ring_center_lands_on_the_antimeridian() {
        let ring = [[179.0, 10.0], [-179.0, 10.6], [-178.0, 9.4]];
        // 环故意跨 180°：179、-179、-178，圆心应落在接缝西侧。
        let center = ring_center(&ring);
        // 圆周均值 179/181/182 归一化后落在西侧，即 -179.333°。
        assert!(
            (center[0] - -179.333_333_333).abs() < 1.0e-6,
            "centre lon {}",
            center[0]
        );
        assert!(
            (center[1] - 10.0).abs() < 1.0e-9,
            "centre lat {}",
            center[1]
        );
        // 以该中心展开后环只跨 2°，而不是 358°。
        let span = nearest_lon(-179.0, center[0]) - nearest_lon(179.0, center[0]);
        assert!((span - 2.0).abs() < 1.0e-9, "ring spans {span}°");
    }

    /// 验证跨对经线的折线走 2° 短路径而不是绕地球一圈。
    ///
    /// 场景：两点折线 `[179,10] -> [-179,10]`，平面模式三角化。
    ///
    /// 断言：只生成 1 条线段；线段的 x 跨度约等于 2° 对应的米数（容差
    /// 1 km）。
    ///
    /// 该测试防止局部坐标未展开经度，导致线段横穿整个世界。
    #[test]
    // 若经度未展开，线段会横穿整个世界；这里用 2° 对应的米数做断言。
    fn polyline_across_the_antimeridian_takes_the_seam() {
        let shapes = DemoShapes {
            // 两点折线跨接缝；若经度未展开，线段会横穿整个世界。
            points: Vec::new(),
            polylines: vec![GeoPolyline {
                points: vec![[179.0, 10.0], [-179.0, 10.0]],
                width_px: 2.0,
                color: [1.0, 1.0, 1.0, 1.0],
            }],
            polygons: Vec::new(),
            sectors: Vec::new(),
        };
        let geometry = PlotGeometry::from_shapes(&shapes, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(geometry.lines.len(), 1, "one two-point segment");
        let line = &geometry.lines[0];
        let dx = (line.b[0] - line.a[0]).abs() as f64;
        let expected = 2.0_f64.to_radians() * EARTH_RADIUS;
        assert!(
            (dx - expected).abs() < 1_000.0,
            "segment spans {dx:.0} m, expected the 2° seam crossing ({expected:.0} m)"
        );
    }

    /// 验证平面模式的 x 包围盒覆盖所有批次。
    ///
    /// 场景：同一条跨对经线折线，三角化后取 `x_bounds`。
    ///
    /// 断言：min < max；跨度小于 4° 对应的米数，说明包围盒仍停留在
    /// 接缝附近。
    ///
    /// 包围盒用于世界副本裁剪，若它错误地覆盖整圈会多画无用的副本。
    #[test]
    fn plane_bounds_cover_every_layer() {
        let shapes = DemoShapes {
            // 与接缝测试共用数据，检查 x_bounds 没有错误地覆盖整圈。
            points: Vec::new(),
            polylines: vec![GeoPolyline {
                points: vec![[179.0, 10.0], [-179.0, 10.0]],
                width_px: 2.0,
                color: [1.0, 1.0, 1.0, 1.0],
            }],
            polygons: Vec::new(),
            sectors: Vec::new(),
        };
        let geometry = PlotGeometry::from_shapes(&shapes, SceneMode::Plane, Ellipsoid::WGS84);
        let bounds = geometry.x_bounds();
        assert!(bounds[0] < bounds[1], "bounds {bounds:?} should be a range");
        assert!(
            (bounds[1] - bounds[0]) < 4.0_f64.to_radians() * EARTH_RADIUS,
            "bounds {bounds:?} should stay near the seam"
        );
    }

    /// 验证视口离开标绘区域时不再绘制世界副本。
    ///
    /// 场景：把平面相机中心移到 -70.6677°，然后再移回 120°。
    ///
    /// 断言：第一次 `world_copies_in_view` 为空；第二次恰好一个偏移且
    /// 为 0.0。
    ///
    /// 这是回归测试：旧实现把副本数夹到 1，导致平移后仍用过期 uniform
    /// 在屏幕边缘画出演示形状。
    #[test]
    // 回归测试：视口离开标绘后必须返回空副本列表，不能继续画。
    // 相机中心被 clamp 到 ±180°，因此这里先 clamp 再判断副本。
    fn no_world_copy_is_drawn_when_the_view_leaves_the_plot() {
        // 回归背景：旧实现把副本数夹到 1，平移离开后仍用过期 uniform
        // 在屏幕边缘画出演示形状。
        // 回归：视口离开标绘后必须返回空副本列表，不能继续绘制。
        // 相机先移到地球另一侧，再移回标绘经度，分别断言空/单副本。
        let anchor = lonlat_to_plane(DEMO_CENTER_LON, DEMO_CENTER_LAT);
        let bounds = PlotGeometry::demo(SceneMode::Plane, Ellipsoid::WGS84).x_bounds();
        let mut camera = PlaneCamera::default();
        camera.height = 12_394_150.0;
        camera.center_lon = -70.6677;
        camera.center_lat = 20.0;
        camera.clamp_center();
        assert!(
            world_copies_in_view(anchor, bounds, &camera, 16.0 / 9.0).is_empty(),
            "the plot is on the far side of the world"
        );

        // 标绘自身经度仍应恰好产生一个副本。
        camera.center_lon = 120.0;
        let offsets = world_copies_in_view(anchor, bounds, &camera, 16.0 / 9.0);
        assert_eq!(offsets.len(), 1);
        assert_eq!(offsets[0], 0.0);
    }

    /// 验证平面几何严格共面且锚定在演示中心附近。
    ///
    /// 场景：平面模式三角化演示数据。
    ///
    /// 断言：
    /// * 填充顶点数是 3 的倍数；
    /// * 所有填充/点顶点的 `z == 0`；
    /// * 点顶点的 x/y 都在四分之一地球半径以内。
    ///
    /// 平面瓦片与标绘共面，深度分离完全依赖裁剪空间偏置。
    #[test]
    fn plane_geometry_is_coplanar() {
        let geometry = PlotGeometry::demo(SceneMode::Plane, Ellipsoid::WGS84);
        // 平面几何必须严格 z=0，且点都在演示中心附近。
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());
        assert_eq!(geometry.fill.len() % 3, 0);
        assert!(geometry.fill.iter().all(|vertex| vertex.position[2] == 0.0));
        assert!(geometry.points.iter().all(|point| point.center[2] == 0.0));
        // 平面几何锚定在演示中心，因此不会离原点太远。
        let limit = EARTH_RADIUS * 0.25;
        assert!(
            geometry
                .points
                .iter()
                .all(|point| point.center[0].abs() < limit as f32
                    && point.center[1].abs() < limit as f32)
        );
    }

    /// 验证球面几何贴合椭球且不会塌缩到地心。
    ///
    /// 场景：球面模式三角化演示数据，计算每个顶点到地心的距离。
    ///
    /// 断言：所有半径落在 `[最小半径-1, 最大半径+LIFT_POINT_M+1]` 内；
    /// 且填充顶点半径大于 6,000 km。
    ///
    /// 后者用于发现投影退化或局部坐标系方向错误导致的“陷地球”问题。
    // 计算每个顶点到地心的距离，检查抬升量上下界。
    #[test]
    // 半径上下界同时覆盖填充、线段与点三个批次。
    fn globe_geometry_hugs_the_ellipsoid() {
        let ellipsoid = Ellipsoid::WGS84;
        // 半径上下界覆盖填充、线段与点三个批次的抬升量。
        let geometry = PlotGeometry::demo(SceneMode::Globe, ellipsoid);
        let radius = |position: [f32; 3]| {
            ((position[0] * position[0] + position[1] * position[1] + position[2] * position[2])
                as f64)
                .sqrt()
        };
        let low = ellipsoid.min_radius() - 1.0;
        let high = ellipsoid.max_radius() + LIFT_POINT_M + 1.0;
        for vertex in &geometry.fill {
            let r = radius(vertex.position);
            assert!(r > low && r < high, "fill radius {r}");
        }
        for line in &geometry.lines {
            for position in [line.a, line.b] {
                let r = radius([position[0], position[1], position[2]]);
                assert!(r > low && r < high, "line radius {r}");
            }
        }
        for point in &geometry.points {
            let r = radius([point.center[0], point.center[1], point.center[2]]);
            assert!(r > low && r < high, "point radius {r}");
        }
        // 任何顶点都不允许塌缩到地心（投影或局部坐标系退化的信号）。
        assert!(
            geometry
                .fill
                .iter()
                .all(|vertex| radius(vertex.position) > 6.0e6)
        );
    }

    /// 验证球面米制偏移保持到圆心的测地距离。
    ///
    /// 场景：以演示中心为圆心，在 200 km 半径上取 6 个方位角，投影后
    /// 计算与圆心的球面夹角距离。
    ///
    /// 断言：每个采样点的距离与 200 km 误差小于 3 km。
    ///
    /// 误差来自局部曲率近似；3 km 的容差足以发现单位/半径错误，又不会
    /// 因椭球近似而误报。
    #[test]
    fn globe_metric_offsets_keep_their_radius() {
        let projector = Projector::new(SceneMode::Globe, Ellipsoid::WGS84);
        // 以圆心为原点，取 6 个方位角，比较测地距离与 200 km。
        let center = [DEMO_CENTER_LON, DEMO_CENTER_LAT];
        let origin = projector.project(center[0], center[1], 0.0, 0.0, 0.0);
        let origin = [origin[0] as f64, origin[1] as f64, origin[2] as f64];
        let origin_unit = unit(origin);
        for angle in [0.0f64, 30.0, 75.0, 120.0, 200.0, 330.0] {
            let radians: f64 = angle.to_radians();
            let sample = projector.project(
                center[0],
                center[1],
                DEMO_CIRCLE_RADIUS_M * radians.cos(),
                DEMO_CIRCLE_RADIUS_M * radians.sin(),
                0.0,
            );
            let sample = [sample[0] as f64, sample[1] as f64, sample[2] as f64];
            let dot = origin_unit
                .iter()
                .zip(unit(sample).iter())
                .map(|(a, b)| a * b)
                .sum::<f64>()
                .clamp(-1.0, 1.0);
            let distance = dot.acos() * 6_371_000.0;
            let error = (distance - DEMO_CIRCLE_RADIUS_M).abs();
            assert!(
                error < 3_000.0,
                "angle {angle}: {distance} m ({error} m off)"
            );
        }
    }

    /// 验证圆弧采样停留在扫描范围内且整圆不重复终点。
    ///
    /// 场景：`arc_offsets(250 km, 30°, 120°, 18)` 与整圆采样。
    ///
    /// 断言：
    /// * 非整圆返回 19 个点（18 段 + 终点）；
    /// * 每个点的方位角都在 `[-60, 120]`（允许浮点误差）；
    /// * 整圆返回 [`CIRCLE_SEGMENTS`] 个点（省略重复终点）。
    ///
    /// 若扫描角方向错误，扇区会绕到另一侧。
    #[test]
    fn sector_arc_stays_inside_the_sweep() {
        // 90° 扇区不能绕到圆的另一侧。
        // 18 段非整圆应返回 19 点；整圆应返回 CIRCLE_SEGMENTS 点。
        let ring = arc_offsets(250_000.0, 30.0, 120.0, 18);
        assert_eq!(ring.len(), 19);
        for [east, north] in ring {
            let angle = north.atan2(east).to_degrees();
            assert!((-60.0..=120.0).contains(&angle), "angle {angle}");
        }
        // 整圆省略重复的终点。
        let full = arc_offsets(200_000.0, 0.0, 360.0, CIRCLE_SEGMENTS);
        assert_eq!(full.len(), CIRCLE_SEGMENTS);
    }

    /// 验证球面填充至少在多个深度上细分。
    ///
    /// 场景：演示数据球面三角化。
    ///
    /// 断言：填充三角形数大于 150。
    ///
    /// 球面扇区使用单个地理环扇形，因此三角形数低于平面路径的同心环
    /// 细分；150 是区分“有细分”与“退化”的下界。
    #[test]
    fn fills_are_tessellated_at_several_depths() {
        let sources = DemoShapes::demo();
        // 球面扇区用单个地理环扇形，三角形数低于平面同心环路径。
        let geometry = PlotGeometry::from_shapes(&sources, SceneMode::Globe, Ellipsoid::WGS84);
        // 多边形扇 + 圆盘 + 扇区；球面扇区只用一层地理环扇形，因此三角形
        // 数低于平面路径的同心环细分。
        assert!(
            geometry.fill.len() / 3 > 150,
            "{} triangles",
            geometry.fill.len() / 3
        );
    }

    /// 验证 2D 深度偏置始终落在设计边界内。
    ///
    /// 场景：默认平面相机；以及 20 km、500 km、9,000 km 三个视高。
    ///
    /// 断言：
    /// * 默认偏置在 `[PLANE_BIAS_MIN, PLANE_BIAS_MAX + 2*STEP]` 内且三层
    ///   递增；
    /// * 三个视高下换算出的“假想米数”都小于图标高度的一半。
    ///
    /// 偏置必须随视高缩小，否则近距离会顶掉图标叠加层；远距离又必须
    /// 足够大，才能压过浮点舍入。
    #[test]
    // 近距离偏置必须缩小，否则会吞掉图标叠加层。
    fn plane_depth_bias_respects_its_bounds() {
        let plane = PlaneCamera::default();
        // 默认相机 + 三个典型视高，验证偏置边界与随高度收缩。
        let bias = plane_depth_bias(plane.height, plane.near);
        assert!(bias[0] >= PLANE_BIAS_MIN && bias[2] <= PLANE_BIAS_MAX + 2.0 * PLANE_BIAS_STEP);
        assert!(bias[0] < bias[1] && bias[1] < bias[2]);
        // 最近缩放下偏置必须随“假想地面距离”一起缩小，否则会吞掉图标
        // 叠加层。约 10,000 km 视高以上，f32 深度步长本身就是数百公里
        // 地面距离，深度缓冲无法再区分平面与叠加层，因此边界只在常规
        // 视高范围内有意义。
        for height in [20_000.0, 500_000.0, 9_000_000.0] {
            let bias = plane_depth_bias(height, 500.0);
            let fake_metres = bias[0] as f64 * height * height / 500.0;
            assert!(fake_metres < 0.9 * demo_altitude(height as f32) as f64);
        }
    }

    /// 返回文档的展平 id 序列，即 CLI 序号选择使用的空间。
    ///
    /// 逐个调用 `id_by_ordinal`，因此结果同时验证序号与 id 的互逆性。
    fn ordinals(document: &PlotDocument) -> Vec<ShapeId> {
        (0..document.len())
            .map(|ordinal| document.id_by_ordinal(ordinal).expect("ordinal must exist"))
            .collect()
    }

    /// 断言 id 对应的是扇区，并返回其数据副本。
    ///
    /// 测试辅助函数；类型不符时直接 panic，避免错误类型被静默接受。
    fn sector_of(document: &PlotDocument, id: ShapeId) -> GeoSector {
        match document.data(id).expect("shape data") {
            ShapeData::Sector(sector) => sector,
            other => panic!("expected a sector, got {:?}", other.kind()),
        }
    }

    /// 断言 id 对应的是点，并返回其数据副本。
    ///
    /// 测试辅助函数；类型不符时直接 panic。
    fn point_of(document: &PlotDocument, id: ShapeId) -> GeoPoint {
        match document.data(id).expect("shape data") {
            ShapeData::Point(point) => point,
            other => panic!("expected a point, got {:?}", other.kind()),
        }
    }

    /// 验证文档 id 唯一、按类型有序，且序号与类型边界一致。
    ///
    /// 场景：构造演示文档，取出全部展平 id。
    ///
    /// 断言：
    /// * 排序去重后数量不变（唯一）；
    /// * 第 0 个是点，第 200 个是折线 0，201 是多边形 0，202 是扇区 0；
    /// * `ordinal_of(ids[3]) == 3`；越界序号返回 `None`；
    /// * 计数为 `[200, 1, 1, 2]`。
    ///
    /// id 按点、折线、多边形、扇区的顺序分配，跨类型不会回退。
    #[test]
    // id 顺序固定为点、折线、多边形、扇区；序号空间是它们的拼接。
    // 展平 id 序列按点、折线、多边形、扇区拼接。
    fn document_ids_are_unique_and_ordered_by_layer() {
        let document = PlotDocument::demo();
        // 演示文档共 204 个形状：200 点 + 线 + 面 + 2 扇区。
        assert_eq!(document.len(), DEMO_POINT_COUNT + 4);
        let ids = ordinals(&document);
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "ids must be unique");
        // 点、线、多边形、圆、扇区：序号严格按类型顺序排列。
        // 序号按点、折线、多边形、扇区拼接，与 CLI 选择空间一致。
        assert_eq!(document.locate(ids[0]).unwrap().kind, ShapeKind::Point);
        assert_eq!(
            document.locate(ids[DEMO_POINT_COUNT]).unwrap(),
            ShapeRef::new(ShapeKind::Polyline, 0)
        );
        assert_eq!(
            document.locate(ids[DEMO_POINT_COUNT + 1]).unwrap(),
            ShapeRef::new(ShapeKind::Polygon, 0)
        );
        assert_eq!(
            document.locate(ids[DEMO_POINT_COUNT + 2]).unwrap(),
            ShapeRef::new(ShapeKind::Sector, 0)
        );
        assert_eq!(document.ordinal_of(ids[3]), Some(3));
        assert_eq!(document.id_by_ordinal(ids.len()), None);
        assert_eq!(document.counts(), [DEMO_POINT_COUNT, 1, 1, 2]);
    }

    /// 验证删除一个形状不会改变其他形状的 id。
    ///
    /// 场景：删除第 4 个点，比较删除前后的展平 id 序列。
    ///
    /// 断言：长度减一；被删 id 查不到；选择被清空；剩余序列正好是原
    /// 序列去掉被删 id。
    ///
    /// 这是稳定 id 的核心保证：删除不会让后续形状“继承”旧 id。
    #[test]
    fn deleting_a_shape_keeps_the_other_ids() {
        let mut document = PlotDocument::demo();
        // 记录删除前的展平 id 序列，删除后逐项比较。
        let before = ordinals(&document);
        let victim = document.id_by_ordinal(3).expect("fourth point");
        document.select(Some(victim));
        assert_eq!(document.delete_selected(), Some(victim));
        assert_eq!(document.len(), before.len() - 1);
        assert!(document.data(victim).is_none());
        assert_eq!(document.selected(), None);
        let expected: Vec<ShapeId> = before.into_iter().filter(|id| *id != victim).collect();
        assert_eq!(ordinals(&document), expected);
    }

    /// 验证删除后撤销能完整恢复多边形。
    ///
    /// 场景：删除演示多边形，检查撤销栈深度为 1，再撤销。
    ///
    /// 断言：
    /// * 撤销后多边形数量、环和填充色都恢复；
    /// * 选择也恢复到删除前；
    /// * 序号回到原位置；
    /// * 再次撤销返回 false（栈已空），总数为 204。
    ///
    /// 撤销单元是整文档快照，因此选择也在恢复范围内。
    #[test]
    fn delete_then_undo_restores_the_polygon() {
        let mut document = PlotDocument::demo();
        // 删除演示多边形，撤销后应恢复环、填充、选择与序号。
        let polygon = document
            .id_by_ordinal(DEMO_POINT_COUNT + 1)
            .expect("the demo polygon");
        let original = document.shapes().polygons[0].clone();
        document.select(Some(polygon));
        assert!(document.delete_selected().is_some());
        assert!(document.shapes().polygons.is_empty());
        assert!(document.selected().is_none());
        assert_eq!(document.undo_depth(), 1);

        assert!(document.undo());
        assert_eq!(document.shapes().polygons.len(), 1);
        assert_eq!(document.shapes().polygons[0].ring, original.ring);
        assert_eq!(document.shapes().polygons[0].fill, original.fill);
        // 撤销恢复的是整文档状态，包括选择。
        assert_eq!(document.selected(), Some(polygon));
        assert_eq!(document.ordinal_of(polygon), Some(DEMO_POINT_COUNT + 1));
        // 栈已空，再次撤销必须失败。
        assert!(!document.undo());
        assert_eq!(document.len(), DEMO_POINT_COUNT + 4);
    }

    /// 验证拖拽扇区只移动圆心，且整个手势只产生一步撤销。
    ///
    /// 场景：选中扇区，`begin_drag` 后连续两次 `drag_to`（第二次覆盖
    /// 第一次的增量），再 `end_drag`。
    ///
    /// 断言：
    /// * 最终圆心等于原点加第二次增量，而不是两次增量之和；
    /// * 半径与扫描角不变；
    /// * 撤销栈深度为 1，编辑计数为 1；
    /// * 撤销后圆心回到原点。
    ///
    /// 拖拽增量是相对按下位置的绝对值，因此可重复应用而不会漂移。
    #[test]
    // 第二次 drag_to 覆盖第一次的增量，而不是在第一次结果上累加。
    // 扇区拖拽只改圆心，半径与扫描角保持不变。
    fn drag_moves_the_sector_centre_and_is_one_undo_step() {
        let mut document = PlotDocument::demo();
        // 扇区拖拽只改圆心；半径与扫描角必须保持不变。
        let id = document
            .id_by_ordinal(DEMO_POINT_COUNT + 3)
            .expect("the demo sector");
        let origin = sector_of(&document, id);
        document.select(Some(id));
        assert!(document.begin_drag(id, [origin.lon, origin.lat]));
        assert!(document.drag_to([0.5, -0.25]));
        // 第二次移动覆盖增量，而不是在第一次结果上累加。
        assert!(document.drag_to([1.0, -0.5]));
        let moved = sector_of(&document, id);
        assert!((moved.lon - (origin.lon + 1.0)).abs() < 1.0e-12);
        assert!((moved.lat - (origin.lat - 0.5)).abs() < 1.0e-12);
        // 半径与扫描角不变：只有圆心移动。
        assert_eq!(moved.radius_m, origin.radius_m);
        assert_eq!(moved.start_deg, origin.start_deg);
        assert_eq!(document.end_drag(), Some(id));
        assert_eq!(document.undo_depth(), 1);
        assert_eq!(document.edits(), 1);

        assert!(document.undo());
        let restored = sector_of(&document, id);
        assert_eq!(restored.lon, origin.lon);
        assert_eq!(restored.lat, origin.lat);
    }

    /// 验证没有移动的点击不会产生撤销步骤。
    ///
    /// 场景：选中第一个点，`begin_drag` 后立即 `end_drag`。
    ///
    /// 断言：`end_drag` 返回 `None`；撤销栈为空；编辑计数为 0；
    /// `undo()` 返回 false。
    ///
    /// 拖拽开始时会保存预快照，但只有 `moved` 为真才真正入栈。
    #[test]
    fn a_click_without_movement_is_not_an_undo_step() {
        let mut document = PlotDocument::demo();
        // 单击不移动：拖拽状态保存了快照，但 moved=false 时不入栈。
        let id = document.id_by_ordinal(0).expect("first point");
        document.select(Some(id));
        assert!(document.begin_drag(id, [0.0, 0.0]));
        assert_eq!(document.end_drag(), None);
        assert_eq!(document.undo_depth(), 0);
        assert_eq!(document.edits(), 0);
        assert!(!document.undo());
    }

    /// 验证拖拽会平移路径的每个顶点，并按顺序记录两次撤销。
    ///
    /// 场景：分别平移折线与多边形，比较每个顶点的前后坐标。
    ///
    /// 断言：折线所有点都加上 `[0.4, 0.6]`；多边形所有点都加上
    /// `[-0.3, 0.2]`；撤销栈深度为 2；撤销一次后多边形恢复原状。
    ///
    /// 顶点使用容差比较，避免浮点归一化带来的末位差异。
    #[test]
    // 折线与多边形逐顶点比较，使用 1e-12 容差。
    fn drag_moves_every_path_coordinate() {
        let mut document = PlotDocument::demo();
        // 折线与多边形逐顶点比较，验证“平移所有坐标”。
        let polyline = document.id_by_ordinal(DEMO_POINT_COUNT).expect("polyline");
        let polygon = document
            .id_by_ordinal(DEMO_POINT_COUNT + 1)
            .expect("polygon");
        let line_before = document.shapes().polylines[0].points.clone();
        let ring_before = document.shapes().polygons[0].ring.clone();
        assert!(document.translate_shape(polyline, [0.4, 0.6]));
        assert!(document.translate_shape(polygon, [-0.3, 0.2]));

        for (before, after) in line_before
            .iter()
            .zip(&document.shapes().polylines[0].points)
        {
            assert!((after[0] - (before[0] + 0.4)).abs() < 1.0e-12);
            assert!((after[1] - (before[1] + 0.6)).abs() < 1.0e-12);
        }
        for (before, after) in ring_before.iter().zip(&document.shapes().polygons[0].ring) {
            assert!((after[0] - (before[0] - 0.3)).abs() < 1.0e-12);
            assert!((after[1] - (before[1] + 0.2)).abs() < 1.0e-12);
        }
        // 两次编辑都按顺序在撤销栈中。
        assert_eq!(document.undo_depth(), 2);
        assert!(document.undo());
        assert_eq!(document.shapes().polygons[0].ring, ring_before);
    }

    /// 验证拖拽后经度仍落在合法范围，并正确环绕。
    ///
    /// 场景：单点经度 179°，向东平移 3°。
    ///
    /// 断言：结果经度在 `(-180, 180)` 内，且等于 -178°；纬度保持 10°。
    ///
    /// 经度在写入时归一化，因此 179 + 3 不会留下 182°。
    #[test]
    fn dragged_shapes_stay_inside_the_valid_longitude_range() {
        let mut shapes = DemoShapes::empty();
        // 经度 179° 向东 3°，归一化后应为 -178°。
        shapes.points.push(GeoPoint {
            lon: 179.0,
            lat: 10.0,
            size_px: 5.0,
            color: [1.0; 4],
        });
        let mut document = PlotDocument::new(shapes);
        let id = document.id_by_ordinal(0).expect("one point");
        assert!(document.translate_shape(id, [3.0, 0.0]));
        let moved = point_of(&document, id);
        assert!(
            (-180.0..180.0).contains(&moved.lon),
            "wrapped longitude {}",
            moved.lon
        );
        assert!((moved.lon + 178.0).abs() < 1.0e-12, "lon {}", moved.lon);
        assert!((moved.lat - 10.0).abs() < 1.0e-12);
    }

    /// 验证 `None` 与未知 id 都会清空形状选择。
    ///
    /// 场景：选中多边形；重复选中同一 id；传 `None`；再传一个不存在的
    /// id。
    ///
    /// 断言：
    /// * 重复选中返回 false（选择未变化）；
    /// * `None` 清空选择并返回 true；
    /// * 未知 id 也清空选择，且返回 false。
    ///
    /// 未知 id 不能保留旧选择，否则后续删除会作用到错误目标。
    #[test]
    fn selection_is_cleared_by_none_and_unknown_ids() {
        let mut document = PlotDocument::demo();
        // 重复选中不产生变化；None 与未知 id 都清空选择。
        assert_eq!(document.selected(), None);
        let id = document
            .id_by_ordinal(DEMO_POINT_COUNT + 1)
            .expect("polygon");
        assert!(document.select(Some(id)));
        assert_eq!(
            document.selected_ref(),
            Some(ShapeRef::new(ShapeKind::Polygon, 0))
        );
        // 重复选中同一形状不算变化，避免无谓重建。
        assert!(!document.select(Some(id)));
        assert!(document.select(None));
        assert_eq!(document.selected(), None);
        // 过期/未知 id 只会清空选择，不会指向别的形状。
        assert!(!document.select(Some(ShapeId(9_999))));
        assert_eq!(document.selected(), None);
    }

    /// 验证几何随文档内容变化。
    ///
    /// 场景：三角化演示文档；平移第一个点 1°；选中它；删除它。
    ///
    /// 断言：
    /// * 平移后点批次的 x 位移约等于 1° 的米数，y 不变；
    /// * 选中后点实例数多 1（光晕实例）；
    /// * 删除后点实例数少 1。
    ///
    /// 该测试把文档编辑与几何重建串起来，覆盖选择高亮的实例增量。
    #[test]
    // 选中会多一个光晕实例，删除会少一个点实例。
    // 平移 1° 的期望位移：地球半径 × 1° 的弧度值。
    // 平移 1° 的期望位移 = 地球半径 × 1° 的弧度值。
    // 平移 1° 后比较点批次的 x 位移。
    fn geometry_follows_the_document() {
        let mut document = PlotDocument::demo();
        // 平移 1°、选中、删除三步分别观察点批次的数量与位置。
        let before = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(before.points.len(), DEMO_POINT_COUNT);

        let id = document.id_by_ordinal(0).expect("first point");
        assert!(document.translate_shape(id, [1.0, 0.0]));
        let after = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let dx = after.points[0].center[0] - before.points[0].center[0];
        let expected = (EARTH_RADIUS * 1.0f64.to_radians()) as f32;
        assert!((dx - expected).abs() < 1.0, "dx {dx} expected {expected}");
        assert_eq!(after.points[0].center[1], before.points[0].center[1]);

        // 删除会缩小批次，选中会改变颜色。
        document.select(Some(id));
        let highlighted =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(highlighted.points.len(), DEMO_POINT_COUNT + 1);
        document.delete_selected();
        let deleted = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(deleted.points.len(), DEMO_POINT_COUNT - 1);
    }

    /// 把三维向量归一化为单位向量。
    ///
    /// 测试辅助函数；零向量不在此处理（调用方保证半径非零）。
    fn unit(v: [f64; 3]) -> [f64; 3] {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / length, v[1] / length, v[2] / length]
    }
}

/// 图层、分组、元素标志与框选的测试。
///
/// 这一组不依赖 GPU：拾取用线性经纬度→像素映射模拟投影，框选用纯
/// 经纬度包围盒；重点验证“可见性级联”“图层排序”“业务 id 唯一性”
/// 以及导入后的锚点合法性。
#[cfg(test)]
mod element_tests {
    use super::*;

    /// 构造一个空的测试文档。
    ///
    /// 与 [`PlotDocument::new(DemoShapes::empty())`] 等价，集中一处便于
    /// 将来给所有测试统一加默认图层或配置。
    fn document() -> PlotDocument {
        PlotDocument::new(DemoShapes::empty())
    }

    /// 把经纬度线性映射为像素（经度 ×10+400，纬度取反 ×10+400）。
    ///
    /// 仅用于拾取测试：不模拟相机投影，但保持单调、可逆，足以验证
    /// “命中/不命中”的几何关系，且不需要 GPU。
    fn to_pixel(lonlat: [f64; 2]) -> Option<[f32; 2]> {
        Some([
            (lonlat[0] as f32) * 10.0 + 400.0,
            400.0 - (lonlat[1] as f32) * 10.0,
        ])
    }

    /// 验证拾取能命中点、线和面，并正确返回空结果。
    ///
    /// 场景：点 (10,10) 直径 30 px、线 (20,0)-(30,0)、面 (0,-10)-(5,-5)。
    ///
    /// 断言：
    /// * 点中心命中点；
    /// * 线中点附近 2 px 命中线；
    /// * 面内部命中面；
    /// * 空海域不命中任何元素。
    ///
    /// 拾取按绘制顺序逆序，因此同位置时后绘制的元素优先。
    #[test]
    // 线性投影：经度 ×10+400，纬度取反 ×10+400。
    fn pick_element_hits_points_lines_and_areas() {
        let mut document = document();
        // 线性映射：经度 ×10+400，纬度取反 ×10+400，足以验证命中关系。
        let layer = document.layers().default_layer();
        let point = document.add_point(layer, 10.0, 10.0, 30.0);
        document.element_mut(point).unwrap().set_style(CommonStyle {
            stroke: [1.0; 4],
            ..CommonStyle::default()
        });
        let line = document.add_line(layer, vec![[20.0, 0.0], [30.0, 0.0]]);
        let area = document.add_area(
            layer,
            vec![[0.0, -10.0], [5.0, -10.0], [5.0, -5.0], [0.0, -5.0]],
        );
        // 点中心。
        assert_eq!(document.pick_element([500.0, 300.0], to_pixel), Some(point));
        // 线中段偏几像素。
        assert_eq!(document.pick_element([650.0, 402.0], to_pixel), Some(line));
        // 面积环内部。
        assert_eq!(document.pick_element([420.0, 480.0], to_pixel), Some(area));
        // 空海域。
        assert_eq!(document.pick_element([100.0, 100.0], to_pixel), None);
    }

    /// 验证框选按包围盒收集元素，且不受可见性影响。
    ///
    /// 场景：一个框内点、一个框外点；框选 `[0,0,10,10]`；隐藏框外点后
    /// 再框选它所在的区域。
    ///
    /// 断言：第一次只返回框内点；隐藏后的框外点仍会被报告。
    ///
    /// 框选语义是“矩形覆盖了什么”，是否过滤隐藏元素由调用方决定。
    #[test]
    // 两个点一内一外，框选只应收集框内点。
    fn box_select_collects_elements_by_bounds() {
        let mut document = document();
        // 框选语义只看包围盒相交，不看元素是否隐藏。
        let layer = document.layers().default_layer();
        let inside = document.add_point(layer, 2.0, 2.0, 12.0);
        let outside = document.add_point(layer, 40.0, 40.0, 12.0);
        let selected = document.box_select([0.0, 0.0, 10.0, 10.0]);
        assert_eq!(selected, vec![inside]);
        assert!(!selected.contains(&outside));
        // 隐藏元素不绘制，但仍会被包围盒查询报告。
        document.set_element_visible(outside, false);
        assert!(
            document
                .box_select([30.0, 30.0, 50.0, 50.0])
                .contains(&outside)
        );
    }

    /// 验证 1 万个点的三角化性能与数量。
    ///
    /// 场景：生成覆盖全球的 10,000 个点，平面模式三角化。
    ///
    /// 断言：点实例数为 10,000；耗时低于 250 ms。
    ///
    /// 该测试防止逐点做环形/包围盒等昂贵计算。
    #[test]
    // 10000 个点覆盖全球，验证三角化仍是线性。
    fn ten_thousand_points_tessellate_quickly() {
        let mut document = document();
        // 1 万个点覆盖全球，验证批量三角化仍是线性。
        let layer = document.layers().default_layer();
        for index in 0..10_000 {
            let lon = -179.0 + (index % 360) as f64;
            let lat = -80.0 + (index / 360) as f64 * 6.0;
            document.add_point(layer, lon, lat, 8.0);
        }
        let started = std::time::Instant::now();
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(geometry.points.len(), 10_000);
        assert!(elapsed < 250.0, "10k points tessellated in {elapsed:.1} ms");
    }

    /// 验证图层顺序决定绘制列表顺序。
    ///
    /// 场景：bottom(-5) 放面积、默认层放线、top(20) 放点。
    ///
    /// 断言：绘制列表为 `[面积, 线, 点]`，与创建顺序无关。
    ///
    /// 绘制键先比较图层 order，再比较元素 order 与种类相位。
    #[test]
    fn layer_order_controls_the_draw_list() {
        let mut document = document();
        // bottom(-5) 面积、默认层线、top(20) 点，绘制顺序由图层决定。
        let top = document.layers_mut().add_layer("top", 20);
        let bottom = document.layers_mut().add_layer("bottom", -5);
        let middle = document.layers().default_layer();

        let low = document.add_area(bottom, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
        let mid = document.add_line(middle, vec![[0.0, 0.0], [1.0, 1.0]]);
        let high = document.add_point(top, 0.5, 0.5, 6.0);

        assert_eq!(document.draw_list(), vec![low, mid, high]);
    }

    /// 验证“任一隐藏/禁用的成员关系都会隐藏元素”。
    ///
    /// 场景：元素同时属于 alpha、bravo 两个分组；依次隐藏 bravo、恢复、
    /// 禁用 alpha、恢复、禁用元素自身、恢复、隐藏图层。
    ///
    /// 断言：上述任一状态都会让绘制列表为空。
    ///
    /// 分组可见性与启用状态是“与”关系；只要有一个不允许，元素就不绘制。
    #[test]
    fn any_hidden_or_disabled_membership_hides_the_element() {
        let mut document = document();
        // 元素同时属于两个分组；任一隐藏/禁用都应隐藏元素。
        let layer = document.layers().default_layer();
        let alpha = document.layers_mut().add_group("alpha");
        let bravo = document.layers_mut().add_group("bravo");

        let element = document.add_point(layer, 10.0, 10.0, 8.0);
        document.set_element_groups(element, vec![alpha, bravo]);
        assert_eq!(document.draw_list(), vec![element]);

        document.layers_mut().set_group_visible(bravo, false);
        assert!(document.draw_list().is_empty(), "any hidden group hides it");

        document.layers_mut().set_group_visible(bravo, true);
        document.layers_mut().set_group_enabled(alpha, false);
        assert!(
            document.draw_list().is_empty(),
            "any disabled group hides it"
        );

        document.layers_mut().set_group_enabled(alpha, true);
        document.set_element_enabled(element, false);
        assert!(document.draw_list().is_empty(), "a disabled element hides");

        document.set_element_enabled(element, true);
        document.layers_mut().set_layer_visible(layer, false);
        assert!(document.draw_list().is_empty(), "a hidden layer hides it");
    }

    /// 验证元素 id 唯一，且平移会更新包围盒。
    ///
    /// 场景：同位置创建两个点；平移其中一个。
    ///
    /// 断言：两个 id 不同；平移前包围盒退化为单点；平移后包围盒整体
    /// 偏移 `[2, 3]`。
    #[test]
    // 同位置两个点也必须有不同 id。
    fn element_ids_are_unique_and_translation_moves_bounds() {
        let mut document = document();
        // 同位置两个点也必须有不同 id；平移只改几何不改 id。
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 10.0, 10.0, 5.0);
        let b = document.add_point(layer, 10.0, 10.0, 5.0);
        assert_ne!(a, b);

        assert_eq!(
            document.element(a).unwrap().bounds(),
            Some([10.0, 10.0, 10.0, 10.0])
        );
        assert!(document.translate_element(a, 2.0, 3.0));
        assert_eq!(
            document.element(a).unwrap().bounds(),
            Some([12.0, 13.0, 12.0, 13.0])
        );
    }

    /// 验证框选使用包围盒相交而不是完全包含。
    ///
    /// 场景：完全在框内的面、跨越框边界的线、框外的点。
    ///
    /// 断言：框选只返回面与线（线只要与矩形相交即可）；点不在结果中。
    ///
    /// 结果排序后比较，避免依赖元素插入顺序。
    #[test]
    fn box_select_intersects_bounds() {
        let mut document = document();
        // 面完全在框内、线与框相交、点在框外，验证“相交即可”。
        let layer = document.layers().default_layer();
        let inside = document.add_area(
            layer,
            vec![[10.0, 10.0], [12.0, 10.0], [12.0, 12.0], [10.0, 12.0]],
        );
        let straddling = document.add_line(layer, vec![[11.0, 11.0], [20.0, 11.0]]);
        let outside = document.add_point(layer, 40.0, 40.0, 4.0);

        let mut hits = document.box_select([9.0, 9.0, 13.0, 13.0]);
        hits.sort();
        assert_eq!(hits, vec![inside, straddling]);
        assert!(!hits.contains(&outside));
    }

    /// 验证图层演示注册了图层、分组、标签与全部可绘制元素。
    ///
    /// 场景：调用 `populate_layer_demo`。
    ///
    /// 断言：
    /// * 至少 3 个图层、恰好 1 个分组；
    /// * 存在带标签的元素；
    /// * 存在 `ElementKind::Label` 的元素；
    /// * 绘制列表长度等于元素总数（演示中没有隐藏项）。
    ///
    /// 该演示同时被 `EW_GIS_PLOT_LAYERS=1` 使用，因此数量断言保持宽松。
    #[test]
    fn layer_demo_registers_two_layers_one_group_and_labels() {
        let mut document = document();
        // 演示应注册至少 3 个图层、恰好 1 个分组，并包含标签图元。
        document.populate_layer_demo();

        assert!(document.layers().layers().len() >= 3);
        assert_eq!(document.layers().groups().len(), 1);
        assert!(
            document
                .elements()
                .iter()
                .any(|element| element.label().is_some())
        );
        assert!(
            document
                .elements()
                .iter()
                .any(|element| element.kind() == ElementKind::Label)
        );

        let drawn = document.draw_list();
        assert_eq!(drawn.len(), document.elements().len());
    }

    /// 验证旧版形状导入后成为元素，且锚点合法、几何不绕地球。
    ///
    /// 场景：导入完整演示数据，检查每个元素的 `label_anchor`。
    ///
    /// 断言：
    /// * 元素总数为 204（200 点 + 线 + 面 + 两个扇区）；
    /// * 每个锚点经度在 `[-180, 180]`、纬度在 `[-90, 90]`；
    /// * 点实例数为 200；
    /// * 平面 x 跨度小于半个地球周长。
    ///
    /// 扇区导入需要把局部米制环抬回经纬度，锚点越界通常说明该换算
    /// 或环方向有误。
    #[test]
    fn imported_shapes_become_elements_with_sane_anchors() {
        let mut document = document();
        // 导入 204 个形状，逐元素检查锚点范围与平面跨度。
        let shapes = DemoShapes::demo();
        document.import_shapes(&shapes);
        assert_eq!(document.elements().len(), 204);

        for element in document.elements() {
            let anchor = element
                .label_anchor()
                .expect("every demo shape has an anchor");
            assert!(
                (-180.0..=180.0).contains(&anchor[0]),
                "longitude out of range: {anchor:?}"
            );
            assert!(
                (-90.0..=90.0).contains(&anchor[1]),
                "latitude out of range: {anchor:?}"
            );
        }

        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(geometry.points.len(), 200);
        let [min_x, max_x] = geometry.x_bounds();
        assert!(
            max_x - min_x < 2.0 * EARTH_CIRCUMFERENCE * 0.25,
            "imported geometry spans {min_x} .. {max_x}"
        );
    }

    /// 验证虚线样式把图案与相位上传到每条线段。
    ///
    /// 场景：三点折线设置 9 km 实线 / 6 km 间隔。
    ///
    /// 断言：
    /// * 每条线段的样式编码为 1、实线长度 9,000、间隔 6,000；
    /// * 相位沿路径严格递增（不是每段重置为 0）。
    ///
    /// 相位递增保证虚线跨拐点连续，视觉上是一条连续的虚线。
    #[test]
    fn dashed_lines_upload_their_pattern_and_phase() {
        let mut document = document();
        // 三点折线设置虚线，检查每条线段的参数与相位递增。
        let layer = document.layers().default_layer();
        let id = document.add_line(layer, vec![[110.0, 20.0], [120.0, 24.0], [126.0, 28.0]]);
        let line = document
            .element_mut(id)
            .and_then(|element| match element {
                PlotElement::Line(line) => Some(line),
                _ => None,
            })
            .expect("line element");
        line.set_dash(DashStyle::Dashed {
            dash_m: 9_000.0,
            gap_m: 6_000.0,
        });

        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.lines.is_empty());
        for segment in &geometry.lines {
            assert_eq!(segment.params[0], 1.0, "dash style code");
            assert_eq!(segment.params[1], 9_000.0, "dash length in metres");
            assert_eq!(segment.params[2], 6_000.0, "gap length in metres");
        }
        // 相位跨拐点连续，而不是每段重置。
        let phases: Vec<f32> = geometry.lines.iter().map(|line| line.params[3]).collect();
        assert!(
            phases.windows(2).all(|pair| pair[1] > pair[0]),
            "phases must increase along the path: {phases:?}"
        );
    }

    /// 验证面积填充的交叉线图案与点线描边互不干扰。
    ///
    /// 场景：三角形面积设置交叉线填充与点线描边。
    ///
    /// 断言：
    /// * 每个填充顶点的样式编码为 2、间距 12 像素、线宽 2 像素；
    /// * 所有描边线段的样式编码也为 2（点线）。
    ///
    /// 填充与描边共享样式结构，但分别写入 `params`；该测试防止描边
    /// 样式污染填充顶点。
    #[test]
    fn area_hatch_patterns_reach_every_fill_vertex() {
        let mut document = document();
        // 填充与描边使用不同图案编码，验证 params 没有互相污染。
        let layer = document.layers().default_layer();
        let id = document.add_area(layer, vec![[112.0, 22.0], [120.0, 22.0], [120.0, 28.0]]);
        if let Some(PlotElement::Area(area)) = document.element_mut(id) {
            area.set_fill_style(FillStyle::CrossHatch {
                spacing_px: 12.0,
                thickness_px: 2.0,
                angle_deg: 30.0,
            });
            area.set_dash(DashStyle::Dotted {
                dash_m: 2_000.0,
                gap_m: 3_000.0,
            });
        }

        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        for vertex in &geometry.fill {
            assert_eq!(vertex.params[0], 2.0, "cross hatch code");
            assert_eq!(vertex.params[1], 12.0, "spacing in pixels");
            assert_eq!(vertex.params[2], 2.0, "line thickness in pixels");
        }
        // 描边继承点线样式，填充不继承。
        assert!(geometry.lines.iter().all(|line| line.params[0] == 2.0));
    }
    #[test]
    fn should_hide_business_element_by_visibility_mask() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let business = BusinessId::from("TGT-MASK-1");
        let id = document.upsert_point(business.clone(), layer, 116.0, 39.0, 6.0);
        assert!(document.draw_list().contains(&id));

        let mut mask = BusinessVisibilityMask::default();
        mask.hide(&business);
        document.set_business_visibility(mask);
        assert!(!document.draw_list().contains(&id));
        assert!(!document.is_effectively_visible(id));

        let mut mask = document.business_visibility().clone();
        mask.show(&business);
        document.set_business_visibility(mask);
        assert!(document.draw_list().contains(&id));
    }
    #[test]
    fn should_batch_distinct_orders_into_one_group() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        for index in 0..128 {
            let id = document.add_point(layer, 116.0 + index as f64 * 0.001, 39.0, 8.0);
            assert!(document.set_element_order(id, index as i32));
        }
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(geometry.points.len(), 128);
        assert_eq!(geometry.groups.len(), 1, "orders must not split batches");
    }
    #[test]
    fn should_reuse_unchanged_element_geometry_and_invalidate_changes() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let area = document.add_area(
            layer,
            vec![[116.0, 39.0], [116.1, 39.0], [116.1, 39.1], [116.0, 39.1]],
        );
        let mut cache = ElementGeometryCache::default();
        let first = PlotGeometry::from_document_cached(
            &document,
            SceneMode::Plane,
            Ellipsoid::WGS84,
            &mut cache,
        );
        assert!(!first.fill.is_empty());
        let misses = cache.misses();
        let second = PlotGeometry::from_document_cached(
            &document,
            SceneMode::Plane,
            Ellipsoid::WGS84,
            &mut cache,
        );
        assert_eq!(second.fill.len(), first.fill.len());
        assert!(cache.hits() > 0, "unchanged area must hit the cache");
        assert_eq!(cache.misses(), misses, "unchanged area must not miss");

        document.element_mut(area).expect("area");
        PlotGeometry::from_document_cached(
            &document,
            SceneMode::Plane,
            Ellipsoid::WGS84,
            &mut cache,
        );
        assert_eq!(
            cache.misses(),
            misses + 1,
            "mutated area must be re-tessellated exactly once"
        );

        document.set_layer_opacity(layer, 0.4);
        PlotGeometry::from_document_cached(
            &document,
            SceneMode::Plane,
            Ellipsoid::WGS84,
            &mut cache,
        );
        assert_eq!(
            cache.misses(),
            misses + 2,
            "layer opacity change must invalidate cached colors"
        );
    }
}
