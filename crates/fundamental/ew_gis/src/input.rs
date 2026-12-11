//! 鼠标输入的声明式绑定与手势契约。
//!
//! 这一层不读取 winit 事件，也不直接修改相机/文档；它只负责把
//! “按键 + 修饰键”解析成稳定的 [`InputAction`]。`Viewer` 负责命中测试、
//! 手势状态和实际文档/相机操作，`app` 负责把平台事件转换成
//! [`PointerEvent`]。
//!
//! 默认绑定是 EW 编辑习惯，而不是 Cesium 的默认：
//!
//! | 输入 | 动作 |
//! | --- | --- |
//! | 左键拖空白 | Orbit |
//! | `Shift` + 左键拖 | BoxSelect |
//! | `Ctrl` + 左键拖 | Tilt |
//! | 中键拖 | Height |
//! | 右键拖 | Zoom |
//! | 右键单击 | ContextMenu |
//! | 滚轮 | Zoom |
//!
//! 左键命中标签/变换柄/顶点/图形时由 `Viewer` 直接进入编辑手势，优先于
//! 这里的相机绑定。

use crate::viewer::PointerButton;

/// 鼠标事件携带的修饰键状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl MouseModifiers {
    /// 精确匹配：`Ctrl+Left` 不会被当作用户没有按 Ctrl 的左键绑定。
    pub fn matches(self, other: Self) -> bool {
        self == other
    }
}

/// 一个鼠标拖拽/点击绑定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseTrigger {
    pub button: PointerButton,
    pub modifiers: MouseModifiers,
}

impl MouseTrigger {
    pub const fn new(button: PointerButton, modifiers: MouseModifiers) -> Self {
        Self { button, modifiers }
    }
}

/// 可以被绑定到鼠标输入的稳定动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputAction {
    /// 环绕地球：yaw 与 pitch 同时变化。
    Orbit,
    /// 只改变俯仰/倾斜，不改变 yaw。
    Tilt,
    /// 沿视线方向改变视点高度。
    Height,
    /// 以按下点/光标为锚点缩放。
    Zoom,
    /// 拉出矩形框选。
    BoxSelect,
    /// 右键单击菜单。
    ContextMenu,
    /// 双击聚焦到元素。
    Focus,
}

/// 每个相机动作的触发列表。
///
/// 与 Cesium 的 `rotateEventTypes` / `zoomEventTypes` / ... 同构：动作是
/// 数据，`Viewer` 只查表，不再在事件处理里写按键分支。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseBindings {
    pub orbit: Vec<MouseTrigger>,
    pub tilt: Vec<MouseTrigger>,
    pub height: Vec<MouseTrigger>,
    pub zoom: Vec<MouseTrigger>,
    pub box_select: Vec<MouseTrigger>,
    pub context_menu: Vec<MouseTrigger>,
}

impl Default for MouseBindings {
    fn default() -> Self {
        let none = MouseModifiers::default();
        let shift = MouseModifiers {
            shift: true,
            ..MouseModifiers::default()
        };
        let ctrl = MouseModifiers {
            ctrl: true,
            ..MouseModifiers::default()
        };
        Self {
            orbit: vec![MouseTrigger::new(PointerButton::Left, none)],
            tilt: vec![MouseTrigger::new(PointerButton::Left, ctrl)],
            height: vec![MouseTrigger::new(PointerButton::Middle, none)],
            zoom: vec![MouseTrigger::new(PointerButton::Right, none)],
            box_select: vec![MouseTrigger::new(PointerButton::Left, shift)],
            context_menu: vec![MouseTrigger::new(PointerButton::Right, none)],
        }
    }
}

impl MouseBindings {
    /// 查找某个按键/修饰键对应的动作。
    ///
    /// 顺序固定为：Orbit、Tilt、Height、Zoom、BoxSelect。右键的 Zoom 与
    /// ContextMenu 共用触发；右键“单击”还是“拖拽缩放”由释放时的位移决定。
    pub fn action_for(
        &self,
        button: PointerButton,
        modifiers: MouseModifiers,
    ) -> Option<InputAction> {
        if self
            .orbit
            .iter()
            .any(|t| t.button == button && t.modifiers.matches(modifiers))
        {
            return Some(InputAction::Orbit);
        }
        if self
            .tilt
            .iter()
            .any(|t| t.button == button && t.modifiers.matches(modifiers))
        {
            return Some(InputAction::Tilt);
        }
        if self
            .height
            .iter()
            .any(|t| t.button == button && t.modifiers.matches(modifiers))
        {
            return Some(InputAction::Height);
        }
        if self
            .zoom
            .iter()
            .any(|t| t.button == button && t.modifiers.matches(modifiers))
        {
            return Some(InputAction::Zoom);
        }
        if self
            .box_select
            .iter()
            .any(|t| t.button == button && t.modifiers.matches(modifiers))
        {
            return Some(InputAction::BoxSelect);
        }
        None
    }

