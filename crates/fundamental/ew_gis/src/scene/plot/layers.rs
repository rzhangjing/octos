//! 扁平图层与分组。
//!
//! 图层是扁平的：一个元素恰好属于一个图层，图层按 `order` 升序绘制
//! （`order` 相同时按创建顺序，也就是 id 升序）。分组是多对多标签：一个
//! 元素可以属于任意多个分组，并且**任一隐藏或禁用的分组都会隐藏该元素**
//! （AND 语义）。
//!
//! 可见性解析只有一条规则：
//!
//! ```text
//! element.enabled && element.visible
//!     && layer.enabled && layer.visible
//!     && groups.iter().all(|g| g.enabled && g.visible)
//! ```
//!
//! 分组用 AND 而不是 OR 是刻意的：分组表达的是“作战方向”“数据来源”这类
//! 过滤维度，用户关闭一个维度时应当看到更少而不是更多的内容。
//!
//! # 存储与查找
//!
//! 图层与分组都存在 `Vec` 里而不是 `HashMap`：
//!
//! * 数量级通常是几十个，线性扫描比哈希更快（无哈希计算、无桶探测）；
//! * 遍历顺序稳定，`ordered_layers` 的结果可复现；
//! * `Clone`/`PartialEq` 直接可用，便于文档快照与撤销。
//!
//! 代价是单次 `layer()` 为 O(n)；调用点都在每帧一次的构建阶段，且
//! `is_drawable` 最多做 1 + 分组数次查找，实测不构成瓶颈。
//!
//! # 删除后的悬空引用
//!
//! 删除分组不会回写元素；元素仍可能持有已被删除的 `GroupId`。可见性检查
//! 把“找不到分组”视为不可见（见 `memberships_allow_draw`），这是安全的
//! 默认值：宁可少画，也不要在用户已明确删除某个分组后还画出内容。
//!
//! # 与 UI 的对应
//!
//! `Layer.enabled` 与 `Layer.visible` 在 UI 上是两个开关（“停用图层”与
//! “隐藏图层”），但绘制语义相同：任一为假即不绘制。分开保留是因为它们
//! 表达不同的意图——`enabled` 是“这一批数据暂不参与”，`visible` 是
//! “我只想看看没有它时的样子”；撤销/导出等操作可以据此区别对待。
//!
//! `locked` 同样不参与可见性，它只约束编辑操作；因此锁定图层照常绘制、
//! 照常拾取（拾取用于查看属性），但不能拖动或删除其中的元素。
//!
//! # 典型操作序列
//!
//! ```text
//! let mut layers = Layers::new();          // 含 default 图层
//! let top = layers.add_layer("top", 10);   // 上层
//! let g = layers.add_group("radar");       // 过滤维度
//! element.set_layer(top);
//! element.add_group(g);
//! layers.set_group_visible(g, false);      // 该维度整体关闭
//! ```
//!
//! 注意 `add_layer` 的 `order` 由调用方给出而不是自动递增：自动递增会让
//! “把某图层移到最上面”变成一次批量重编号，而显式 `order` 只需要改一个
//! 值。相同 `order` 时用 id 兜底，保证绘制顺序仍然确定。

use super::element::ElementCommon;

/// 稳定的图层标识。
///
/// 由 [`Layers`] 单调分配，删除图层后不复用；`Ord` 用于在 `order` 相同时
/// 提供确定的绘制顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(
    /// 图层序号，从 0 开始单调分配。
    pub u32,
);

/// 稳定的分组标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(
    /// 分组序号，从 0 开始单调分配。
    pub u32,
);

/// 图层几何与帧中已有内容如何合成。
///
/// 混合模式按图层整体生效：一个图层只用一种模式，避免逐元素切换混合状态
/// 带来的额外绘制调用。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    /// 普通 alpha 混合（默认）。
    #[default]
    Normal,
    /// 加法混合，适合发光/热力叠加。
    Additive,
    /// 乘法混合，适合压暗底图。
    Multiply,
    /// 屏幕混合，适合提亮。
    Screen,
}

