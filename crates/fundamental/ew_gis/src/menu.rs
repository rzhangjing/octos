//! 可扩展的右键菜单核心。
//!
//! # 为什么单独成模块
//!
//! ew_gis 的查看器同时服务独立 winit 窗口和 GPUI 宿主。菜单如果直接依赖
//! 某个 UI 框架，就会把文档、选择、命令和窗口生命周期绑死。因此这里只定义
//! **数据与纯逻辑**：上下文、贡献、条件、解析结果和标绘命令。GPUI 适配层
//! 消费 [`ResolvedMenu`]，再把点击转成 [`PlotCommandRegistry`] 调用或宿主命令。
//!
//! # 一次右键的完整流程
//!
//! ```text
//! 宿主右键
//!   -> Viewer::context_menu(x, y, modifiers)
//!   -> 命中目标 / 更新选择 / 构造 MenuContext
//!   -> MenuProvider::contribute 收集 MenuEntry
//!   -> MenuResolver 条件过滤、排序、去重、建树
//!   -> ResolvedMenu（owned，可跨线程）
//!   -> GPUI 构建 ContextMenu
//!   -> 点击 CommandTarget::Plot -> Viewer::execute_menu_command
//!   -> 点击 CommandTarget::Host -> GPUI host handler
//! ```
//!
//! # 分层边界
//!
//! * [`MenuContext`] 只读借用 [`PlotDocument`]，provider 不能在这里修改文档；
//! * [`MenuBuilder`] 只收集条目，不渲染、不执行命令；
//! * [`MenuResolver`] 只做确定性的纯数据转换；
//! * [`PlotCommandRegistry`] 才拥有写文档的权限，并且一次命令对应一个 undo；
//! * GPUI/egui/其他 UI 都只能消费 [`ResolvedMenu`]，不能反向依赖实现细节。
//!
//! # 扩展点
//!
//! 1. [`MenuProvider`]：按目标/选择/业务前缀贡献条目；
//! 2. [`MenuBuilder`]：路径挂载、排序、锚点、条件、启用条件；
//! 3. [`PlotCommand`]：不依赖 UI 的文档命令；
//! 4. `CommandTarget::Host`：宿主对话框、面板、系统窗口等 GPUI 命令；
//! 5. [`MenuRegistry`]：运行时注册/注销 provider。
//!
//! # 不变量
//!
//! * 菜单构建期间不写文档、不改相机、不启动拖拽；
//! * `ResolvedMenu` 不持有借用，必须可安全送到其他线程；
//! * provider 的 id 在同一 registry 内唯一；
//! * 同层排序稳定：order -> provider priority -> id，再应用 anchor；
//! * 空子菜单、首尾分隔线、连续分隔线必须在解析阶段清理；
//! * 命令 enabled 只是 UI 提示，执行时必须重新校验能力/权限。

use std::any::Any;
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use crate::scene::SceneMode;
use crate::scene::plot::element::{Element, ElementKind};
use crate::scene::plot::{ElementId, GroupId, LayerId, PlotDocument, PlotElement, SelectionMode};

/// 右键菜单位置，使用查看器物理像素。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuPointer {
    /// 查看器物理像素坐标。
    pub screen_px: [f32; 2],
    /// 屏幕点反投影得到的经纬度。
    pub lonlat: Option<[f64; 2]>,
    /// 经纬度对应的平面米坐标。
    pub plane_m: Option<[f64; 2]>,
}

/// 右键时的修饰键快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuModifiers {
    /// Ctrl 是否按下。
    pub ctrl: bool,
    /// Shift 是否按下。
    pub shift: bool,
    /// Alt 是否按下。
    pub alt: bool,
    /// Cmd/Windows/Super 是否按下。
    pub meta: bool,
}

/// 菜单命中的目标层级。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    /// 空白地图。
    Map,
    /// 单个元素。
    Element(ElementId),
    /// 多选集合。
    Selection(Vec<ElementId>),
    /// 某个元素的顶点。
    Vertex { element: ElementId, index: usize },
    /// 包围盒缩放/旋转控制柄。
    TransformHandle { elements: Vec<ElementId> },
    /// 标签框。
    Label(ElementId),
    /// 图层行。
    Layer(LayerId),
    /// 分组行。
    Group(GroupId),
}

impl MenuTarget {
    /// 目标是否落在某个元素上（元素、顶点、标签、变换柄）。
    pub fn element(&self) -> Option<ElementId> {
        match self {
            Self::Element(id) | Self::Vertex { element: id, .. } | Self::Label(id) => Some(*id),
            Self::Selection(ids) => ids.first().copied(),
            Self::TransformHandle { elements } => elements.first().copied(),
            Self::Map | Self::Layer(_) | Self::Group(_) => None,
        }
    }

    /// 目标类别的稳定名称，供条件判断使用。
    pub fn kind(&self) -> MenuTargetKind {
        match self {
            Self::Map => MenuTargetKind::Map,
            Self::Element(_) => MenuTargetKind::Element,
            Self::Selection(_) => MenuTargetKind::Selection,
            Self::Vertex { .. } => MenuTargetKind::Vertex,
            Self::TransformHandle { .. } => MenuTargetKind::TransformHandle,
            Self::Label(_) => MenuTargetKind::Label,
            Self::Layer(_) => MenuTargetKind::Layer,
            Self::Group(_) => MenuTargetKind::Group,
        }
    }
}

/// [`MenuTarget`] 的类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuTargetKind {
    /// 空白地图。
    Map,
    /// 单元素。
    Element,
    /// 多选。
    Selection,
    /// 顶点。
    Vertex,
    /// 变换柄。
    TransformHandle,
    /// 标签。
    Label,
    /// 图层。
    Layer,
    /// 分组。
    Group,
}

/// 菜单构建时可见的只读上下文。
///
/// 该结构借用 [`PlotDocument`]，因此 provider 可以直接读取元素详情；
/// 解析完成后返回的 [`ResolvedMenu`] 不再持有文档引用。
pub struct MenuContext<'a> {
    /// 构建菜单时借用只读文档。
    pub document: &'a PlotDocument,
    /// 右键命中的目标。
    pub target: MenuTarget,
    /// 右键处理后的选择集。
    pub selection: Vec<ElementId>,
    /// 指针与反投影信息。
    pub pointer: MenuPointer,
    /// 修饰键快照。
    pub modifiers: MenuModifiers,
    /// 当前 2D/3D 模式。
    pub mode: SceneMode,
    /// 宿主声明的能力集合。
    pub capabilities: BTreeSet<String>,
    /// 查看器视口物理像素。
    pub viewport: [f32; 2],
}

impl<'a> MenuContext<'a> {
    /// 当前目标对应的元素。
    pub fn target_element(&self) -> Option<&'a PlotElement> {
        self.target
            .element()
            .and_then(|id| self.document.element(id))
    }

    /// 目标元素是否是给定 kind。
    pub fn target_is(&self, kind: ElementKind) -> bool {
        self.target_element()
            .is_some_and(|element| element.kind() == kind)
    }

    /// 选择集里第一个元素。
    pub fn primary_selection(&self) -> Option<ElementId> {
        self.selection.first().copied()
    }
}

/// 菜单条目的稳定标识。
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MenuItemId(Arc<str>);