    /// 是否是右键单击菜单的触发组合。
    pub fn is_context_trigger(&self, button: PointerButton, modifiers: MouseModifiers) -> bool {
        self.context_menu
            .iter()
            .any(|t| t.button == button && t.modifiers.matches(modifiers))
    }
}

/// 输入配置档。当前只有 EW 默认；保留类型以便以后加入 Cesium 兼容档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputProfile {
    pub bindings: MouseBindings,
}

impl InputProfile {
    pub fn ew_gis() -> Self {
        Self::default()
    }
}

/// 光标形状，由宿主映射到自己的 UI 工具包。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorIcon {
    #[default]
    Default,
    Grab,
    Grabbing,
    Move,
    Crosshair,
    NsResize,
    NotAllowed,
}

/// 输入开关。编辑/框选期间相机必须关闭，避免两个手势抢状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputPolicy {
    pub camera: bool,
    pub selection: bool,
    pub editing: bool,
    pub hover: bool,
}

impl Default for InputPolicy {
    fn default() -> Self {
        Self {
            camera: true,
            selection: true,
            editing: true,
            hover: true,
        }
    }
}

/// 指针阶段；滚轮走独立的 wheel_at 通道。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Pressed,
    Moved,
    Released,
}

/// 平台无关的指针事件。`id` 预留给触摸/多指。
#[derive(Clone, Copy, Debug)]
pub struct PointerEvent {
    pub id: u64,
    pub phase: PointerPhase,
    pub position: [f32; 2],
    pub button: Option<PointerButton>,
    pub modifiers: MouseModifiers,
}

impl PointerEvent {
    pub fn mouse(
        phase: PointerPhase,
        position: [f32; 2],
        button: PointerButton,
        modifiers: MouseModifiers,
    ) -> Self {
        Self {
            id: 0,
            phase,
            position,
            button: Some(button),
            modifiers,
        }
    }

    pub fn move_mouse(position: [f32; 2], modifiers: MouseModifiers) -> Self {
        Self {
            id: 0,
            phase: PointerPhase::Moved,
            position,
            button: None,
            modifiers,
        }
    }
}

/// 单击记录，用于双击识别。
#[derive(Clone, Copy, Debug)]
pub struct ClickRecord {
    pub at: std::time::Instant,
    pub position: [f32; 2],
    pub button: PointerButton,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_match_the_ew_profile() {
        let bindings = MouseBindings::default();
        let none = MouseModifiers::default();
        let shift = MouseModifiers {
            shift: true,
            ..MouseModifiers::default()
        };
        let ctrl = MouseModifiers {
            ctrl: true,
            ..MouseModifiers::default()
        };
        assert_eq!(
            bindings.action_for(PointerButton::Left, none),
            Some(InputAction::Orbit)
        );
        assert_eq!(
            bindings.action_for(PointerButton::Left, shift),
            Some(InputAction::BoxSelect)
        );
        assert_eq!(
            bindings.action_for(PointerButton::Left, ctrl),
            Some(InputAction::Tilt)
        );
        assert_eq!(
            bindings.action_for(PointerButton::Middle, none),
            Some(InputAction::Height)
        );
        assert_eq!(
            bindings.action_for(PointerButton::Right, none),
            Some(InputAction::Zoom)
        );
        assert!(bindings.is_context_trigger(PointerButton::Right, none));
        assert!(!bindings.is_context_trigger(PointerButton::Left, none));
    }

    #[test]
    fn modifier_matching_is_exact() {
        let bindings = MouseBindings::default();
        let ctrl_shift = MouseModifiers {
            ctrl: true,
            shift: true,
            ..MouseModifiers::default()
        };
        assert_eq!(bindings.action_for(PointerButton::Left, ctrl_shift), None);
        assert_ne!(
            bindings.action_for(PointerButton::Left, MouseModifiers::default()),
            bindings.action_for(
                PointerButton::Left,
                MouseModifiers {
                    ctrl: true,
                    ..MouseModifiers::default()
                }
            )
        );
    }
}