impl BlendMode {
    /// 所有混合模式，顺序与枚举声明一致，供 UI 下拉框遍历。
    pub const ALL: [Self; 4] = [Self::Normal, Self::Additive, Self::Multiply, Self::Screen];

    /// 在 `ALL` 中的下标，也是写进管线状态的枚举值。
    pub fn index(self) -> usize {
        self as usize
    }

    /// 稳定的短名称，用于配置与日志。
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Additive => "additive",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
        }
    }
}

/// 一个扁平的绘制图层。
///
/// 图层本身不持有元素：元素通过 `ElementCommon::layer` 反向引用图层，
/// 这样移动元素只需改一个字段，不必在两个容器里同步。
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// 图层标识。
    pub id: LayerId,
    /// 显示名称（用户可改）。
    pub name: String,
    /// 绘制顺序：数值小的先绘制（位于下层）。
    pub order: i32,
    /// 图层总开关；关闭后该图层不绘制也不参与拾取。
    pub enabled: bool,
    /// 图层可见性；与 `enabled` 分开是为了区分“临时隐藏”与“停用”。
    pub visible: bool,
    /// 图层不透明度，`[0, 1]`；构建几何时乘到每个元素颜色上。
    pub opacity: f32,
    /// 与已有帧内容的合成方式。
    pub blend_mode: BlendMode,
    /// 是否锁定：锁定图层仍可绘制，但编辑操作应被拒绝。
    pub locked: bool,
}

/// 元素可以属于多个的可见性标签。
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// 分组标识。
    pub id: GroupId,
    /// 显示名称。
    pub name: String,
    /// 分组总开关；关闭后组内元素全部不绘制。
    pub enabled: bool,
    /// 分组可见性；任一所属分组不可见都会隐藏元素。
    pub visible: bool,
}

/// 一个文档的图层与分组注册表。
///
/// 内部用 `Vec` 而不是 `HashMap` 保存：图层与分组的数量通常是几十个，
/// 线性查找比哈希更快，而且能保证遍历顺序稳定（顺序会影响绘制结果）。
#[derive(Clone, Debug)]
pub struct Layers {
    /// 全部图层，按创建顺序排列。
    layers: Vec<Layer>,
    /// 全部分组，按创建顺序排列。
    groups: Vec<Group>,
    /// 下一个可分配的图层 id。
    next_layer: u32,
    /// 下一个可分配的分组 id。
    next_group: u32,
}

impl Default for Layers {
    /// 创建一个只含 `default` 图层（`order = 0`）的注册表。
    ///
    /// 保证任何新文档都有可用的图层，调用方不需要先判断“有没有图层”。
    fn default() -> Self {
        let mut layers = Self {
            layers: Vec::new(),
            groups: Vec::new(),
            next_layer: 0,
            next_group: 0,
        };
        layers.add_layer("default", 0);
        layers
    }
}

impl Layers {
    /// 只含默认图层的注册表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 每个新文档都有的隐式首图层。
    ///
    /// 恒为 `LayerId(0)`：`Default` 实现保证 id 0 一定存在且是第一个图层。
    pub fn default_layer(&self) -> LayerId {
        LayerId(0)
    }

    /// 新建图层并返回其 id；新图层默认启用、可见、不透明、普通混合、未锁定。
    ///
    /// `order` 由调用方决定，因此可以在已有图层之间插入而不必重建。
    pub fn add_layer(&mut self, name: impl Into<String>, order: i32) -> LayerId {
        let id = LayerId(self.next_layer);
        self.next_layer += 1;
        self.layers.push(Layer {
            id,
            name: name.into(),
            order,
            enabled: true,
            visible: true,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            locked: false,
        });
        id
    }

    /// 新建分组并返回其 id；新分组默认启用且可见。
    pub fn add_group(&mut self, name: impl Into<String>) -> GroupId {
        let id = GroupId(self.next_group);
        self.next_group += 1;
        self.groups.push(Group {
            id,
            name: name.into(),
            enabled: true,
            visible: true,
        });
        id
    }