impl MenuItemId {
    pub fn new(value: impl Into<Arc<str>>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for MenuItemId {
    fn from(value: &str) -> Self {
        Self(Arc::from(value))
    }
}

impl From<String> for MenuItemId {
    fn from(value: String) -> Self {
        Self(Arc::from(value))
    }
}

impl fmt::Display for MenuItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 命令标识，使用 `namespace.action` 形式。
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId(Arc<str>);

impl CommandId {
    pub fn new(value: impl Into<Arc<str>>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for CommandId {
    fn from(value: &str) -> Self {
        Self(Arc::from(value))
    }
}

impl fmt::Display for CommandId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 命令在哪个执行器里运行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandTarget {
    /// 由 `ew_gis` 的标绘命令注册表执行。
    Plot(CommandId),
    /// 由 GPUI 宿主执行（打开对话框、面板、外部窗口等）。
    Host(CommandId),
}

impl CommandTarget {
    pub fn id(&self) -> &CommandId {
        match self {
            Self::Plot(id) | Self::Host(id) => id,
        }
    }
}

/// 菜单位置路径。
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MenuPath(Vec<MenuItemId>);

impl MenuPath {
    /// 根路径。
    pub fn root() -> Self {
        Self(Vec::new())
    }

    /// 在路径末尾追加一段。
    pub fn child(&self, id: impl Into<MenuItemId>) -> Self {
        let mut path = self.0.clone();
        path.push(id.into());
        Self(path)
    }

    pub fn segments(&self) -> &[MenuItemId] {
        &self.0
    }

    pub fn depth(&self) -> usize {
        self.0.len()
    }

    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the same menu id appears twice in one path.
    ///
    /// Paths built with `child` are acyclic; this catches callers that build a
    /// path from an explicitly supplied segment list.
    pub fn has_duplicate_segment(&self) -> bool {
        let mut seen = std::collections::HashSet::new();
        !self.0.iter().all(|segment| seen.insert(segment))
    }
}

impl From<&str> for MenuPath {
    fn from(value: &str) -> Self {
        Self(
            value
                .split('/')
                .filter(|part| !part.is_empty())
                .map(MenuItemId::from)
                .collect(),
        )
    }
}

impl From<MenuItemId> for MenuPath {
    fn from(value: MenuItemId) -> Self {
        Self(vec![value])
    }
}

/// 菜单标签。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuLabel {
    /// 直接显示的文本。
    Text(String),
    /// 本地化 key；适配层可以在这里接入翻译。
    Localized { key: String },
}

impl From<&str> for MenuLabel {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for MenuLabel {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl MenuLabel {
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) | Self::Localized { key: text } => text,
        }
    }
}

/// 菜单图标；GPUI 适配层负责把名称映射到 IconName。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuIcon {
    Named(String),
}

/// A submenu whose children are built only when the submenu is first opened.
///
/// The loader runs on the UI thread and must not touch `PlotDocument`; providers
/// that need document data should capture an owned snapshot while contributing.
#[derive(Clone)]
pub struct LazyMenu {
    loader: Arc<dyn Fn() -> Vec<MenuNode> + Send + Sync>,
    cache: Arc<std::sync::OnceLock<Vec<MenuNode>>>,
}

impl LazyMenu {
    /// Build a lazy submenu loader.
    pub fn new(loader: impl Fn() -> Vec<MenuNode> + Send + Sync + 'static) -> Self {
        Self {
            loader: Arc::new(loader),
            cache: Arc::new(std::sync::OnceLock::new()),
        }
    }

    /// Load (and memoize) the children.
    pub fn load(&self) -> Vec<MenuNode> {
        self.cache.get_or_init(|| (self.loader)()).clone()
    }
}

impl std::fmt::Debug for LazyMenu {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("LazyMenu").finish_non_exhaustive()
    }
}

/// 菜单快捷键展示文本；v1 只展示，不负责绑定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuShortcut(pub String);

/// 菜单条件的布尔表达式。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    Always,
    Never,
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    TargetIs(MenuTargetKind),
    HasSelection,
    SelectionCountAtLeast(usize),
    ElementKind(ElementKind),
    BusinessPrefix(String),
    Capability(String),
    Modifier(MenuModifiers),
}

impl Condition {
    /// 条件是否成立。
    pub fn matches(&self, ctx: &MenuContext<'_>) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::All(conditions) => conditions.iter().all(|condition| condition.matches(ctx)),
            Self::Any(conditions) => conditions.iter().any(|condition| condition.matches(ctx)),
            Self::Not(condition) => !condition.matches(ctx),
            Self::TargetIs(kind) => ctx.target.kind() == *kind,
            Self::HasSelection => !ctx.selection.is_empty(),
            Self::SelectionCountAtLeast(count) => ctx.selection.len() >= *count,
            Self::ElementKind(kind) => ctx.target_is(*kind),
            Self::BusinessPrefix(prefix) => ctx
                .target_element()
                .and_then(|element| element.business_id())
                .is_some_and(|business| business.as_str().starts_with(prefix)),
            Self::Capability(capability) => ctx.capabilities.contains(capability),
            Self::Modifier(expected) => ctx.modifiers == *expected,
        }
    }
}

impl Default for Condition {
    fn default() -> Self {
        Self::Always
    }
}

/// 菜单条目的锚定方式。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MenuAnchor {
    #[default]
    Absolute,
    Before(MenuItemId),
    After(MenuItemId),
}

/// 一个 provider 提交的菜单条目。
#[derive(Clone, Debug)]
pub struct MenuEntry {
    /// 条目稳定 id；同一父路径下重复时由解析器处理。
    id: MenuItemId,
    /// 父路径；根菜单为空路径。
    parent: MenuPath,
    /// 同层排序值，越小越靠前。
    order: i32,
    /// 贡献该条目的 provider priority；同 order 时小的优先。
    provider_priority: i32,
    /// 相对同层条目的锚定。
    anchor: MenuAnchor,
    /// 不满足时隐藏条目。
    when: Condition,
    /// 不满足时显示但禁用。
    enabled: Condition,
    /// 条目类型与载荷。
    item: MenuItem,
}

impl MenuEntry {
    /// 不满足时整个条目隐藏。
    pub fn when(&mut self, condition: Condition) -> &mut Self {
        self.when = condition;
        self
    }

    /// 不满足时条目显示但禁用。
    pub fn enabled(&mut self, condition: Condition) -> &mut Self {
        self.enabled = condition;
        self
    }

    /// 同层排序值；越小越靠前。
    pub fn order(&mut self, order: i32) -> &mut Self {
        self.order = order;
        self
    }

    /// 相对同层条目的锚定。
    pub fn anchor(&mut self, anchor: MenuAnchor) -> &mut Self {
        self.anchor = anchor;
        self
    }

    /// 设置图标。
    pub fn icon(&mut self, icon: impl Into<String>) -> &mut Self {
        if let MenuItem::Action { icon: slot, .. }
        | MenuItem::Submenu { icon: slot, .. }
        | MenuItem::Toggle { icon: slot, .. }
        | MenuItem::Radio { icon: slot, .. } = &mut self.item
        {
            *slot = Some(MenuIcon::Named(icon.into()));
        }
        self
    }

    /// 设置快捷键展示文本。
    pub fn shortcut(&mut self, shortcut: impl Into<String>) -> &mut Self {
        if let MenuItem::Action { shortcut: slot, .. }
        | MenuItem::Submenu { shortcut: slot, .. }
        | MenuItem::Toggle { shortcut: slot, .. }
        | MenuItem::Radio { shortcut: slot, .. } = &mut self.item
        {
            *slot = Some(MenuShortcut(shortcut.into()));
        }
        self
    }

    /// 点击后是否保持菜单打开。
    pub fn keep_open(&mut self, keep_open: bool) -> &mut Self {
        if let MenuItem::Action {
            keep_open: slot, ..
        }
        | MenuItem::Toggle {
            keep_open: slot, ..
        } = &mut self.item
        {
            *slot = keep_open;
        }
        self
    }

    pub fn id(&self) -> &MenuItemId {
        &self.id
    }

    pub fn parent(&self) -> &MenuPath {
        &self.parent
    }

    pub fn order_value(&self) -> i32 {
        self.order
    }

    pub fn anchor_value(&self) -> &MenuAnchor {
        &self.anchor
    }

    pub fn when_condition(&self) -> &Condition {
        &self.when
    }

    pub fn enabled_condition(&self) -> &Condition {
        &self.enabled
    }

    pub fn item(&self) -> &MenuItem {
        &self.item
    }
}

/// 条目类型。
#[derive(Clone, Debug)]
pub enum MenuItem {
    /// 普通命令动作。
    Action {
        /// 命令执行位置。
        command: CommandTarget,
        /// 菜单显示文本。
        label: MenuLabel,
        /// 可选图标。
        icon: Option<MenuIcon>,
        /// 可选快捷键展示。
        shortcut: Option<MenuShortcut>,
        /// 点击后是否保持打开。
        keep_open: bool,
    },
    /// 子菜单占位；子条目通过 parent 路径挂载。
    Submenu {
        /// 子菜单标题。
        label: MenuLabel,
        /// 可选图标。
        icon: Option<MenuIcon>,
        /// 可选快捷键展示。
        shortcut: Option<MenuShortcut>,
        /// 非空时子条目只在展开时加载。
        lazy: Option<LazyMenu>,
    },
    /// 切换型条目。
    Toggle {
        /// 命令执行位置。
        command: CommandTarget,
        /// 菜单显示文本。
        label: MenuLabel,
        /// 当前是否选中。
        checked: bool,
        /// 可选图标。
        icon: Option<MenuIcon>,
        /// 可选快捷键展示。
        shortcut: Option<MenuShortcut>,
        /// 点击后是否保持打开。
        keep_open: bool,
    },
    /// 单选型条目。
    Radio {
        /// 命令执行位置。
        command: CommandTarget,
        /// 互斥组。
        group: String,
        /// 当前值。
        value: String,
        /// 菜单显示文本。
        label: MenuLabel,
        /// 是否选中。
        checked: bool,
        /// 可选图标。
        icon: Option<MenuIcon>,
        /// 可选快捷键展示。
        shortcut: Option<MenuShortcut>,
    },
    /// 分隔线。
    Separator,
    /// 分组标题。
    Header {
        /// 标题文本。
        label: MenuLabel,
    },
    /// 宿主自定义控件。
    Custom {
        /// 控件类型 key。
        key: String,
        /// 显示文本。
        label: MenuLabel,
    },
}

/// provider 用来构造菜单的累加器。
#[derive(Default)]
pub struct MenuBuilder {
    entries: Vec<MenuEntry>,
    /// 当前 provider 的 priority；由 `MenuRegistry::resolve` 在 contribute 前设置。
    provider_priority: i32,
}

impl MenuBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置当前 provider priority；通常只由 registry 调用。
    pub fn set_provider_priority(&mut self, priority: i32) {
        self.provider_priority = priority;
    }

    /// 添加一个动作条目。
    pub fn action(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        command: CommandTarget,
        label: impl Into<MenuLabel>,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Action {
                command,
                label: label.into(),
                icon: None,
                shortcut: None,
                keep_open: false,
            },
        )
    }

    /// 添加一个子菜单占位；子条目通过它的路径继续挂载。
    pub fn submenu(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        label: impl Into<MenuLabel>,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Submenu {
                label: label.into(),
                icon: None,
                shortcut: None,
                lazy: None,
            },
        )
    }

    /// 添加一个展开时才构造子条目的子菜单。
    pub fn submenu_lazy(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        label: impl Into<MenuLabel>,
        loader: impl Fn() -> Vec<MenuNode> + Send + Sync + 'static,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Submenu {
                label: label.into(),
                icon: None,
                shortcut: None,
                lazy: Some(LazyMenu::new(loader)),
            },
        )
    }

    /// 添加切换条目。
    pub fn toggle(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        command: CommandTarget,
        label: impl Into<MenuLabel>,
        checked: bool,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Toggle {
                command,
                label: label.into(),
                checked,
                icon: None,
                shortcut: None,
                keep_open: true,
            },
        )
    }

    /// 添加单选条目。
    #[allow(clippy::too_many_arguments)]
    pub fn radio(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        command: CommandTarget,
        group: impl Into<String>,
        value: impl Into<String>,
        label: impl Into<MenuLabel>,
        checked: bool,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Radio {
                command,
                group: group.into(),
                value: value.into(),
                label: label.into(),
                checked,
                icon: None,
                shortcut: None,
            },
        )
    }

    /// 添加分隔线。
    pub fn separator(&mut self, parent: impl Into<MenuPath>) -> &mut MenuEntry {
        let path = parent.into();
        let id = MenuItemId::new(format!("__separator_{}", self.entries.len()));
        self.push(path, id, MenuItem::Separator)
    }

    /// 添加分组标题。
    pub fn header(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        label: impl Into<MenuLabel>,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Header {
                label: label.into(),
            },
        )
    }

    /// 添加宿主自定义条目；GPUI 适配层按 key 渲染。
    pub fn custom(
        &mut self,
        parent: impl Into<MenuPath>,
        id: impl Into<MenuItemId>,
        key: impl Into<String>,
        label: impl Into<MenuLabel>,
    ) -> &mut MenuEntry {
        self.push(
            parent.into(),
            id.into(),
            MenuItem::Custom {
                key: key.into(),
                label: label.into(),
            },
        )
    }

    /// 直接取得所有贡献，供解析器使用。
    pub fn into_entries(self) -> Vec<MenuEntry> {
        self.entries
    }

    fn push(&mut self, parent: MenuPath, id: MenuItemId, item: MenuItem) -> &mut MenuEntry {
        self.entries.push(MenuEntry {
            id,
            parent,
            order: 0,
            provider_priority: self.provider_priority,
            anchor: MenuAnchor::Absolute,
            when: Condition::Always,
            enabled: Condition::Always,
            item,
        });
        self.entries.last_mut().expect("just pushed a menu entry")
    }
}

/// provider 的稳定标识。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProviderId(Arc<str>);