    /// 全部图层，按创建顺序。
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// 全部分组，按创建顺序。
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// 按 id 查找图层，线性扫描。
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    /// 按 id 查找图层的可变引用。
    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    /// 按 id 查找分组。
    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// 插入一个外部构造的分组（例如从文件加载）。
    ///
    /// 已存在同 id 时返回 `false` 且不覆盖，避免静默丢失现有状态。
    /// 成功时会推进 `next_group`，防止后续 `add_group` 与导入的 id 冲突。
    pub fn insert_group(&mut self, group: Group) -> bool {
        if self.groups.iter().any(|existing| existing.id == group.id) {
            return false;
        }
        self.next_group = self.next_group.max(group.id.0 + 1);
        self.groups.push(group);
        true
    }

    /// 删除分组，返回是否真的删除了某个分组。
    ///
    /// 不会去清理元素上的悬空 `GroupId`：元素可能仍引用已删除的分组，
    /// 而可见性检查把“找不到分组”视为不可见，从而安全地隐藏这些元素，
    /// 而不是让它们意外变可见。
    pub fn remove_group(&mut self, id: GroupId) -> bool {
        let before = self.groups.len();
        self.groups.retain(|group| group.id != id);
        self.groups.len() != before
    }

    /// 按 id 查找分组的可变引用。
    pub fn group_mut(&mut self, id: GroupId) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// 设置图层绘制顺序；图层不存在时返回 `false`。
    pub fn set_layer_order(&mut self, id: LayerId, order: i32) -> bool {
        match self.layer_mut(id) {
            Some(layer) => {
                layer.order = order;
                true
            }
            None => false,
        }
    }

    /// 设置图层总开关；图层不存在时返回 `false`。
    pub fn set_layer_enabled(&mut self, id: LayerId, enabled: bool) -> bool {
        match self.layer_mut(id) {
            Some(layer) => {
                layer.enabled = enabled;
                true
            }
            None => false,
        }
    }

    /// 设置图层可见性；图层不存在时返回 `false`。
    pub fn set_layer_visible(&mut self, id: LayerId, visible: bool) -> bool {
        match self.layer_mut(id) {
            Some(layer) => {
                layer.visible = visible;
                true
            }
            None => false,
        }
    }

    /// 设置图层不透明度，钳制到 `[0, 1]`；构建几何时乘到每个元素颜色上。
    ///
    /// 在这里钳制而不是在渲染时钳制，可以让读回的状态始终合法，
    /// UI 滑块也不会显示越界值。
    pub fn set_layer_opacity(&mut self, id: LayerId, opacity: f32) -> bool {
        match self.layer_mut(id) {
            Some(layer) => {
                layer.opacity = opacity.clamp(0.0, 1.0);
                true
            }
            None => false,
        }
    }

    /// 设置图层的合成模式。
    pub fn set_layer_blend_mode(&mut self, id: LayerId, blend_mode: BlendMode) -> bool {
        match self.layer_mut(id) {
            Some(layer) => {
                layer.blend_mode = blend_mode;
                true
            }
            None => false,
        }
    }

    /// 设置分组总开关；分组不存在时返回 `false`。
    pub fn set_group_enabled(&mut self, id: GroupId, enabled: bool) -> bool {
        match self.group_mut(id) {
            Some(group) => {
                group.enabled = enabled;
                true
            }
            None => false,
        }
    }

    /// 设置分组可见性；分组不存在时返回 `false`。
    pub fn set_group_visible(&mut self, id: GroupId, visible: bool) -> bool {
        match self.group_mut(id) {
            Some(group) => {
                group.visible = visible;
                true
            }
            None => false,
        }
    }

    /// 图层的绘制顺序；未知图层排在最后，因此悬空引用不会把数据藏到
    /// 首图层后面，反而会显示在最上层（更容易被发现并修复）。
    pub fn order_of(&self, id: LayerId) -> i32 {
        match self.layer(id) {
            Some(layer) => layer.order,
            None => i32::MAX,
        }
    }