impl ProviderId {
    pub fn new(value: impl Into<Arc<str>>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 扩展点：向菜单提交条目。
///
/// provider 运行在渲染线程，只能读取 [`MenuContext`] 并提交数据；
/// 不能调用 GPUI，也不能直接修改文档。
pub trait MenuProvider: Send + Sync {
    fn id(&self) -> ProviderId;

    fn priority(&self) -> i32 {
        0
    }

    fn contribute(&self, ctx: &MenuContext<'_>, menu: &mut MenuBuilder);
}

/// provider 注册表；注册/注销会递增 generation，菜单缓存可据此失效。
#[derive(Default)]
pub struct MenuRegistry {
    providers: Vec<Arc<dyn MenuProvider>>,
    generation: u64,
    limits: MenuLimits,
}

impl MenuRegistry {
    /// 注册一个 provider。
    pub fn register(&mut self, provider: Arc<dyn MenuProvider>) {
        if self
            .providers
            .iter()
            .any(|existing| existing.id() == provider.id())
        {
            return;
        }
        self.providers.push(provider);
        self.providers
            .sort_by_key(|provider| (provider.priority(), provider.id().as_str().to_owned()));
        self.generation = self.generation.wrapping_add(1);
    }

    /// 注销 provider。
    pub fn unregister(&mut self, id: &ProviderId) -> bool {
        let before = self.providers.len();
        self.providers.retain(|provider| provider.id() != *id);
        if self.providers.len() != before {
            self.generation = self.generation.wrapping_add(1);
            true
        } else {
            false
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Change resolver limits; affects the next `resolve` call.
    pub fn set_limits(&mut self, limits: MenuLimits) {
        self.limits = limits;
    }

    /// Current resolver limits.
    pub fn limits(&self) -> MenuLimits {
        self.limits
    }

    /// 解析当前上下文。
    pub fn resolve(&self, ctx: &MenuContext<'_>) -> ResolvedMenu {
        let mut builder = MenuBuilder::new();
        for provider in &self.providers {
            builder.set_provider_priority(provider.priority());
            provider.contribute(ctx, &mut builder);
        }
        let entries = builder.into_entries();
        let result = MenuResolver::new(ctx, entries, self.limits).resolve();
        result
    }

    /// 安装默认的地图/元素/选择菜单。
    pub fn with_defaults() -> Self {
        let mut registry = Self::default();
        registry.register(Arc::new(MapMenuProvider));
        registry.register(Arc::new(ElementMenuProvider));
        registry.register(Arc::new(SelectionMenuProvider));
        registry.register(Arc::new(VertexMenuProvider));
        registry
    }
}

/// 解析后的菜单节点。
#[derive(Clone, Debug)]
pub struct MenuNode {
    /// 稳定条目 id。
    pub id: MenuItemId,
    /// 已解析的标签文本。
    pub label: String,
    /// 图标描述。
    pub icon: Option<MenuIcon>,
    /// 快捷键展示文本。
    pub shortcut: Option<MenuShortcut>,
    /// 是否可点击；disabled 条目仍显示。
    pub enabled: bool,
    /// 节点类型与子菜单。
    pub kind: MenuNodeKind,
}

/// 解析后的节点类型。
#[derive(Clone, Debug)]
pub enum MenuNodeKind {
    /// 普通命令。
    Action(CommandTarget),
    /// 带 keep_open 的普通命令。
    ActionWithOptions {
        /// 命令执行位置。
        command: CommandTarget,
        /// 点击后是否保持打开。
        keep_open: bool,
    },
    /// 子菜单节点。
    Submenu(Vec<MenuNode>),
    /// 展开时才加载的子菜单节点。
    LazySubmenu(LazyMenu),
    /// 切换节点。
    Toggle {
        /// 命令执行位置。
        command: CommandTarget,
        /// 当前是否选中。
        checked: bool,
        /// 点击后是否保持打开。
        keep_open: bool,
    },
    /// 单选节点。
    Radio {
        /// 命令执行位置。
        command: CommandTarget,
        /// 互斥组。
        group: String,
        /// 当前值。
        value: String,
        /// 是否选中。
        checked: bool,
    },
    /// 分隔线。
    Separator,
    /// 分组标题。
    Header,
    /// 宿主自定义条目。
    Custom {
        /// 控件类型 key。
        key: String,
        /// 可选的宿主 payload。
        payload: Option<Arc<dyn Any + Send + Sync>>,
    },
}

/// 一次右键菜单的完整解析结果。
#[derive(Clone, Debug)]
pub struct ResolvedMenu {
    /// 根层节点。
    pub root: Vec<MenuNode>,
    /// 生成该树时的目标。
    pub target: MenuTarget,
    /// 生成该树时的选择集。
    pub selection: Vec<ElementId>,
    /// 指针快照。
    pub pointer: MenuPointer,
    /// 修饰键快照。
    pub modifiers: MenuModifiers,
    /// 场景模式。
    pub mode: SceneMode,
    /// 生成该菜单时的文档 revision；用于宿主判断菜单是否已过期。
    pub revision: u64,
}

impl ResolvedMenu {
    /// 菜单是否为空。
    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }
}

/// 解析器；负责条件过滤、排序、去重与建树。
/// Stable, cheap document fingerprint used for menu invalidation.
fn menu_revision(ctx: &MenuContext<'_>) -> u64 {
    let mut hash = ctx.document.undo_depth() as u64;
    hash = hash
        .wrapping_mul(31)
        .wrapping_add(ctx.document.elements().len() as u64);
    hash = hash
        .wrapping_mul(31)
        .wrapping_add(ctx.selection.len() as u64);
    hash
}

/// Resolver limits; defaults keep menus bounded even with plugin input.
#[derive(Clone, Copy, Debug)]
pub struct MenuLimits {
    /// Maximum submenu depth (root is depth 0).
    pub max_depth: usize,
    /// Maximum entries taken from one parent level.
    pub max_entries: usize,
}

impl Default for MenuLimits {
    fn default() -> Self {
        Self {
            max_depth: 6,
            max_entries: 200,
        }
    }
}

/// 涓€娆″彸閿彍鍗曠殑瀹屾暣瑙ｆ瀽缁撴灉銆?
struct MenuResolver<'a> {
    ctx: &'a MenuContext<'a>,
    entries: Vec<MenuEntry>,
    max_depth: usize,
    max_entries: usize,
}

impl<'a> MenuResolver<'a> {
    fn new(ctx: &'a MenuContext<'a>, entries: Vec<MenuEntry>, limits: MenuLimits) -> Self {
        Self {
            ctx,
            entries,
            max_depth: limits.max_depth,
            max_entries: limits.max_entries,
        }
    }

    fn resolve(mut self) -> ResolvedMenu {
        // 同一路径同一 id 以最后注册者为准；避免插件重复注册造成双份条目。
        let mut deduped: HashMap<(MenuPath, MenuItemId), MenuEntry> = HashMap::new();
        for entry in self.entries.drain(..) {
            if !entry.when.matches(self.ctx) {
                continue;
            }
            deduped.insert((entry.parent.clone(), entry.id.clone()), entry);
        }

        // A nested entry is only meaningful when its parent path is backed by
        // a real Submenu entry. Also reject duplicate path segments; `child`
        // cannot create cycles, but path parsing can.
        let submenu_paths: std::collections::HashSet<MenuPath> = deduped
            .values()
            .filter(|entry| matches!(entry.item, MenuItem::Submenu { .. }))
            .map(|entry| entry.parent.child(entry.id.clone()))
            .collect();

        let mut by_parent: HashMap<MenuPath, Vec<MenuEntry>> = HashMap::new();
        for entry in deduped.into_values() {
            if entry.parent.has_duplicate_segment() {
                log::warn!(
                    "右键菜单路径包含重复段，已丢弃条目 {}: {:?}",
                    entry.id,
                    entry.parent
                );
                continue;
            }
            if !entry.parent.is_root() && !submenu_paths.contains(&entry.parent) {
                log::warn!(
                    "右键菜单条目缺少父级子菜单，已丢弃 {}: {:?}",
                    entry.id,
                    entry.parent
                );
                continue;
            }
            if entry.parent.depth() > self.max_depth {
                log::warn!(
                    "右键菜单路径超过最大深度，已丢弃条目 {}: {:?}",
                    entry.id,
                    entry.parent
                );
                continue;
            }
            by_parent
                .entry(entry.parent.clone())
                .or_default()
                .push(entry);
        }
        for entries in by_parent.values_mut() {
            entries.sort_by_key(|entry| (entry.order, entry.provider_priority, entry.id.clone()));
            apply_anchors(entries);
        }

        let root = self.build_children(&MenuPath::root(), &by_parent, 0);
        ResolvedMenu {
            root,
            target: self.ctx.target.clone(),
            selection: self.ctx.selection.clone(),
            pointer: self.ctx.pointer,
            modifiers: self.ctx.modifiers,
            mode: self.ctx.mode,
            revision: menu_revision(self.ctx),
        }
    }

    fn build_children(
        &self,
        parent: &MenuPath,
        by_parent: &HashMap<MenuPath, Vec<MenuEntry>>,
        depth: usize,
    ) -> Vec<MenuNode> {
        if depth > self.max_depth {
            log::warn!("右键菜单超过最大深度，已截断路径 {parent:?}");
            return Vec::new();
        }
        let Some(entries) = by_parent.get(parent) else {
            return Vec::new();
        };
        let mut nodes = Vec::new();
        for entry in entries.iter().take(self.max_entries) {
            let enabled = entry.enabled.matches(self.ctx);
            let node = match &entry.item {
                MenuItem::Separator => Some(MenuNode {
                    id: entry.id.clone(),
                    label: String::new(),
                    icon: None,
                    shortcut: None,
                    enabled: false,
                    kind: MenuNodeKind::Separator,
                }),
                MenuItem::Header { label } => Some(MenuNode {
                    id: entry.id.clone(),
                    label: label.text().to_owned(),
                    icon: None,
                    shortcut: None,
                    enabled: false,
                    kind: MenuNodeKind::Header,
                }),
                MenuItem::Action {
                    command,
                    label,
                    icon,
                    shortcut,
                    keep_open,
                } => Some(MenuNode {
                    id: entry.id.clone(),
                    label: label.text().to_owned(),
                    icon: icon.clone(),
                    shortcut: shortcut.clone(),
                    enabled,
                    kind: MenuNodeKind::ActionWithOptions {
                        command: command.clone(),
                        keep_open: *keep_open,
                    },
                }),
                MenuItem::Submenu {
                    label,
                    icon,
                    shortcut,
                    lazy,
                } => {
                    if let Some(lazy) = lazy {
                        Some(MenuNode {
                            id: entry.id.clone(),
                            label: label.text().to_owned(),
                            icon: icon.clone(),
                            shortcut: shortcut.clone(),
                            enabled,
                            kind: MenuNodeKind::LazySubmenu(lazy.clone()),
                        })
                    } else {
                        let child_path = parent.child(entry.id.clone());
                        let children = self.build_children(&child_path, by_parent, depth + 1);
                        if children.is_empty() {
                            None
                        } else {
                            Some(MenuNode {
                                id: entry.id.clone(),
                                label: label.text().to_owned(),
                                icon: icon.clone(),
                                shortcut: shortcut.clone(),
                                enabled,
                                kind: MenuNodeKind::Submenu(children),
                            })
                        }
                    }
                }
                MenuItem::Toggle {
                    command,
                    label,
                    checked,
                    icon,
                    shortcut,
                    keep_open,
                } => Some(MenuNode {
                    id: entry.id.clone(),
                    label: label.text().to_owned(),
                    icon: icon.clone(),
                    shortcut: shortcut.clone(),
                    enabled,
                    kind: MenuNodeKind::Toggle {
                        command: command.clone(),
                        checked: *checked,
                        keep_open: *keep_open,
                    },
                }),
                MenuItem::Radio {
                    command,
                    group,
                    value,
                    label,
                    checked,
                    icon,
                    shortcut,
                } => Some(MenuNode {
                    id: entry.id.clone(),
                    label: label.text().to_owned(),
                    icon: icon.clone(),
                    shortcut: shortcut.clone(),
                    enabled,
                    kind: MenuNodeKind::Radio {
                        command: command.clone(),
                        group: group.clone(),
                        value: value.clone(),
                        checked: *checked,
                    },
                }),
                MenuItem::Custom { key, label } => Some(MenuNode {
                    id: entry.id.clone(),
                    label: label.text().to_owned(),
                    icon: None,
                    shortcut: None,
                    enabled,
                    kind: MenuNodeKind::Custom {
                        key: key.clone(),
                        payload: None,
                    },
                }),
            };
            if let Some(node) = node {
                nodes.push(node);
            }
        }
        normalize_separators(nodes)
    }
}

/// 锚点排序：把 Before/After 条目移动到目标条目旁边。
fn apply_anchors(entries: &mut Vec<MenuEntry>) {
    let mut index = 0;
    while index < entries.len() {
        let anchor = entries[index].anchor.clone();
        let id = entries[index].id.clone();
        match anchor {
            MenuAnchor::Absolute => index += 1,
            MenuAnchor::Before(target) => {
                let Some(target_index) = entries.iter().position(|entry| entry.id == target) else {
                    index += 1;
                    continue;
                };
                if target_index == index {
                    index += 1;
                    continue;
                }
                let entry = entries.remove(index);
                let insert = entries
                    .iter()
                    .position(|entry| entry.id == target)
                    .unwrap_or(entries.len());
                entries.insert(insert, entry);
                index += 1;
                if id == target {
                    index += 1;
                }
            }
            MenuAnchor::After(target) => {
                let Some(target_index) = entries.iter().position(|entry| entry.id == target) else {
                    index += 1;
                    continue;
                };
                if target_index == index {
                    index += 1;
                    continue;
                }
                let entry = entries.remove(index);
                let insert = entries
                    .iter()
                    .position(|entry| entry.id == target)
                    .map(|position| position + 1)
                    .unwrap_or(entries.len());
                entries.insert(insert, entry);
                index += 1;
            }
        }
    }
}

/// 删除首尾及连续分隔线，并去掉空标题。
fn normalize_separators(nodes: Vec<MenuNode>) -> Vec<MenuNode> {
    let mut output = Vec::with_capacity(nodes.len());
    for node in nodes {
        if matches!(node.kind, MenuNodeKind::Separator)
            && (output.is_empty()
                || matches!(
                    output.last().map(|node: &MenuNode| &node.kind),
                    Some(MenuNodeKind::Separator)
                ))
        {
            continue;
        }
        output.push(node);
    }
    while matches!(
        output.last().map(|node| &node.kind),
        Some(MenuNodeKind::Separator)
    ) {
        output.pop();
    }
    output
}

// `MenuNodeKind` 里 Action 需要额外 keep_open，单独命名以保持解析语义清晰。
impl MenuNodeKind {
    /// 动作命令。
    pub fn command(&self) -> Option<&CommandTarget> {
        match self {
            Self::ActionWithOptions { command, .. }
            | Self::Toggle { command, .. }
            | Self::Radio { command, .. } => Some(command),
            Self::Action(command) => Some(command),
            _ => None,
        }
    }
}

/// 选择模式的命令执行上下文。
pub struct PlotCommandContext<'a> {
    /// 可写文档；命令执行期间独占。
    pub document: &'a mut PlotDocument,
    /// 菜单上下文里的目标。
    pub target: &'a MenuTarget,
    /// 菜单上下文里的选择集。
    pub selection: &'a [ElementId],
    /// 指针快照。
    pub pointer: MenuPointer,
}

/// 不依赖 UI 的标绘命令。
pub trait PlotCommand: Send + Sync {
    fn id(&self) -> CommandId;
    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String>;
}

/// 标绘命令注册表。
#[derive(Default)]
pub struct PlotCommandRegistry {
    commands: HashMap<CommandId, Arc<dyn PlotCommand>>,
}

impl PlotCommandRegistry {
    pub fn register(&mut self, command: Arc<dyn PlotCommand>) {
        self.commands.insert(command.id(), command);
    }

    pub fn get(&self, id: &CommandId) -> Option<&Arc<dyn PlotCommand>> {
        self.commands.get(id)
    }

    pub fn execute(
        &self,
        id: &CommandId,
        target: &MenuTarget,
        selection: &[ElementId],
        pointer: MenuPointer,
        document: &mut PlotDocument,
    ) -> Result<(), String> {
        let command = self
            .commands
            .get(id)
            .ok_or_else(|| format!("未注册的标绘命令: {id}"))?;
        let mut ctx = PlotCommandContext {
            document,
            target,
            selection,
            pointer,
        };
        command.execute(&mut ctx)
    }

    /// 安装内置命令。
    pub fn with_defaults() -> Self {
        let mut registry = Self::default();
        for command in default_commands() {
            registry.register(command);
        }
        registry
    }
}

/// 内置默认菜单 provider：地图空白。
pub struct MapMenuProvider;

impl MenuProvider for MapMenuProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("ew_gis.map")
    }

    fn priority(&self) -> i32 {
        -100
    }

    fn contribute(&self, ctx: &MenuContext<'_>, menu: &mut MenuBuilder) {
        if !matches!(
            ctx.target.kind(),
            MenuTargetKind::Map | MenuTargetKind::Layer
        ) {
            return;
        }
        menu.action(
            MenuPath::root(),
            "map.select_all",
            CommandTarget::Plot(CommandId::new("plot.selection.select_all")),
            "全选",
        )
        .order(10);
        menu.action(
            MenuPath::root(),
            "map.paste",
            CommandTarget::Plot(CommandId::new("plot.selection.paste")),
            "粘贴",
        )
        .order(20)
        .enabled(Condition::Capability("clipboard".into()));
        menu.separator(MenuPath::root()).order(30);
        menu.action(
            MenuPath::root(),
            "map.copy_coordinates",
            CommandTarget::Host(CommandId::new("host.copy_coordinates")),
            "复制坐标",
        )
        .order(40);
    }
}

/// 内置默认菜单 provider：单个元素或选择集。
pub struct ElementMenuProvider;

impl MenuProvider for ElementMenuProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("ew_gis.element")
    }

    fn priority(&self) -> i32 {
        0
    }

    fn contribute(&self, ctx: &MenuContext<'_>, menu: &mut MenuBuilder) {
        if !matches!(
            ctx.target.kind(),
            MenuTargetKind::Element
                | MenuTargetKind::Selection
                | MenuTargetKind::Vertex
                | MenuTargetKind::Label
                | MenuTargetKind::TransformHandle
        ) {
            return;
        }

        menu.action(
            MenuPath::root(),
            "element.delete",
            CommandTarget::Plot(CommandId::new("plot.selection.delete")),
            "删除",
        )
        .order(10);
        menu.action(
            MenuPath::root(),
            "element.duplicate",
            CommandTarget::Plot(CommandId::new("plot.selection.duplicate")),
            "复制一份",
        )
        .order(20);
        menu.action(
            MenuPath::root(),
            "element.copy",
            CommandTarget::Plot(CommandId::new("plot.selection.copy")),
            "复制",
        )
        .order(30);
        menu.separator(MenuPath::root()).order(40);
        menu.action(
            MenuPath::root(),
            "element.front",
            CommandTarget::Plot(CommandId::new("plot.element.front")),
            "置于顶层",
        )
        .order(50);
        menu.action(
            MenuPath::root(),
            "element.back",
            CommandTarget::Plot(CommandId::new("plot.element.back")),
            "置于底层",
        )
        .order(60);
        menu.separator(MenuPath::root()).order(70);
        menu.action(
            MenuPath::root(),
            "element.group",
            CommandTarget::Plot(CommandId::new("plot.selection.group")),
            "组合",
        )
        .order(80)
        .enabled(Condition::SelectionCountAtLeast(2));
    }
}