    /// 图层本身是否允许绘制（存在、启用且可见）。
    pub fn layer_allows_draw(&self, id: LayerId) -> bool {
        match self.layer(id) {
            Some(layer) => layer.enabled && layer.visible,
            None => false,
        }
    }

    /// 位于 `layer` 且带有 `groups` 的元素是否允许绘制（假定元素自身的
    /// `enabled && visible` 已经成立）。
    ///
    /// 分组判定是 `all`：任一分组不可用即返回 `false`。悬空分组 id 视为
    /// 不可见，这是删除分组后的安全默认值。
    pub fn memberships_allow_draw(&self, layer: LayerId, groups: &[GroupId]) -> bool {
        self.layer_allows_draw(layer)
            && groups.iter().all(|id| match self.group(*id) {
                Some(group) => group.enabled && group.visible,
                None => false,
            })
    }

    /// 完整规则：元素标志、图层标志与每个分组的标志。
    ///
    /// 这是渲染、拾取与导出都应调用的唯一入口，避免三处各写一份规则而
    /// 产生分歧。短路顺序按“最可能先失败”排列：元素自身的 `enabled`
    /// 通常先被关掉，图层次之，分组最后，因此多数调用只做一两次比较。
    pub fn is_drawable(&self, common: &ElementCommon) -> bool {
        common.enabled
            && common.visible
            && self.memberships_allow_draw(common.layer, &common.groups)
    }

    /// 按 `(order, id)` 排序后的图层列表——也就是元素被绘制的先后顺序。
    ///
    /// `order` 相同则按 `id` 升序（创建顺序），使绘制结果稳定可复现；
    /// 排序键为 `(i32, u32)`，复杂度 O(n log n)，n 为图层数量。
    pub fn ordered_layers(&self) -> Vec<LayerId> {
        let mut ids: Vec<LayerId> = self.layers.iter().map(|layer| layer.id).collect();
        ids.sort_by_key(|id| (self.order_of(*id), id.0));
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::plot::element::{ElementCommon, ElementId};

    /// 构造一个挂在 `layer` 上、带指定分组的元素头部，供可见性用例复用。
    fn common(layer: LayerId, groups: Vec<GroupId>) -> ElementCommon {
        let mut common = ElementCommon::new(ElementId(1), layer);
        common.groups = groups;
        common
    }

    /// 任一分组隐藏或禁用都会隐藏元素（AND 语义）。
    #[test]
    fn any_hidden_group_hides_the_element() {
        let mut layers = Layers::new();
        let a = layers.add_group("a");
        let b = layers.add_group("b");
        let element = common(layers.default_layer(), vec![a, b]);
        assert!(layers.is_drawable(&element));

        layers.set_group_visible(b, false);
        assert!(!layers.is_drawable(&element), "one hidden group hides it");

        layers.set_group_visible(b, true);
        layers.set_group_enabled(a, false);
        assert!(!layers.is_drawable(&element), "a disabled group hides it");
    }

    /// 元素自身标志与图层标志都会阻断绘制；恢复后应重新可见。
    #[test]
    fn element_layer_and_enabled_flags_all_gate_drawing() {
        let mut layers = Layers::new();
        let top = layers.add_layer("top", 5);
        let mut element = common(top, Vec::new());
        assert!(layers.is_drawable(&element));

        element.enabled = false;
        assert!(!layers.is_drawable(&element));

        element.enabled = true;
        element.visible = false;
        assert!(!layers.is_drawable(&element));

        element.visible = true;
        layers.set_layer_enabled(top, false);
        assert!(!layers.is_drawable(&element));

        layers.set_layer_enabled(top, true);
        layers.set_layer_visible(top, false);
        assert!(!layers.is_drawable(&element));
    }

    /// 图层按 order 升序绘制，order 相同时按创建顺序。
    #[test]
    fn layers_are_drawn_in_order() {
        let mut layers = Layers::new();
        let mid = layers.add_layer("mid", 10);
        let base = layers.add_layer("base", -4);
        assert_eq!(
            layers.ordered_layers(),
            vec![base, layers.default_layer(), mid]
        );
    }
}