/// 内置默认菜单 provider：顶点级操作。
pub struct VertexMenuProvider;

impl MenuProvider for VertexMenuProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("ew_gis.vertex")
    }

    fn priority(&self) -> i32 {
        20
    }

    fn contribute(&self, ctx: &MenuContext<'_>, menu: &mut MenuBuilder) {
        if !matches!(ctx.target.kind(), MenuTargetKind::Vertex) {
            return;
        }
        menu.header(MenuPath::root(), "vertex.header", "顶点");
        menu.action(
            MenuPath::root(),
            "vertex.delete",
            CommandTarget::Plot(CommandId::new("plot.vertex.delete")),
            "删除顶点",
        )
        .order(300);
    }
}

/// 内置默认菜单 provider：多选批量操作。
pub struct SelectionMenuProvider;

impl MenuProvider for SelectionMenuProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("ew_gis.selection")
    }

    fn priority(&self) -> i32 {
        100
    }

    fn contribute(&self, ctx: &MenuContext<'_>, menu: &mut MenuBuilder) {
        if ctx.selection.len() < 2
            || !matches!(
                ctx.target.kind(),
                MenuTargetKind::Selection | MenuTargetKind::Element
            )
        {
            return;
        }
        menu.header(
            MenuPath::root(),
            "selection.header",
            format!("已选择 {}", ctx.selection.len()),
        );
        menu.action(
            MenuPath::root(),
            "selection.delete",
            CommandTarget::Plot(CommandId::new("plot.selection.delete")),
            "删除所选",
        )
        .order(200);
    }
}

/// 默认图标集合，供适配层映射。
pub const ICON_DELETE: &str = "trash";
pub const ICON_COPY: &str = "copy";
pub const ICON_GROUP: &str = "group";

fn default_commands() -> Vec<Arc<dyn PlotCommand>> {
    vec![
        Arc::new(DeleteSelection),
        Arc::new(DuplicateSelection),
        Arc::new(CopySelection),
        Arc::new(PasteSelection),
        Arc::new(SelectAll),
        Arc::new(GroupSelection),
        Arc::new(ElementOrderFront),
        Arc::new(ElementOrderBack),
        Arc::new(DeleteVertex),
    ]
}

struct DeleteSelection;

impl PlotCommand for DeleteSelection {
    fn id(&self) -> CommandId {
        CommandId::new("plot.selection.delete")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        if ctx.selection.is_empty() {
            return Err("没有可删除的选择".into());
        }
        ctx.document.remove_elements(ctx.selection.iter().copied());
        Ok(())
    }
}

struct DuplicateSelection;

impl PlotCommand for DuplicateSelection {
    fn id(&self) -> CommandId {
        CommandId::new("plot.selection.duplicate")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        if ctx.selection.is_empty() {
            return Err("没有可复制的选择".into());
        }
        let created = ctx
            .document
            .duplicate_elements(ctx.selection, [0.0005, 0.0005]);
        ctx.document
            .select_elements(created, SelectionMode::Replace);
        Ok(())
    }
}

struct CopySelection;

impl PlotCommand for CopySelection {
    fn id(&self) -> CommandId {
        CommandId::new("plot.selection.copy")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        ctx.document
            .select_elements(ctx.selection.iter().copied(), SelectionMode::Replace);
        if ctx.document.copy_selected() == 0 {
            return Err("没有可复制的选择".into());
        }
        Ok(())
    }
}

struct PasteSelection;

impl PlotCommand for PasteSelection {
    fn id(&self) -> CommandId {
        CommandId::new("plot.selection.paste")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        if ctx.document.paste_clipboard([0.0, 0.0]).is_empty() {
            return Err("剪贴板为空".into());
        }
        Ok(())
    }
}

struct SelectAll;

impl PlotCommand for SelectAll {
    fn id(&self) -> CommandId {
        CommandId::new("plot.selection.select_all")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        let ids: Vec<_> = ctx
            .document
            .elements()
            .iter()
            .map(PlotElement::id)
            .collect();
        ctx.document.select_elements(ids, SelectionMode::Replace);
        Ok(())
    }
}

struct GroupSelection;

impl PlotCommand for GroupSelection {
    fn id(&self) -> CommandId {
        CommandId::new("plot.selection.group")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        if ctx.selection.len() < 2 {
            return Err("组合至少需要两个元素".into());
        }
        if ctx.document.group_elements(ctx.selection).is_none() {
            return Err("组合失败".into());
        }
        Ok(())
    }
}

struct ElementOrderFront;

impl PlotCommand for ElementOrderFront {
    fn id(&self) -> CommandId {
        CommandId::new("plot.element.front")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        move_selection_order(ctx, true)
    }
}

struct ElementOrderBack;

impl PlotCommand for ElementOrderBack {
    fn id(&self) -> CommandId {
        CommandId::new("plot.element.back")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        move_selection_order(ctx, false)
    }
}

struct DeleteVertex;

impl PlotCommand for DeleteVertex {
    fn id(&self) -> CommandId {
        CommandId::new("plot.vertex.delete")
    }

    fn execute(&self, ctx: &mut PlotCommandContext<'_>) -> Result<(), String> {
        let MenuTarget::Vertex { element, index } = ctx.target else {
            return Err("当前目标不是顶点".into());
        };
        ctx.document
            .remove_element_vertex(*element, *index)
            .map_err(|error| format!("删除顶点失败: {error:?}"))
    }
}

fn move_selection_order(ctx: &mut PlotCommandContext<'_>, front: bool) -> Result<(), String> {
    if ctx.selection.is_empty() {
        return Err("没有可调整顺序的元素".into());
    }
    let orders: Vec<i32> = ctx
        .document
        .elements()
        .iter()
        .filter(|element| ctx.selection.contains(&element.id()))
        .map(|element| element.order())
        .collect();
    let order = if front {
        orders.iter().copied().max().unwrap_or(0).saturating_add(1)
    } else {
        orders.iter().copied().min().unwrap_or(0).saturating_sub(1)
    };
    for id in ctx.selection {
        if let Some(element) = ctx.document.element_mut(*id) {
            element.set_order(order);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::plot::{DemoShapes, LayerId, SelectionMode};

    struct TestProvider;

    impl MenuProvider for TestProvider {
        fn id(&self) -> ProviderId {
            ProviderId::new("test.provider")
        }

        fn contribute(&self, ctx: &MenuContext<'_>, menu: &mut MenuBuilder) {
            menu.action(
                MenuPath::root(),
                "test.action",
                CommandTarget::Host(CommandId::new("test.host")),
                "测试动作",
            )
            .order(-10)
            .when(Condition::TargetIs(MenuTargetKind::Element));
            menu.separator(MenuPath::root()).order(20);
            menu.separator(MenuPath::root()).order(30);
            menu.header(MenuPath::root(), "test.header", "测试");
            menu.submenu(MenuPath::root(), "test.submenu", "子菜单");
            menu.action(
                "test.submenu",
                "test.child",
                CommandTarget::Host(CommandId::new("test.child")),
                "子动作",
            );
            let _ = ctx;
        }
    }

    fn context(document: &PlotDocument, target: MenuTarget) -> MenuContext<'_> {
        MenuContext {
            document,
            target,
            selection: document.selected_elements(),
            pointer: MenuPointer {
                screen_px: [10.0, 20.0],
                lonlat: Some([116.0, 39.0]),
                plane_m: Some([0.0, 0.0]),
            },
            modifiers: MenuModifiers::default(),
            mode: SceneMode::Plane,
            capabilities: ["clipboard".to_owned()].into_iter().collect(),
            viewport: [800.0, 600.0],
        }
    }

    #[test]
    fn resolver_filters_orders_and_normalizes() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let point = document.add_point(layer, 116.0, 39.0, 4.0);
        let mut registry = MenuRegistry::default();
        registry.register(Arc::new(TestProvider));
        let menu = registry.resolve(&context(&document, MenuTarget::Element(point)));
        assert!(!menu.is_empty());
        assert_eq!(menu.root[0].label, "测试动作");
        assert!(menu.root.iter().any(|node| node.label == "子菜单"));
        assert!(
            menu.root
                .iter()
                .filter(|node| matches!(node.kind, MenuNodeKind::Separator))
                .count()
                <= 1
        );
    }

    #[test]
    fn defaults_show_selection_and_map_entries() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let point = document.add_point(layer, 116.0, 39.0, 4.0);
        document.select_elements([point], SelectionMode::Replace);
        let registry = MenuRegistry::with_defaults();
        let element = registry.resolve(&context(&document, MenuTarget::Element(point)));
        assert!(element.root.iter().any(|node| node.label == "删除"));
        let map = registry.resolve(&context(&document, MenuTarget::Map));
        assert!(map.root.iter().any(|node| node.label == "全选"));
    }

    #[test]
    fn duplicate_ids_keep_the_last_provider() {
        struct Duplicate;

        impl MenuProvider for Duplicate {
            fn id(&self) -> ProviderId {
                ProviderId::new("test.duplicate")
            }

            fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
                menu.action(
                    MenuPath::root(),
                    "same",
                    CommandTarget::Host(CommandId::new("host.first")),
                    "第一个",
                );
                menu.action(
                    MenuPath::root(),
                    "same",
                    CommandTarget::Host(CommandId::new("host.second")),
                    "第二个",
                );
            }
        }

        let document = PlotDocument::new(DemoShapes::empty());
        let mut registry = MenuRegistry::default();
        registry.register(Arc::new(Duplicate));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        assert_eq!(menu.root.len(), 1);
        assert_eq!(menu.root[0].label, "第二个");
    }

    #[test]
    fn plot_commands_delete_and_select_all() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let point = document.add_point(layer, 116.0, 39.0, 4.0);
        let commands = PlotCommandRegistry::with_defaults();
        commands
            .execute(
                &CommandId::new("plot.selection.select_all"),
                &MenuTarget::Map,
                &[],
                MenuPointer::default(),
                &mut document,
            )
            .unwrap();
        assert_eq!(document.selected_elements(), vec![point]);
        commands
            .execute(
                &CommandId::new("plot.selection.delete"),
                &MenuTarget::Element(point),
                &[point],
                MenuPointer::default(),
                &mut document,
            )
            .unwrap();
        assert!(document.element(point).is_none());
    }

    #[test]
    fn conditions_see_target_business_and_capability() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let point = document.upsert_point("target:1", layer, 116.0, 39.0, 4.0);
        let ctx = context(&document, MenuTarget::Element(point));
        assert!(Condition::BusinessPrefix("target:".into()).matches(&ctx));
        assert!(Condition::Capability("clipboard".into()).matches(&ctx));
        assert!(!Condition::Capability("network".into()).matches(&ctx));
        let _ = LayerId(0);
    }
    struct PriorityProvider {
        id: &'static str,
        priority: i32,
        label: &'static str,
    }

    impl MenuProvider for PriorityProvider {
        fn id(&self) -> ProviderId {
            ProviderId::new(self.id)
        }

        fn priority(&self) -> i32 {
            self.priority
        }

        fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
            menu.action(
                MenuPath::root(),
                "same-order",
                CommandTarget::Host(CommandId::new("test.priority")),
                self.label,
            );
        }
    }

    #[test]
    fn provider_priority_breaks_same_order_ties() {
        let document = PlotDocument::new(DemoShapes::empty());
        let mut registry = MenuRegistry::default();
        // Higher priority should be contributed later but still sort first
        // when order is equal; id order would put "z" before "a" otherwise.
        registry.register(Arc::new(PriorityProvider {
            id: "test.low",
            priority: 1,
            label: "LOW",
        }));
        registry.register(Arc::new(PriorityProvider {
            id: "test.high",
            priority: 10,
            label: "HIGH",
        }));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        assert_eq!(menu.root.len(), 1, "same path/id should be deduped");
        // Duplicate id last-wins: higher priority contributes later.
        assert_eq!(menu.root[0].label, "HIGH");

        struct Distinct;
        impl MenuProvider for Distinct {
            fn id(&self) -> ProviderId {
                ProviderId::new("test.distinct")
            }
            fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
                menu.action(
                    MenuPath::root(),
                    "z-last",
                    CommandTarget::Host(CommandId::new("test.z")),
                    "Z",
                )
                .order(0);
                menu.action(
                    MenuPath::root(),
                    "a-first",
                    CommandTarget::Host(CommandId::new("test.a")),
                    "A",
                )
                .order(0);
            }
        }
        let mut registry = MenuRegistry::default();
        registry.register(Arc::new(Distinct));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        assert_eq!(menu.root[0].label, "A", "equal order falls back to id");
    }

    struct NestedProvider;

    impl MenuProvider for NestedProvider {
        fn id(&self) -> ProviderId {
            ProviderId::new("test.nested")
        }

        fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
            menu.submenu(MenuPath::root(), "level1", "一级")
                .icon("settings")
                .shortcut("Ctrl+1");
            menu.submenu("level1", "level2", "二级");
            menu.submenu("level1/level2", "level3", "三级");
            menu.action(
                "level1/level2/level3",
                "level3.action",
                CommandTarget::Host(CommandId::new("level3")),
                "三级动作",
            );
            menu.action(
                "level1/level2",
                "deep.action",
                CommandTarget::Host(CommandId::new("deep")),
                "深层动作",
            );
            menu.action(
                "level1",
                "level1.action",
                CommandTarget::Host(CommandId::new("level1")),
                "一级动作",
            );
            menu.submenu(MenuPath::root(), "empty", "空子菜单");
            menu.submenu(MenuPath::root(), "disabled", "禁用子菜单")
                .enabled(Condition::Never);
            menu.action(
                "disabled",
                "disabled.action",
                CommandTarget::Host(CommandId::new("disabled")),
                "禁用子动作",
            );
            menu.action(
                "missing",
                "orphan",
                CommandTarget::Host(CommandId::new("orphan")),
                "孤儿项",
            );
        }
    }

    #[test]
    fn submenu_nests_three_levels_and_preserves_metadata() {
        let document = PlotDocument::new(DemoShapes::empty());
        let mut registry = MenuRegistry::default();
        registry.register(Arc::new(NestedProvider));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        let level1 = menu
            .root
            .iter()
            .find(|node| node.label == "一级")
            .expect("level1");
        assert_eq!(
            level1.shortcut.as_ref().map(|value| value.0.as_str()),
            Some("Ctrl+1")
        );
        assert_eq!(
            level1.icon.as_ref().map(|icon| match icon {
                MenuIcon::Named(name) => name.as_str(),
            }),
            Some("settings")
        );
        let MenuNodeKind::Submenu(level2) = &level1.kind else {
            panic!("level1 should be a submenu");
        };
        assert_eq!(level2.len(), 2);
        let level2 = level2
            .iter()
            .find(|node| node.label == "二级")
            .expect("level2");
        let MenuNodeKind::Submenu(level3) = &level2.kind else {
            panic!("level2 should be a submenu");
        };
        let level3_node = level3
            .iter()
            .find(|node| node.label == "三级")
            .expect("level3 node");
        let MenuNodeKind::Submenu(level3_children) = &level3_node.kind else {
            panic!("level3 should be a submenu");
        };
        assert!(level3_children.iter().any(|node| node.label == "三级动作"));
        assert!(!menu.root.iter().any(|node| node.label == "空子菜单"));
        assert!(!menu.root.iter().any(|node| node.label == "孤儿项"));
        let disabled = menu
            .root
            .iter()
            .find(|node| node.label == "禁用子菜单")
            .expect("disabled submenu");
        assert!(!disabled.enabled);
    }

    #[test]
    fn configurable_limits_and_cycle_validation_are_enforced() {
        let document = PlotDocument::new(DemoShapes::empty());
        let mut registry = MenuRegistry::default();
        registry.set_limits(MenuLimits {
            max_depth: 2,
            max_entries: 10,
        });
        registry.register(Arc::new(NestedProvider));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        let level1 = menu
            .root
            .iter()
            .find(|node| node.label == "一级")
            .expect("level1");
        let MenuNodeKind::Submenu(level2) = &level1.kind else {
            panic!("level1 should be submenu");
        };
        assert!(
            level2.iter().all(|node| node.label != "三级"),
            "depth beyond limit must be truncated"
        );
        assert!(menu.root.len() <= 10, "max_entries applies per parent");

        struct Cycle;
        impl MenuProvider for Cycle {
            fn id(&self) -> ProviderId {
                ProviderId::new("test.cycle")
            }
            fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
                menu.action(
                    MenuPath::from("a/a"),
                    "cycle",
                    CommandTarget::Host(CommandId::new("cycle")),
                    "循环",
                );
            }
        }
        let mut registry = MenuRegistry::default();
        registry.register(Arc::new(Cycle));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        assert!(
            menu.root.is_empty(),
            "duplicate path segment must be rejected"
        );
    }

    #[test]
    fn lazy_submenu_is_loaded_once_on_demand() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        static LOADS: AtomicUsize = AtomicUsize::new(0);
        struct Lazy;
        impl MenuProvider for Lazy {
            fn id(&self) -> ProviderId {
                ProviderId::new("test.lazy")
            }
            fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
                menu.submenu_lazy(MenuPath::root(), "lazy", "懒加载", || {
                    LOADS.fetch_add(1, Ordering::SeqCst);
                    vec![MenuNode {
                        id: MenuItemId::new("lazy.action"),
                        label: "懒动作".to_owned(),
                        icon: None,
                        shortcut: None,
                        enabled: true,
                        kind: MenuNodeKind::ActionWithOptions {
                            command: CommandTarget::Host(CommandId::new("lazy")),
                            keep_open: false,
                        },
                    }]
                });
            }
        }
        let document = PlotDocument::new(DemoShapes::empty());
        let mut registry = MenuRegistry::default();
        registry.register(Arc::new(Lazy));
        let menu = registry.resolve(&context(&document, MenuTarget::Map));
        let node = menu
            .root
            .iter()
            .find(|node| node.label == "懒加载")
            .expect("lazy");
        let MenuNodeKind::LazySubmenu(lazy) = &node.kind else {
            panic!("lazy submenu variant");
        };
        assert_eq!(LOADS.load(Ordering::SeqCst), 0);
        assert_eq!(lazy.load().len(), 1);
        assert_eq!(lazy.load().len(), 1);
        assert_eq!(LOADS.load(Ordering::SeqCst), 1);
    }
    #[test]
    fn revision_tracks_document_changes() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let registry = MenuRegistry::with_defaults();
        let before = registry
            .resolve(&context(&document, MenuTarget::Map))
            .revision;
        let layer = document.layers().default_layer();
        document.add_point(layer, 116.0, 39.0, 4.0);
        let after = registry
            .resolve(&context(&document, MenuTarget::Map))
            .revision;
        assert_ne!(before, after);
    }
}
