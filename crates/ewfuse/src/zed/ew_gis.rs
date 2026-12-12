//! EW GIS viewer embedded in the workspace's left dock panel.
//!
//! `ew_gis` (`crates/fundamental/ew_gis`) is a library whose
//! [`ew_gis::viewer::Viewer`] renders headless into an offscreen target and
//! reads the frame back. This module is the host:
//!
//! * [`renderer`] owns a `Viewer` on a dedicated OS thread. It creates the
//!   wgpu device, renders, and publishes finished frames over a capacity-1
//!   channel. Nothing on that thread touches GPUI, and nothing on the GPUI
//!   thread blocks on the GPU.
//! * [`EwGisView`] below is the GPUI view: it turns the newest frame into a
//!   `RenderImage`, shows it, forwards the mouse and keyboard to the viewer,
//!   and asks the renderer for a new frame size when the window resizes.
//!
//! There is no separate process and no `ew_gis.exe`: the dock panel is the
//! only viewer entry point. The former standalone Help window was removed.
//!
//! # Why the renderer is on its own thread
//!
//! The offscreen readback is blocking: `copy_texture_to_buffer` →
//! `map_async` → `device.poll(wait_indefinitely)`. It must not run on a GPUI
//! executor thread, where blocking stalls every other window. The thread is
//! therefore a plain OS thread, and the window only ever sees finished bytes.
//!
//! # Frame pacing
//!
//! The render thread renders at most one frame every 16 ms and only when the
//! window has collected the previous one, so a minimised or unfocused window
//! idles instead of spinning. GPUI is notified from a background task when a
//! frame has actually arrived; it never repaints for nothing.
//!
//! # Failure
//!
//! A viewer that cannot start (no GPU, a driver that refuses another wgpu
//! device) leaves the window showing the error text. A panic in the render
//! thread is contained to that thread. Neither path takes the editor down —
//! which matters on Windows, where a panic raised while handling a window
//! message becomes `process::abort()` in a debug build.

mod renderer;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ew_gis::input::{MouseModifiers, PointerEvent, PointerPhase};
use ew_gis::menu::{
    CommandId, CommandTarget, MenuIcon, MenuModifiers, MenuNode, MenuNodeKind, MenuProvider,
    ResolvedMenu,
};
#[cfg(test)]
use ew_gis::menu::{MenuPointer, MenuTarget};
use ew_gis::screenshot::FrameRgba;
use ew_gis::viewer::{PointerButton, ViewerKey};
use ew_gis_control::{
    ControlConfig, ControlNode, ControlNodeKey, ControlNodeKind, ControlTree, NodeVisibility,
};
use futures::channel::mpsc::UnboundedSender;
use gpui::{
    Action, Anchor, AnchoredPositionMode, AnyElement, App, AppContext as _, AsyncWindowContext,
    AvailableSpace, Bounds, ClipboardItem, Context, DismissEvent, Element, Entity, EventEmitter,
    FocusHandle, Focusable, ImageSource, IntoElement, KeyDownEvent, LayoutId, MouseButton,
    ObjectFit, Pixels, Point, Render, RenderImage, ScrollDelta, ScrollStrategy, Size,
    UniformListScrollHandle, WeakEntity, Window, actions, anchored, div, img, prelude::*, px,
    uniform_list,
};
use smallvec::SmallVec;
use ui::{ContextMenu, ContextMenuEntry, ContextMenuSubmenu};
use ui::{IconName, ScrollAxes, ScrollbarStyle, Scrollbars, WithScrollbar};
use workspace::dock::{DockPosition, PanelEvent};
use workspace::{Panel, Workspace};

actions!(ew_gis, [TogglePanel]);

#[cfg(target_os = "windows")]
use ew_gis::gpu::shared::SharedFrame;
use renderer::{FrameFeed, FrameMessage, MenuFeed, MenuMessage, Renderer, ViewerInput};

type HostMenuHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type HostCommandRegistry = Rc<RefCell<HashMap<CommandId, HostMenuHandler>>>;

/// Renderer inputs of every live EW GIS view in this process.
///
/// The element test lab is a separate GPUI window. Keeping only the sender
/// avoids cross-window entity lookup and lets the test lab append preview
/// plots to the integrated dock panel.
static TEST_INPUTS: OnceLock<Mutex<Vec<UnboundedSender<ViewerInput>>>> = OnceLock::new();
static TEST_PENDING: OnceLock<Mutex<Vec<ew_gis::scene::plot::PlotElement>>> = OnceLock::new();

fn test_inputs() -> &'static Mutex<Vec<UnboundedSender<ViewerInput>>> {
    TEST_INPUTS.get_or_init(|| Mutex::new(Vec::new()))
}

fn test_pending() -> &'static Mutex<Vec<ew_gis::scene::plot::PlotElement>> {
    TEST_PENDING.get_or_init(|| Mutex::new(Vec::new()))
}

fn register_test_input(input: &UnboundedSender<ViewerInput>) {
    if let Ok(mut pending) = test_pending().lock() {
        if !pending.is_empty() {
            let elements = std::mem::take(&mut *pending);
            let _ = input.unbounded_send(ViewerInput::AddTestElements {
                elements: Arc::new(elements),
            });
        }
    }
    if let Ok(mut inputs) = test_inputs().lock() {
        inputs.push(input.clone());
    }
}

/// Append preview plots to every live EW GIS view.
pub fn broadcast_test_elements(elements: Vec<ew_gis::scene::plot::PlotElement>) -> usize {
    let Ok(mut inputs) = test_inputs().lock() else {
        return 0;
    };
    if inputs.is_empty() {
        if let Ok(mut pending) = test_pending().lock() {
            pending.extend(elements);
        }
        return 0;
    }
    let elements = Arc::new(elements);
    inputs.retain(|input| {
        input
            .unbounded_send(ViewerInput::AddTestElements {
                elements: elements.clone(),
            })
            .is_ok()
    });
    inputs.len()
}

/// Remove all preview plots from every live EW GIS view.
pub fn broadcast_clear_test_elements() {
    if let Ok(mut pending) = test_pending().lock() {
        pending.clear();
    }
    let Ok(mut inputs) = test_inputs().lock() else {
        return;
    };
    inputs.retain(|input| input.unbounded_send(ViewerInput::ClearTestElements).is_ok());
}

/// Registers the startup override, if any. Called once from `zed::init`.
pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace.register_action(|workspace, _: &TogglePanel, window, cx| {
            workspace.toggle_panel_focus::<EwGisPanel>(window, cx);
        });
    })
    .detach();
}

/// 等待渲染线程完成命中测试的一次右键请求。
struct PendingMenu {
    token: u64,
}

/// GPUI view that shows the newest frame the renderer has published.
fn default_control_height(view_height: f32, top: f32) -> f32 {
    (view_height - top - 8.0).max(180.0)
}

#[derive(Clone, Copy, Debug)]
struct RightPress {
    start_x: f32,
    start_y: f32,
    moved: bool,
}

#[derive(Clone, Copy, Debug)]
enum ControlGesture {
    Move {
        start_x: f32,
        start_y: f32,
        left: f32,
        top: f32,
    },
    Resize {
        start_x: f32,
        start_y: f32,
        width: f32,
        height: f32,
    },
}

pub struct EwGisView {
    /// The frame currently on screen.
    image: Option<Arc<RenderImage>>,
    /// A frame composited straight from the renderer's GPU texture.
    ///
    /// When this is set the window draws the shared texture instead of an
    /// image, which is the zero-copy path: no readback, no atlas upload.
    #[cfg(target_os = "windows")]
    shared: Option<SharedFrame>,
    /// Why the viewer could not start, if it could not.
    error: Option<String>,
    /// The render thread.
    ///
    /// Owned so dropping the view stops the thread — `Renderer::drop` asks it
    /// to stop and joins it, which is what closing the window does. The frame
    /// side is handed to the collector task at startup.
    renderer: Option<Renderer>,
    /// Menu responses from the renderer thread.
    menu_feed: Option<MenuFeed>,
    /// Provider 在渲染线程启动前注册时先缓存，启动后统一发送。
    pending_menu_providers: Vec<Arc<dyn MenuProvider>>,
    /// GPUI 宿主命令表；由菜单项里的 `CommandTarget::Host` 使用。
    host_commands: HostCommandRegistry,
    /// Probe 已发出、等待渲染线程命中的菜单。
    pending_menu: Option<PendingMenu>,
    /// 已解析但尚未在下一帧构建成 GPUI 菜单的树。
    opened_menu: Option<ResolvedMenu>,
    /// 当前显示的 GPUI 右键菜单。
    context_menu: Option<Entity<ContextMenu>>,
    /// Same content, measured without consuming the visible menu's layout.
    measure_menu: Option<Entity<ContextMenu>>,
    menu_anchor: Point<Pixels>,
    /// 最近一次 probe 的 token，用于丢弃过期响应。
    menu_token: u64,
    /// A sender for input events, cloned into each event handler.
    ///
    /// Lock-free and cloneable, so a mouse move never takes a lock the paint
    /// path or the collector task could be holding.
    input: Option<UnboundedSender<ViewerInput>>,
    /// The frame size the window asked the renderer for, in physical pixels.
    /// `(0, 0)` until the first paint starts it.
    requested_size: (u32, u32),
    /// The size of the frame actually on screen.
    ///
    /// The renderer may present a smaller frame than requested — Tier 1 caps
    /// the internal resolution and upscales — so coordinate mapping has to use
    /// what arrived, not what was asked for.
    presented_size: (u32, u32),
    /// Bounds of the painted view in window coordinates (set during prepaint).
    bounds: Option<Bounds<Pixels>>,
    /// Bumped on every bounds change; stale debounce timers compare against it.
    resize_generation: u64,
    /// Last time a frame reached the view; the redraw watchdog reads this.
    last_frame_at: Instant,
    /// Dock panels use the CPU readback path: resizing a shared D3D12 texture
    /// while the host owns a frame is what wedged the window.
    embedded: bool,
    focus_handle: FocusHandle,
    /// Business-id keyed control tree shared by the renderer snapshot feed and
    /// the floating control panel.
    control: Rc<RefCell<ControlTree>>,
    /// The panel can be hidden but never closed.
    control_visible: bool,
    control_left: f32,
    control_top: f32,
    control_width: f32,
    /// `None` follows the viewport height; a resize stores an explicit height.
    control_height: Option<f32>,
    control_gesture: Option<ControlGesture>,
    /// Scroll state for the virtualized control-tree rows.
    control_scroll: UniformListScrollHandle,
    /// Newly added element that should be scrolled into view next render.
    control_scroll_target: Rc<RefCell<Option<ew_gis::scene::plot::BusinessId>>>,
    /// Right-button press shared between menu-click and drag-zoom.
    right_press: Option<RightPress>,
}

impl EwGisView {
    /// Create the viewer. `take_focus` is false when it is embedded in a dock
    /// panel, so loading the panel at startup cannot steal focus from the editor.
    pub(crate) fn new_with_focus(
        window: &mut Window,
        cx: &mut Context<Self>,
        take_focus: bool,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        // Keyboard input (Tab, Delete, Ctrl+Z, Esc) is delivered to the focused
        // element's chain. In the standalone window the viewer takes focus as
        // soon as it exists; a click takes it again.
        if take_focus {
            focus_handle.focus(window, cx);
        }
        Self {
            image: None,
            #[cfg(target_os = "windows")]
            shared: None,
            error: None,
            renderer: None,
            menu_feed: None,
            pending_menu_providers: Vec::new(),
            host_commands: Rc::new(RefCell::new(HashMap::new())),
            pending_menu: None,
            opened_menu: None,
            context_menu: None,
            measure_menu: None,
            menu_anchor: Point::default(),
            menu_token: 0,
            input: None,
            requested_size: (0, 0),
            presented_size: (0, 0),
            bounds: None,
            resize_generation: 0,
            last_frame_at: Instant::now(),
            embedded: !take_focus,
            focus_handle,
            control: Rc::new(RefCell::new(ControlTree::new(ControlConfig::builtin()))),
            control_visible: true,
            control_left: 8.0,
            control_top: 44.0,
            control_width: 340.0,
            control_height: None,
            control_gesture: None,
            control_scroll: UniformListScrollHandle::new(),
            control_scroll_target: Rc::new(RefCell::new(None)),
            right_press: None,
        }
    }

    /// Shared control tree for host-side font-colour, CRUD and batch calls.
    #[allow(dead_code)]
    pub fn control_tree(&self) -> Rc<RefCell<ControlTree>> {
        self.control.clone()
    }

    /// Hide the floating control panel. The panel can never be closed; the
    /// narrow left rail remains available to open it again.
    pub fn hide_control_panel(&mut self) {
        self.control_visible = false;
    }

    pub fn show_control_panel(&mut self) {
        self.control_visible = true;
    }

    fn begin_control_move(&mut self, pointer: Point<Pixels>) {
        self.control_gesture = Some(ControlGesture::Move {
            start_x: pointer.x.as_f32(),
            start_y: pointer.y.as_f32(),
            left: self.control_left,
            top: self.control_top,
        });
    }

    fn begin_control_resize(&mut self, pointer: Point<Pixels>, view_size: Size<Pixels>) {
        let height = self
            .control_height
            .unwrap_or_else(|| default_control_height(view_size.height.as_f32(), self.control_top));
        self.control_gesture = Some(ControlGesture::Resize {
            start_x: pointer.x.as_f32(),
            start_y: pointer.y.as_f32(),
            width: self.control_width,
            height,
        });
    }

    fn update_control_gesture(&mut self, pointer: Point<Pixels>, view_size: Size<Pixels>) {
        let view_width = view_size.width.as_f32();
        let view_height = view_size.height.as_f32();
        let margin = 8.0;
        match self.control_gesture {
            Some(ControlGesture::Move {
                start_x,
                start_y,
                left,
                top,
            }) => {
                let proposed_top = top + pointer.y.as_f32() - start_y;
                let height = self
                    .control_height
                    .unwrap_or_else(|| default_control_height(view_height, proposed_top));
                let max_left = (view_width - self.control_width - margin).max(margin);
                let max_top = (view_height - height - margin).max(margin);
                self.control_left = (left + pointer.x.as_f32() - start_x).clamp(margin, max_left);
                self.control_top = proposed_top.clamp(margin, max_top);
            }
            Some(ControlGesture::Resize {
                start_x,
                start_y,
                width,
                height,
            }) => {
                let max_width = (view_width - self.control_left - margin).max(240.0);
                let max_height = (view_height - self.control_top - margin).max(180.0);
                self.control_width = (width + pointer.x.as_f32() - start_x).clamp(240.0, max_width);
                self.control_height =
                    Some((height + pointer.y.as_f32() - start_y).clamp(180.0, max_height));
            }
            None => {}
        }
    }

    fn end_control_gesture(&mut self) {
        self.control_gesture = None;
    }

    fn send_control_mask(&self) {
        let Some(input) = &self.input else {
            return;
        };
        let mask = self.control.borrow().visibility_mask();
        let _ = input.unbounded_send(ViewerInput::SetBusinessVisibilityMask(Arc::new(mask)));
    }

    fn toggle_control_visibility(&mut self, key: ControlNodeKey, cx: &mut Context<Self>) {
        let changed = {
            let mut control = self.control.borrow_mut();
            let visible = control
                .root()
                .find(&key)
                .map(|node| node.visibility != NodeVisibility::Hidden)
                .unwrap_or(true);
            control.set_node_visibility(&key, !visible).is_ok()
        };
        if changed {
            self.send_control_mask();
            cx.notify();
        }
    }

    fn toggle_control_element(
        &mut self,
        business_id: ew_gis::scene::plot::BusinessId,
        cx: &mut Context<Self>,
    ) {
        {
            let mut control = self.control.borrow_mut();
            control.toggle_visibility(std::slice::from_ref(&business_id));
        }
        self.send_control_mask();
        cx.notify();
    }

    fn toggle_control_expanded(&mut self, key: ControlNodeKey, cx: &mut Context<Self>) {
        self.control.borrow_mut().toggle_expanded(key);
        cx.notify();
    }

    fn render_control_overlay(
        &self,
        view: WeakEntity<Self>,
        view_bounds: Bounds<Pixels>,
        window_size: Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const RAIL_WIDTH: f32 = 34.0;
        const TITLE: &str = "态势元素显隐";

        let view_size = Size {
            width: view_bounds.size.width.min(window_size.width),
            height: view_bounds.size.height.min(window_size.height),
        };
        let view_height = view_size.height.as_f32();
        let height = self
            .control_height
            .unwrap_or_else(|| default_control_height(view_height, self.control_top))
            .min((view_height - self.control_top - 8.0).max(180.0));
        let left = self.control_left;
        let top = self.control_top;
        let width = self.control_width;
        let origin = view_bounds.origin;

        if !self.control_visible {
            let weak = view.clone();
            let vertical = "态\n势\n元\n素\n显\n隐";
            return div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(RAIL_WIDTH))
                .h(px(174.))
                .occlude()
                .rounded_md()
                .bg(gpui::rgba(0x161b24dd))
                .border_1()
                .border_color(gpui::rgba(0xffffff22))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .text_color(gpui::white())
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                        let _ = weak.update(cx, |view, cx| {
                            view.show_control_panel();
                            cx.notify();
                        });
                    },
                )
                .child(div().text_sm().child("▸"))
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .line_height(gpui::relative(1.35))
                        .child(vertical),
                )
                .into_any();
        }

        let rows = {
            let control = self.control.borrow();
            let mut rows = Vec::new();
            collect_control_rows(control.root(), 0, &mut rows, control.expanded_keys());
            rows
        };
        if let Some(target) = self.control_scroll_target.borrow_mut().take()
            && let Some(index) = rows
                .iter()
                .position(|row| row.business_id.as_ref() == Some(&target))
        {
            self.control_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }

        let weak = view.clone();
        let drag_start = {
            let weak = weak.clone();
            move |event: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                let pointer = gpui::point(event.position.x - origin.x, event.position.y - origin.y);
                let _ = weak.update(cx, |view, cx| {
                    view.begin_control_move(pointer);
                    cx.notify();
                });
            }
        };
        let resize_start = {
            let weak = weak.clone();
            move |event: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                let pointer = gpui::point(event.position.x - origin.x, event.position.y - origin.y);
                let _ = weak.update(cx, |view, cx| {
                    view.begin_control_resize(pointer, view_size);
                    cx.notify();
                });
            }
        };
        let collapse_tree = {
            let weak = weak.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |view, cx| {
                    view.control.borrow_mut().collapse_all();
                    cx.notify();
                });
            }
        };
        let hide = {
            let weak = weak.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |view, cx| {
                    view.hide_control_panel();
                    cx.notify();
                });
            }
        };
        let show_all = {
            let weak = weak.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |view, cx| {
                    view.control.borrow_mut().show_all();
                    view.send_control_mask();
                    cx.notify();
                });
            }
        };
        let hide_all = {
            let weak = weak.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |view, cx| {
                    view.control.borrow_mut().hide_all();
                    view.send_control_mask();
                    cx.notify();
                });
            }
        };

        let tree_content: AnyElement = if rows.is_empty() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .text_color(gpui::rgba(0xFFFFFF66))
                .child(div().text_sm().child("无态势元素"))
                .into_any()
        } else {
            let rows = rows;
            let weak = weak.clone();
            let scroll_handle = self.control_scroll.clone();
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(
                    uniform_list(
                        "ew-gis-control-tree-list",
                        rows.len(),
                        move |range, _, _| {
                            range
                                .filter_map(|index| rows.get(index).cloned())
                                .map(|row| render_control_row(row, &weak))
                                .collect::<Vec<_>>()
                        },
                    )
                    .size_full()
                    .track_scroll(&scroll_handle),
                )
                .custom_scrollbars(
                    Scrollbars::always_visible(ScrollAxes::Vertical)
                        .tracked_scroll_handle(&scroll_handle)
                        .style(ScrollbarStyle::Editor),
                    window,
                    cx,
                )
                .into_any()
        };

        let panel = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .occlude()
            .relative()
            .rounded_md()
            .border_1()
            .border_color(gpui::rgba(0xffffff26))
            .bg(gpui::rgba(0x161b24dd))
            .text_color(gpui::white())
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(gpui::rgba(0xffffff1a))
                    .child(
                        div()
                            .id("control-drag-handle")
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, drag_start)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .rounded_full()
                                            .bg(gpui::rgba(0x5aa9ffcc)),
                                    )
                                    .child(div().text_sm().child(TITLE)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .id("control-show-all")
                                    .px_1()
                                    .py_0()
                                    .rounded_md()
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(gpui::rgba(0xffffff18)))
                                    .on_mouse_down(MouseButton::Left, show_all)
                                    .child("全显"),
                            )
                            .child(
                                div()
                                    .id("control-hide-all")
                                    .px_1()
                                    .py_0()
                                    .rounded_md()
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(gpui::rgba(0xffffff18)))
                                    .on_mouse_down(MouseButton::Left, hide_all)
                                    .child("全隐"),
                            )
                            .child(
                                div()
                                    .id("control-collapse-tree")
                                    .px_1()
                                    .py_0()
                                    .rounded_md()
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(gpui::rgba(0xffffff18)))
                                    .on_mouse_down(MouseButton::Left, collapse_tree)
                                    .child("折叠"),
                            )
                            .child(
                                div()
                                    .id("control-hide-panel")
                                    .px_1()
                                    .py_0()
                                    .rounded_md()
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(gpui::rgba(0xffffff18)))
                                    .on_mouse_down(MouseButton::Left, hide)
                                    .child("收起"),
                            ),
                    ),
            )
            .child(tree_content)
            .child(
                div()
                    .id("control-resize-handle")
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .w(px(14.))
                    .h(px(14.))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, resize_start)
                    .child(
                        div()
                            .absolute()
                            .right(px(3.))
                            .bottom(px(3.))
                            .w(px(8.))
                            .h(px(8.))
                            .border_r_2()
                            .border_b_2()
                            .border_color(gpui::rgba(0xffffff55)),
                    ),
            );

        let mut root = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .right(px(0.))
            .bottom(px(0.))
            .child(panel);
        if self.control_gesture.is_some() {
            let move_weak = view.clone();
            let up_weak = view.clone();
            root = root.child(
                div()
                    .id("ew-gis-control-gesture-layer")
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .occlude()
                    .bg(gpui::rgba(0x00000001))
                    .on_mouse_move(
                        move |event: &gpui::MouseMoveEvent, _: &mut Window, cx: &mut App| {
                            let pointer = gpui::point(
                                event.position.x - origin.x,
                                event.position.y - origin.y,
                            );
                            let _ = move_weak.update(cx, |view, cx| {
                                view.update_control_gesture(pointer, view_size);
                                cx.notify();
                            });
                        },
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        move |_: &gpui::MouseUpEvent, _: &mut Window, cx: &mut App| {
                            let _ = up_weak.update(cx, |view, cx| {
                                view.end_control_gesture();
                                cx.notify();
                            });
                        },
                    ),
            );
        }
        root.into_any()
    }

    /// 把异步 probe 结果构建成 GPUI ContextMenu，并订阅 dismiss。
    fn prepare_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(resolved) = self.opened_menu.take() else {
            return;
        };
        if resolved.is_empty() {
            return;
        }
        let token = self
            .pending_menu
            .take()
            .map(|pending| pending.token)
            .unwrap_or(0);
        let measure_menu = build_context_menu(
            resolved.clone(),
            self.input.clone(),
            token,
            self.host_commands.clone(),
            window,
            cx,
        );
        let menu = build_context_menu(
            resolved,
            self.input.clone(),
            token,
            self.host_commands.clone(),
            window,
            cx,
        );
        let weak = cx.entity().downgrade();
        let menu_for_dismiss = menu.clone();
        window
            .subscribe(
                &menu_for_dismiss,
                cx,
                move |_menu, _: &DismissEvent, window, cx| {
                    let _ = weak.update(cx, |view, cx| {
                        view.context_menu = None;
                        view.measure_menu = None;
                        view.pending_menu = None;
                        view.opened_menu = None;
                        view.focus_handle.focus(window, cx);
                        cx.notify();
                    });
                },
            )
            .detach();
        let focus = menu.focus_handle(cx);
        window.on_next_frame(move |window, _cx| {
            window.on_next_frame(move |window, cx| {
                window.focus(&focus, cx);
            });
        });
        self.context_menu = Some(menu);
        self.measure_menu = Some(measure_menu);
        cx.notify();
    }

    #[allow(dead_code)]
    /// 注册一个右键菜单 provider。
    ///
    /// 渲染线程已经启动时通过 input 通道发送；尚未启动时先缓存，等
    /// `ensure_renderer` 创建 viewer 后统一注入。provider 本身运行在渲染
    /// 线程，不能持有 GPUI 实体。
    pub fn register_menu_provider(&mut self, provider: Arc<dyn MenuProvider>) {
        if let Some(input) = &self.input {
            let _ = input.unbounded_send(ViewerInput::RegisterMenuProvider(provider));
        } else {
            self.pending_menu_providers.push(provider);
        }
    }

    #[allow(dead_code)]
    /// 设置宿主菜单能力；用于让业务 provider 控制菜单项启用状态。
    pub fn set_menu_capability(&mut self, name: impl Into<String>, enabled: bool) {
        if let Some(input) = &self.input {
            let _ = input.unbounded_send(ViewerInput::SetMenuCapability {
                name: name.into(),
                enabled,
            });
        }
    }

    #[allow(dead_code)]
    /// 注册一个 GPUI 宿主菜单命令。
    ///
    /// 菜单 provider 只需提交 `CommandTarget::Host("...")`，点击时由这里的
    /// handler 执行；handler 可以打开对话框、面板或调用 Zed action。
    pub fn register_host_command(
        &mut self,
        id: impl Into<CommandId>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) {
        self.host_commands
            .borrow_mut()
            .insert(id.into(), Rc::new(handler));
    }

    /// Start the renderer and its frame-collection task, once.
    fn ensure_renderer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.renderer.is_some() {
            return;
        }

        let (width, height) = self.frame_size(window);
        self.requested_size = (width, height);
        let (renderer, feed, menu_feed) = Renderer::start_with(width, height, !self.embedded);
        self.input = Some(renderer.input());
        if let Some(input) = &self.input {
            register_test_input(input);
        }
        self.renderer = Some(renderer);
        self.menu_feed = Some(menu_feed);
        for provider in self.pending_menu_providers.drain(..) {
            if let Some(input) = &self.input {
                let _ = input.unbounded_send(ViewerInput::RegisterMenuProvider(provider));
            }
        }
        log::info!("[ew-gis] starting the headless viewer at {width}x{height}");

        // Spawned through the entity, so the task receives an `AsyncApp` it can
        // use to touch the view. It runs on GPUI's foreground executor, awaits
        // frames instead of polling for them, and never touches a window, so it
        // cannot block a paint.
        cx.spawn(async move |view, cx| collect_frames(view, feed, cx).await)
            .detach();
        if let Some(menu_feed) = self.menu_feed.take() {
            cx.spawn(async move |view, cx| collect_menus(view, menu_feed, cx).await)
                .detach();
        }

        // The shared-texture handshake is paced by the host's paint. If a
        // resize or a busy frame leaves the host holding the last frame, the
        // renderer stops publishing and the window has nothing to repaint;
        // a slow watchdog repaint breaks that cycle instead of wedging.
        cx.spawn_in(window, async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let alive = view
                    .update(cx, |view, cx| {
                        if view.last_frame_at.elapsed() >= Duration::from_millis(200) {
                            view.last_frame_at = Instant::now();
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Ask the renderer to resize once the user stops dragging.
    ///
    /// Sending a resize for every mouse move made the render thread tear down
    /// and rebuild its GPU targets dozens of times a second, which froze the
    /// window and flashed between the old and new frames. The panel keeps
    /// showing the old frame (letterboxed) while the timer runs; only the last
    /// size of a drag is sent.
    fn schedule_resize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resize_generation = self.resize_generation.wrapping_add(1);
        let generation = self.resize_generation;
        cx.spawn_in(window, async move |view, cx| {
            loop {
                cx.background_executor().timer(RESIZE_DEBOUNCE).await;
                // A dock splitter drag keeps the left button down while the
                // bounds change. Resizing GPU targets mid-gesture is what
                // wedged the window, so wait for the release first.
                if !left_mouse_button_down() {
                    break;
                }
            }
            view.update_in(cx, |view, window, _cx| {
                if view.resize_generation == generation {
                    let size = view
                        .bounds
                        .map(|bounds| bounds.size)
                        .unwrap_or_else(|| window.viewport_size());
                    view.sync_frame_size_to(size, window);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The size actually available to the viewer, in logical pixels.
    ///
    /// In a dock panel this is the panel's rectangle, not the whole window;
    /// using the window here is what made a resized panel stretch the map.
    fn current_view_size(&self, window: &Window) -> Size<Pixels> {
        self.bounds
            .map(|bounds| bounds.size)
            .filter(|size| size.width > Pixels::ZERO && size.height > Pixels::ZERO)
            .unwrap_or_else(|| window.viewport_size())
    }

    fn frame_size(&self, window: &Window) -> (u32, u32) {
        device_frame_size(self.current_view_size(window), window.scale_factor())
    }

    fn sync_frame_size_to(&mut self, size: Size<Pixels>, window: &Window) {
        let wanted = device_frame_size(size, window.scale_factor());
        if wanted == self.requested_size {
            return;
        }
        self.requested_size = wanted;
        if let Some(input) = self.input.as_ref() {
            let _ = input.unbounded_send(ViewerInput::Resize {
                width: wanted.0,
                height: wanted.1,
            });
        }
    }

    fn observe_bounds(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.bounds;
        self.bounds = Some(bounds);
        match previous {
            // First paint: match the panel immediately instead of flashing a
            // frame rendered at the whole window's size.
            None => self.sync_frame_size_to(bounds.size, window),
            Some(previous) if previous.size != bounds.size => {
                self.schedule_resize(window, cx);
            }
            Some(_) => {}
        }
    }
}

/// Take frames as the render thread publishes them, until the window goes
/// away.
///
/// Awaiting the channel rather than polling it means a frame is shown the
/// moment it arrives and an idle window costs nothing: no timer wakes the
/// foreground executor between frames.
///
/// `WeakEntity::upgrade` returning `None` is the exit condition: it means the
/// window was closed and the `Renderer` dropped, which also stops the render
/// thread and end-of-streams the feed.
/// Paint an already-built context menu above the map.
///
/// `ContextMenu` is created after an async renderer probe, so we cannot use
/// Panel-local origin for a context menu anchored at a pointer.
fn menu_origin(
    click: Point<Pixels>,
    panel: Size<Pixels>,
    menu: Size<Pixels>,
    margin: f32,
) -> Point<Pixels> {
    let panel_width = panel.width.as_f32();
    let panel_height = panel.height.as_f32();
    let menu_width = menu.width.as_f32();
    let menu_height = menu.height.as_f32();
    let mut left = click.x.as_f32();
    let mut top = click.y.as_f32();
    if left + menu_width + margin > panel_width {
        left -= menu_width;
    }
    if top + menu_height + margin > panel_height {
        top -= menu_height;
    }
    let max_left = (panel_width - menu_width - margin).max(margin);
    let max_top = (panel_height - menu_height - margin).max(margin);
    gpui::point(
        px(left.clamp(margin, max_left)),
        px(top.clamp(margin, max_top)),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlRowKind {
    Field,
    Value,
    Element,
}

#[derive(Clone)]
struct ControlRowView {
    key: ControlNodeKey,
    kind: ControlRowKind,
    label: String,
    depth: usize,
    visibility: NodeVisibility,
    has_children: bool,
    expanded: bool,
    business_id: Option<ew_gis::scene::plot::BusinessId>,
    font_color: Option<ew_gis_control::FontColor>,
}

fn collect_control_rows(
    node: &ControlNode,
    depth: usize,
    rows: &mut Vec<ControlRowView>,
    expanded: &HashSet<ControlNodeKey>,
) {
    let is_root = matches!(node.kind, ControlNodeKind::Root);
    if !is_root {
        rows.push(ControlRowView {
            key: node.key.clone(),
            kind: match node.kind {
                ControlNodeKind::Field { .. } => ControlRowKind::Field,
                ControlNodeKind::Value { .. } => ControlRowKind::Value,
                ControlNodeKind::Element { .. } => ControlRowKind::Element,
                ControlNodeKind::Root => ControlRowKind::Value,
            },
            label: node.label.clone(),
            depth,
            visibility: node.visibility,
            has_children: !node.children.is_empty(),
            expanded: expanded.contains(&node.key),
            business_id: node.key.business_id().cloned(),
            font_color: node.font_color,
        });
    }
    let open = is_root || expanded.contains(&node.key);
    if open {
        for child in &node.children {
            collect_control_rows(child, depth + 1, rows, expanded);
        }
    }
}

fn control_text_color(color: Option<ew_gis_control::FontColor>) -> gpui::Rgba {
    let Some(color) = color else {
        return gpui::rgba(0xFFFFFFFF);
    };
    let [r, g, b, a] = color.to_array();
    gpui::rgba(
        ((r.clamp(0.0, 1.0) * 255.0) as u32) << 24
            | ((g.clamp(0.0, 1.0) * 255.0) as u32) << 16
            | ((b.clamp(0.0, 1.0) * 255.0) as u32) << 8
            | (a.clamp(0.0, 1.0) * 255.0) as u32,
    )
}

fn render_control_row(row: ControlRowView, weak: &WeakEntity<EwGisView>) -> AnyElement {
    let key = row.key.clone();
    let expanded = row.expanded;
    let has_children = row.has_children;
    let business_id = row.business_id.clone();
    let visibility = row.visibility;
    let toggle_expand = {
        let weak = weak.clone();
        let key = key.clone();
        move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |view, cx| {
                view.toggle_control_expanded(key.clone(), cx);
            });
        }
    };
    let toggle_visibility = {
        let weak = weak.clone();
        let key = key.clone();
        let business_id = business_id.clone();
        move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |view, cx| {
                if let Some(business_id) = business_id.clone() {
                    view.toggle_control_element(business_id, cx);
                } else {
                    view.toggle_control_visibility(key.clone(), cx);
                }
            });
        }
    };
    let arrow = if has_children {
        if expanded { "▾" } else { "▸" }
    } else {
        " "
    };

    let is_field = row.kind == ControlRowKind::Field;
    let checked = visibility != NodeVisibility::Hidden;
    let mixed = visibility == NodeVisibility::Mixed;
    let label_color = if row.font_color.is_some() {
        control_text_color(row.font_color)
    } else if is_field {
        gpui::rgba(0x9CC7FFff)
    } else {
        gpui::rgba(0xE8EDF5ff)
    };
    let box_border = if checked {
        gpui::rgba(0x5AA9FFcc)
    } else {
        gpui::rgba(0xFFFFFF55)
    };
    let box_bg = if checked {
        gpui::rgba(0x2D6FB8ee)
    } else {
        gpui::rgba(0x00000000)
    };
    let mark = if mixed {
        "–"
    } else if checked {
        "✓"
    } else {
        ""
    };

    div()
        .h(px(24.))
        .mx_1()
        .rounded_sm()
        .flex()
        .items_center()
        .gap_1()
        .pl(px(4. + row.depth as f32 * 14.))
        .pr_1()
        .cursor_pointer()
        .when(is_field, |this| this.bg(gpui::rgba(0xFFFFFF0A)))
        .hover(|style| style.bg(gpui::rgba(0xFFFFFF14)))
        .child(
            div()
                .w(px(14.))
                .h(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(gpui::rgba(0xFFFFFF88))
                .on_mouse_down(MouseButton::Left, toggle_expand)
                .child(arrow),
        )
        .child(
            div()
                .w(px(16.))
                .h(px(16.))
                .flex_none()
                .rounded_sm()
                .border_1()
                .border_color(box_border)
                .bg(box_bg)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(gpui::rgba(0xFFFFFFff))
                .on_mouse_down(MouseButton::Left, toggle_visibility)
                .child(mark),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .when(is_field, |this| {
                    this.font_weight(gpui::FontWeight::SEMIBOLD)
                })
                .text_color(label_color)
                .child(row.label),
        )
        .into_any()
}

/// `right_click_menu`'s own right-click trigger. This small element mirrors
/// its layout/paint contract: request the deferred anchored menu as part of
/// this layer, then paint it after the normal map contents.
struct MenuLayer {
    id: gpui::ElementId,
    menu: Entity<ContextMenu>,
    measure_menu: Entity<ContextMenu>,
    /// Stable panel-local anchor captured on right-mouse-down.
    position: Point<Pixels>,
    /// Panel origin in window coordinates.
    panel_origin: Point<Pixels>,
    /// Visible EW GIS area used for right/bottom flipping.
    panel_size: Size<Pixels>,
}

impl Element for MenuLayer {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // `position` was captured on right-mouse-down. It must stay fixed for
        // the lifetime of this menu; reading the live mouse position here is
        // what made the popup follow cursor movement.
        //
        // Measure a zero-origin copy first. The real menu width/height depends
        // on the entries, so hard-coded clamps cannot keep it inside the panel
        // (they previously made every click below y=420 open at y=420).
        // `anchored` measures the real content during prepaint and flips to
        // the other corner when it would cross the window edge. This avoids
        // trying to measure a deferred menu from `request_layout`, whose
        // layout bounds are always zero.
        let margin = 8.0;
        let mut probe = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .child(div().occlude().child(self.measure_menu.clone()))
            .into_any();
        let menu_size = probe.layout_as_root(
            Size {
                width: AvailableSpace::Definite(self.panel_size.width),
                height: AvailableSpace::Definite(self.panel_size.height),
            },
            window,
            cx,
        );
        let origin = menu_origin(self.position, self.panel_size, menu_size, margin);
        let window_origin = gpui::point(
            self.panel_origin.x + origin.x,
            self.panel_origin.y + origin.y,
        );
        let mut menu = anchored()
            .position_mode(AnchoredPositionMode::Window)
            .position(window_origin)
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(8.0))
            .child(self.menu.clone())
            .into_any();
        let menu_layout = menu.request_layout(window, cx);
        let mut style = gpui::Style::default();
        style.position = gpui::Position::Absolute;
        style.inset.left = px(0.).into();
        style.inset.top = px(0.).into();
        style.size.width = gpui::relative(1.).into();
        style.size.height = gpui::relative(1.).into();
        let layout = window.request_layout(style, [menu_layout], cx);
        (layout, Some(menu))
    }

    fn prepaint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(menu) = request_layout.as_mut() {
            menu.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(mut menu) = request_layout.take() {
            menu.paint(window, cx);
        }
    }
}

async fn collect_frames(view: WeakEntity<EwGisView>, mut feed: FrameFeed, cx: &mut gpui::AsyncApp) {
    while let Some(message) = feed.next().await {
        let previous = view.update(cx, |view, cx| {
            let previous = view.image.take();
            match message {
                FrameMessage::Frame(frame) => {
                    view.last_frame_at = Instant::now();
                    view.presented_size = (frame.width, frame.height);
                    view.image = Some(frame_to_render_image(frame));
                    view.error = None;
                    #[cfg(target_os = "windows")]
                    {
                        view.shared = None;
                    }
                }
                #[cfg(target_os = "windows")]
                FrameMessage::Shared(frame) => {
                    view.last_frame_at = Instant::now();
                    view.presented_size = (frame.width, frame.height);
                    view.shared = Some(frame);
                    view.error = None;
                }
                FrameMessage::Error(error) => view.error = Some(error),
            }
            cx.notify();
            previous
        });
        let Ok(previous) = previous else {
            return;
        };

        // gpui keys its sprite atlas by `RenderImage` id and only frees a tile
        // through `drop_image`; a frame that is merely replaced leaks its tile,
        // which at 1280x720 is 3.7 MB per frame. Releasing the previous frame
        // here keeps the atlas at one tile per window.
        if let Some(previous) = previous {
            cx.update(|cx| cx.drop_image(previous, None));
        }
    }
}

async fn collect_menus(view: WeakEntity<EwGisView>, mut feed: MenuFeed, cx: &mut gpui::AsyncApp) {
    while let Some(message) = feed.next().await {
        let _ = view.update(cx, |view, cx| match message {
            MenuMessage::Opened { token, menu } => {
                let matches_pending = view
                    .pending_menu
                    .as_ref()
                    .is_some_and(|pending| pending.token == token);
                if matches_pending {
                    view.pending_menu = None;
                    view.opened_menu = Some(menu);
                    cx.notify();
                }
            }
            MenuMessage::CommandFinished { token, result } => {
                if let Err(error) = result {
                    log::warn!("[ew-gis] menu command {token} failed: {error}");
                }
            }
            MenuMessage::Invalidated { token, revision } => {
                if view.menu_token == token {
                    log::debug!("[ew-gis] menu invalidated at revision {revision}");
                    view.context_menu = None;
                    view.pending_menu = None;
                    view.opened_menu = None;
                    cx.notify();
                }
            }
            MenuMessage::ControlElements(elements) => {
                let previous: HashSet<_> = view
                    .control
                    .borrow()
                    .elements()
                    .map(|element| element.business_id.clone())
                    .collect();
                view.control.borrow_mut().sync_from_gis(&elements);
                if let Some(added) = elements
                    .iter()
                    .rev()
                    .find(|element| !previous.contains(&element.business_id))
                {
                    *view.control_scroll_target.borrow_mut() = Some(added.business_id.clone());
                }
                view.send_control_mask();
                cx.notify();
            }
        });
    }
}

/// 把 UI 无关的 `ResolvedMenu` 映射成 Zed 的 GPUI ContextMenu。
fn build_context_menu(
    resolved: ResolvedMenu,
    input: Option<UnboundedSender<ViewerInput>>,
    token: u64,
    host_commands: HostCommandRegistry,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ContextMenu> {
    let tree = Arc::new(resolved);
    let keep_open = tree.root.iter().any(node_keeps_open);
    let root = Arc::new(tree.root.clone());
    let tree_for_build = tree.clone();
    let input_for_build = input.clone();
    let host_for_build = host_commands.clone();
    if keep_open {
        // The entry-level API has no per-item keep-open flag; a persistent
        // menu is the closest GPUI primitive and keeps all commands open.
        ContextMenu::build_persistent(window, cx, move |menu, _window, _cx| {
            add_menu_nodes(
                menu,
                &root,
                tree_for_build.clone(),
                input_for_build.clone(),
                token,
                host_for_build.clone(),
            )
        })
    } else {
        ContextMenu::build(window, cx, move |menu, _window, _cx| {
            add_menu_nodes(
                menu,
                &root,
                tree_for_build.clone(),
                input_for_build.clone(),
                token,
                host_for_build.clone(),
            )
        })
    }
}

/// Whether any action/toggle in this menu asks to stay open.
fn node_keeps_open(node: &MenuNode) -> bool {
    match &node.kind {
        MenuNodeKind::ActionWithOptions { keep_open, .. } => *keep_open,
        MenuNodeKind::Toggle { keep_open, .. } => *keep_open,
        MenuNodeKind::Radio { .. } => true,
        MenuNodeKind::Submenu(children) => children.iter().any(node_keeps_open),
        _ => false,
    }
}

/// Map a domain-agnostic icon name to a GPUI icon when known.
fn menu_icon(icon: Option<&MenuIcon>) -> Option<IconName> {
    let Some(MenuIcon::Named(name)) = icon else {
        return None;
    };
    Some(match name.as_str() {
        "trash" | "delete" => IconName::Trash,
        "copy" => IconName::Copy,
        "plus" | "add" => IconName::Plus,
        "minus" => IconName::SquareMinus,
        "settings" => IconName::Settings,
        "check" => IconName::Check,
        "close" => IconName::Close,
        "arrow-up" => IconName::ArrowUp,
        "arrow-down" => IconName::ArrowDown,
        "arrow-left" => IconName::ArrowLeft,
        "arrow-right" => IconName::ArrowRight,
        _ => return None,
    })
}

/// Display a shortcut next to the label; GPUI's entry API has no end slot.
fn menu_label(node: &MenuNode) -> String {
    match &node.shortcut {
        Some(shortcut) => format!("{}    {}", node.label, shortcut.0),
        None => node.label.clone(),
    }
}

fn add_menu_nodes(
    mut menu: ContextMenu,
    nodes: &[MenuNode],
    tree: Arc<ResolvedMenu>,
    input: Option<UnboundedSender<ViewerInput>>,
    token: u64,
    host_commands: HostCommandRegistry,
) -> ContextMenu {
    for node in nodes {
        match &node.kind {
            MenuNodeKind::Separator => {
                menu = menu.separator();
            }
            MenuNodeKind::Header => {
                menu = menu.header(node.label.clone());
            }
            MenuNodeKind::Action(command) | MenuNodeKind::ActionWithOptions { command, .. } => {
                let entry = action_entry(
                    node,
                    command,
                    &tree,
                    input.clone(),
                    token,
                    host_commands.clone(),
                    false,
                    false,
                );
                menu = menu.item(entry);
            }
            MenuNodeKind::Toggle {
                command,
                checked,
                keep_open,
            } => {
                let entry = action_entry(
                    node,
                    command,
                    &tree,
                    input.clone(),
                    token,
                    host_commands.clone(),
                    *checked,
                    *keep_open,
                );
                menu = menu.item(entry);
            }
            MenuNodeKind::Radio {
                command, checked, ..
            } => {
                let entry = action_entry(
                    node,
                    command,
                    &tree,
                    input.clone(),
                    token,
                    host_commands.clone(),
                    *checked,
                    true,
                );
                menu = menu.item(entry);
            }
            MenuNodeKind::Submenu(children) => {
                let children = Arc::new(children.clone());
                let tree = tree.clone();
                let input = input.clone();
                let host_commands = host_commands.clone();
                let mut submenu =
                    ContextMenuSubmenu::new(menu_label(node), move |menu, _window, _cx| {
                        add_menu_nodes(
                            menu,
                            &children,
                            tree.clone(),
                            input.clone(),
                            token,
                            host_commands.clone(),
                        )
                    })
                    .disabled(!node.enabled);
                if let Some(icon) = menu_icon(node.icon.as_ref()) {
                    submenu = submenu.icon(icon);
                }
                menu = menu.item(submenu);
            }
            MenuNodeKind::LazySubmenu(lazy) => {
                let lazy = lazy.clone();
                let tree = tree.clone();
                let input = input.clone();
                let host_commands = host_commands.clone();
                let mut submenu =
                    ContextMenuSubmenu::new(menu_label(node), move |menu, _window, _cx| {
                        let children = lazy.load();
                        add_menu_nodes(
                            menu,
                            &children,
                            tree.clone(),
                            input.clone(),
                            token,
                            host_commands.clone(),
                        )
                    })
                    .disabled(!node.enabled);
                if let Some(icon) = menu_icon(node.icon.as_ref()) {
                    submenu = submenu.icon(icon);
                }
                menu = menu.item(submenu);
            }
            MenuNodeKind::Custom { .. } => {
                let entry = ContextMenuEntry::new(node.label.clone()).disabled(true);
                menu = menu.item(entry);
            }
        }
    }
    menu
}

fn action_entry(
    node: &MenuNode,
    command: &CommandTarget,
    tree: &Arc<ResolvedMenu>,
    input: Option<UnboundedSender<ViewerInput>>,
    token: u64,
    host_commands: HostCommandRegistry,
    checked: bool,
    _keep_open: bool,
) -> ContextMenuEntry {
    let mut entry = ContextMenuEntry::new(menu_label(node)).disabled(!node.enabled);
    if let Some(icon) = menu_icon(node.icon.as_ref()) {
        entry = entry.icon(icon);
    }
    if checked {
        entry = entry.toggleable(ui::IconPosition::Start, true);
    }

    match command {
        CommandTarget::Plot(command) if node.enabled => {
            let command = command.clone();
            let input = input.clone();
            let tree = tree.clone();
            entry = entry.handler(move |_window, _cx| {
                if let Some(input) = &input {
                    let _ = input.unbounded_send(ViewerInput::MenuCommand {
                        token,
                        command: command.clone(),
                        target: tree.target.clone(),
                        selection: tree.selection.clone(),
                        pointer: tree.pointer,
                    });
                }
            });
        }
        CommandTarget::Host(command) if node.enabled => {
            if let Some(handler) = host_commands.borrow().get(command).cloned() {
                entry = entry.handler(move |window, cx| handler(window, cx));
            } else if command.as_str() == "host.copy_coordinates" {
                let pointer = tree.pointer;
                entry = entry.handler(move |_window, cx| {
                    if let Some([lon, lat]) = pointer.lonlat {
                        cx.write_to_clipboard(ClipboardItem::new_string(format!(
                            "{lon:.6},{lat:.6}"
                        )));
                    }
                });
            } else {
                entry = entry.disabled(true);
            }
        }
        _ => {
            entry = entry.disabled(true);
        }
    }
    entry
}

impl Focusable for EwGisView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for EwGisView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_renderer(window, cx);
        self.prepare_context_menu(window, cx);

        let image = self.image.clone();
        let error = self.error.clone();
        // Every listener below is a `Fn`, not a `FnMut`, and none of them may
        // borrow the view: input is a side effect on the renderer, which lives
        // behind an `Arc`. Cloning the handle keeps `Render` free to hand the
        // callbacks to GPUI, and keeps a mouse move from marking the view
        // changed (and so repainting) — the frame collector is what notifies.
        let input = self.input.clone();
        let focus_handle = self.focus_handle.clone();
        let frame = self.presented_size;
        let scale = window.scale_factor();
        let view_bounds = self.bounds.unwrap_or(Bounds {
            origin: Point::default(),
            size: window.viewport_size(),
        });
        let fitted = fitted_size(view_bounds.size, frame);
        let view_weak = cx.entity().downgrade();

        #[cfg(target_os = "windows")]
        let shared = self.shared;
        #[cfg(not(target_os = "windows"))]
        let shared: Option<()> = None;

        let content = match (image, error, shared) {
            #[cfg(target_os = "windows")]
            (_, _, Some(shared)) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div().flex_none().w(fitted.width).h(fitted.height).child(
                        gpui::surface(gpui::ExternalSurface {
                            texture: shared.texture,
                            fence: shared.fence,
                            ack_fence: shared.ack_fence,
                            fence_value: shared.fence_value,
                            generation: shared.generation,
                        })
                        .size_full(),
                    ),
                )
                .into_any_element(),
            (Some(image), _, _) => div()
                .size_full()
                .child(
                    img(ImageSource::Render(image))
                        .object_fit(ObjectFit::Cover)
                        .size_full(),
                )
                .into_any_element(),
            (None, Some(error), _) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(gpui::white())
                .child(format!("EW GIS could not start: {error}"))
                .into_any_element(),
            (None, None, _) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(gpui::white())
                .child("Loading EW GIS…")
                .into_any_element(),
        };

        div()
            .relative()
            .size_full()
            .bg(gpui::black())
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .track_focus(&self.focus_handle)
            .on_children_prepainted(cx.processor(
                |view: &mut EwGisView, children: Vec<Bounds<Pixels>>, window, cx| {
                    if let Some(bounds) = children.first().copied() {
                        view.observe_bounds(bounds, window, cx);
                    }
                },
            ))
            .child(content)
            .child(self.render_control_overlay(
                view_weak.clone(),
                view_bounds,
                window.viewport_size(),
                window,
                cx,
            ))
            .when_some(self.context_menu.clone(), |root, menu| {
                let measure_menu = self.measure_menu.clone().unwrap_or_else(|| menu.clone());
                root.child(MenuLayer {
                    id: "ew-gis-menu-layer".into(),
                    menu,
                    measure_menu,
                    position: self.menu_anchor,
                    panel_origin: view_bounds.origin,
                    panel_size: view_bounds.size,
                })
            })
            .on_mouse_down(MouseButton::Right, {
                let input = input.clone();
                let focus_handle = focus_handle.clone();
                let view = view_weak.clone();
                let view_bounds = view_bounds;
                move |event, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    focus_handle.focus(window, cx);
                    let position = viewer_position(
                        local_position(event.position, view_bounds.origin),
                        view_bounds.size,
                        frame,
                        scale,
                    );
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    let x = event.position.x.as_f32();
                    let y = event.position.y.as_f32();
                    view.update(cx, |view, _| {
                        view.context_menu = None;
                        view.opened_menu = None;
                        view.right_press = Some(RightPress {
                            start_x: x,
                            start_y: y,
                            moved: false,
                        });
                    })
                    .ok();
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::mouse(
                            PointerPhase::Pressed,
                            [position.x.as_f32(), position.y.as_f32()],
                            PointerButton::Right,
                            modifiers,
                        )),
                    );
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let input = input.clone();
                let focus_handle = focus_handle.clone();
                let view = view_weak.clone();
                move |event, window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    focus_handle.focus(window, cx);
                    let position = viewer_position(
                        local_position(event.position, view_bounds.origin),
                        view_bounds.size,
                        frame,
                        scale,
                    );
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::mouse(
                            PointerPhase::Pressed,
                            [position.x.as_f32(), position.y.as_f32()],
                            PointerButton::Left,
                            modifiers,
                        )),
                    );
                }
            })
            .on_mouse_down(MouseButton::Middle, {
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let position = viewer_position(
                        local_position(event.position, view_bounds.origin),
                        view_bounds.size,
                        frame,
                        scale,
                    );
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::mouse(
                            PointerPhase::Pressed,
                            [position.x.as_f32(), position.y.as_f32()],
                            PointerButton::Middle,
                            modifiers,
                        )),
                    );
                }
            })
            // Leaving the window stands in for a release; otherwise a drag that
            // ends outside the panel would leave the viewer panning forever.
            .on_mouse_exit({
                let input = input.clone();
                let view = view_weak.clone();
                move |_event, _window, cx| {
                    view.update(cx, |view, _| {
                        view.right_press = None;
                    })
                    .ok();
                    for button in [
                        PointerButton::Left,
                        PointerButton::Middle,
                        PointerButton::Right,
                    ] {
                        forward(
                            &input,
                            ViewerInput::Pointer(PointerEvent::mouse(
                                PointerPhase::Released,
                                [0.0, 0.0],
                                button,
                                MouseModifiers::default(),
                            )),
                        );
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::mouse(
                            PointerPhase::Released,
                            [0.0, 0.0],
                            PointerButton::Left,
                            modifiers,
                        )),
                    );
                }
            })
            .on_mouse_up(MouseButton::Middle, {
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::mouse(
                            PointerPhase::Released,
                            [0.0, 0.0],
                            PointerButton::Middle,
                            modifiers,
                        )),
                    );
                }
            })
            .on_mouse_up(MouseButton::Right, {
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    let position = viewer_position(
                        local_position(event.position, view_bounds.origin),
                        view_bounds.size,
                        frame,
                        scale,
                    );
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    let press = view
                        .update(cx, |view, _| view.right_press.take())
                        .ok()
                        .flatten();
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::mouse(
                            PointerPhase::Released,
                            [position.x.as_f32(), position.y.as_f32()],
                            PointerButton::Right,
                            modifiers,
                        )),
                    );
                    let Some(press) = press else {
                        return;
                    };
                    if press.moved {
                        return;
                    }
                    let token = view
                        .update(cx, |view, _| {
                            view.menu_token = view.menu_token.wrapping_add(1);
                            view.context_menu = None;
                            view.opened_menu = None;
                            let local_x = event.position.x.as_f32() - view_bounds.origin.x.as_f32();
                            let local_y = event.position.y.as_f32() - view_bounds.origin.y.as_f32();
                            view.menu_anchor = gpui::point(px(local_x), px(local_y));
                            view.pending_menu = Some(PendingMenu {
                                token: view.menu_token,
                            });
                            view.menu_token
                        })
                        .unwrap_or(0);
                    forward(
                        &input,
                        ViewerInput::MenuProbe {
                            token,
                            x: position.x.as_f32(),
                            y: position.y.as_f32(),
                            modifiers: MenuModifiers {
                                ctrl: modifiers.ctrl,
                                shift: modifiers.shift,
                                alt: modifiers.alt,
                                meta: modifiers.meta,
                            },
                        },
                    );
                }
            })
            .on_mouse_move({
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let x = event.position.x.as_f32();
                    let y = event.position.y.as_f32();
                    view.update(cx, |view, _| {
                        if let Some(press) = view.right_press.as_mut()
                            && (x - press.start_x).hypot(y - press.start_y) > 4.0
                        {
                            press.moved = true;
                        }
                    })
                    .ok();
                    let position = viewer_position(
                        local_position(event.position, view_bounds.origin),
                        view_bounds.size,
                        frame,
                        scale,
                    );
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::move_mouse(
                            [position.x.as_f32(), position.y.as_f32()],
                            modifiers,
                        )),
                    );
                }
            })
            .on_scroll({
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let lines = match event.delta {
                        // GPUI's line delta and the viewer's wheel agree on
                        // sign: positive is scrolling up, away from the user,
                        // which zooms in.
                        ScrollDelta::Lines(delta) => delta.y,
                        // A pixel delta (a precision touchpad) has to become
                        // lines, because the viewer's zoom is defined per line.
                        // 50 px is a conventional line.
                        ScrollDelta::Pixels(delta) => delta.y.as_f32() / 50.0,
                    };
                    if lines == 0.0 {
                        return;
                    }
                    // Where the wheel was, so the viewer's cursor agrees with
                    // the frame it is scrolling over.
                    let position = viewer_position(
                        local_position(event.position, view_bounds.origin),
                        view_bounds.size,
                        frame,
                        scale,
                    );
                    let modifiers = MouseModifiers {
                        ctrl: event.modifiers.control,
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        meta: event.modifiers.platform,
                    };
                    forward(
                        &input,
                        ViewerInput::Pointer(PointerEvent::move_mouse(
                            [position.x.as_f32(), position.y.as_f32()],
                            modifiers,
                        )),
                    );
                    forward(&input, ViewerInput::Wheel { lines });
                }
            })
            .on_key_down({
                let input = input.clone();
                let view = view_weak.clone();
                move |event, _window, cx| {
                    if view
                        .update(cx, |view, _| view.context_menu.is_some())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    // Holding a key must not fire the action repeatedly: the
                    // viewer's Delete/undo are one-shot commands.
                    if let Some(key) = viewer_key(event) {
                        forward(&input, ViewerInput::Key(key));
                    }
                }
            })
    }
}

/// The viewer key a GPUI key-down event names, if it is one the viewer knows.
fn viewer_key(event: &KeyDownEvent) -> Option<ViewerKey> {
    if event.is_held {
        return None;
    }
    let keystroke = &event.keystroke;
    match keystroke.key.to_ascii_lowercase().as_str() {
        "delete" | "backspace" => Some(ViewerKey::Delete),
        "z" if keystroke.modifiers.control => Some(ViewerKey::Undo),
        "escape" => Some(ViewerKey::Escape),
        _ => None,
    }
}

/// Convert a window-space position into the view's local coordinates.
fn local_position(position: Point<Pixels>, origin: Point<Pixels>) -> Point<Pixels> {
    Point {
        x: position.x - origin.x,
        y: position.y - origin.y,
    }
}

/// Forward one event to the viewer, if the renderer has started.
///
/// A no-op before the first paint, which is also when the renderer is created;
/// input cannot arrive before the window has drawn anyway. A closed channel
/// means the window is closing and the thread is gone, which is expected.
fn forward(input: &Option<UnboundedSender<ViewerInput>>, event: ViewerInput) {
    if let Some(input) = input {
        if let Err(error) = input.unbounded_send(event) {
            log::debug!("[ew-gis] dropped input: {error}");
        }
    }
}

/// True while the left mouse button is held.
///
/// GPUI does not expose the platform button state, and a dock splitter drag is
/// exactly the case where a resize must not touch GPU targets mid-gesture.
#[cfg(target_os = "windows")]
fn left_mouse_button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 }
}

#[cfg(not(target_os = "windows"))]
fn left_mouse_button_down() -> bool {
    false
}

/// How long a resize waits for the drag to stop.
///
/// Resizing the wgpu surface is expensive and every intermediate size would be
/// discarded anyway; one resize after the drag keeps the UI responsive.
const RESIZE_DEBOUNCE: Duration = Duration::from_millis(250);

/// The frame size to ask the renderer for, in physical pixels.
///
/// This is the size of the view's own rectangle (the dock panel when embedded),
/// not the whole window. The renderer's adaptive controller decides what it
/// actually renders (a 4K view is presented at roughly 1080p and upscaled); the
/// controller's scale is the renderer's business, and it reports the resulting
/// size back with every frame.
fn device_frame_size(size: Size<Pixels>, scale: f32) -> (u32, u32) {
    let device = size.to_device_pixels(scale);
    (device.width.0.max(1) as u32, device.height.0.max(1) as u32)
}

/// Cover `view_size` with the frame's aspect ratio.
///
/// While the renderer catches up with a panel resize the old frame is cropped
/// instead of stretched or letterboxed; once the resize lands the crop is exact.
fn fitted_size(view_size: Size<Pixels>, frame: (u32, u32)) -> Size<Pixels> {
    let (frame_width, frame_height) = frame;
    if frame_width == 0
        || frame_height == 0
        || view_size.width <= Pixels::ZERO
        || view_size.height <= Pixels::ZERO
    {
        return view_size;
    }
    let frame_aspect = frame_width as f32 / frame_height as f32;
    let view_aspect = view_size.width.as_f32() / view_size.height.as_f32();
    if !view_aspect.is_finite() || view_aspect <= 0.0 {
        return view_size;
    }
    if view_aspect > frame_aspect {
        // Wider than the frame: fill the width and crop the extra height.
        Size {
            width: view_size.width,
            height: px(view_size.width.as_f32() / frame_aspect),
        }
    } else {
        // Taller than the frame: fill the height and crop the extra width.
        Size {
            width: px(view_size.height.as_f32() * frame_aspect),
            height: view_size.height,
        }
    }
}

/// Map a position in this window (logical pixels) to the viewer's own frame
/// coordinates (physical pixels).
///
/// The image is drawn with `ObjectFit::Cover` inside the view's rectangle, so it
/// is scaled by the larger of the two ratios and centred. The frame itself is
/// in physical pixels, hence the final scale factor.
fn viewer_position(
    position: Point<Pixels>,
    viewport: Size<Pixels>,
    frame: (u32, u32),
    scale: f32,
) -> Point<Pixels> {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let frame_width = frame.0.max(1) as f32 / scale;
    let frame_height = frame.1.max(1) as f32 / scale;
    // Cover: the larger ratio fills the view, cropping the other axis.
    let fit = (viewport.width.as_f32() / frame_width)
        .max(viewport.height.as_f32() / frame_height)
        .max(f32::EPSILON);
    let origin_x = (viewport.width.as_f32() - frame_width * fit) / 2.0;
    let origin_y = (viewport.height.as_f32() - frame_height * fit) / 2.0;
    gpui::point(
        px((position.x.as_f32() - origin_x) / fit * scale),
        px((position.y.as_f32() - origin_y) / fit * scale),
    )
}

/// Wrap a readback frame in a `RenderImage`.
///
/// The bytes are already in the order gpui's atlas uploads (BGRA): the render
/// thread swizzled them before publishing, so the UI thread does not touch
/// them. `ew_gis` hands back tightly packed RGBA8, which is why the swap has to
/// happen exactly once, somewhere.
///
/// Takes the frame by value so its multi-megabyte buffer is moved into the
/// image rather than copied again: at 1920x1080 a copy would be another 8 MB
/// per frame on the UI thread.
fn frame_to_render_image(frame: FrameRgba) -> Arc<RenderImage> {
    let FrameRgba {
        width,
        height,
        bytes,
    } = frame;

    // 渲染线程发布前已经把 RGBA 交换成 gpui 图集需要的 BGRA；这里不能再交换，
    // 否则颜色会被二次翻转。
    let buffer: image::ImageBuffer<image::Rgba<u8>, Vec<u8>> =
        image::ImageBuffer::from_raw(width, height, bytes)
            // A size mismatch cannot be drawn; fall back to a black frame
            // rather than panic on a readback that arrived malformed.
            .unwrap_or_else(|| image::ImageBuffer::new(width, height));
    Arc::new(RenderImage::new(SmallVec::from_elem(
        image::Frame::new(buffer),
        1,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_gis::menu::MenuShortcut;

    struct MenuTestView;

    impl Render for MenuTestView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full()
        }
    }

    #[gpui::test]
    fn builds_a_gpui_context_menu_from_a_resolved_tree(cx: &mut gpui::TestAppContext) {
        let window = cx.add_window(|_window, _cx| MenuTestView);
        window
            .update(cx, |_view, window, cx| {
                let tree = ResolvedMenu {
                    root: vec![
                        MenuNode {
                            id: "test.action".into(),
                            label: "测试动作".into(),
                            icon: None,
                            shortcut: None,
                            enabled: true,
                            kind: MenuNodeKind::ActionWithOptions {
                                command: CommandTarget::Host(CommandId::new("test.host")),
                                keep_open: false,
                            },
                        },
                        MenuNode {
                            id: "test.separator".into(),
                            label: String::new(),
                            icon: None,
                            shortcut: None,
                            enabled: false,
                            kind: MenuNodeKind::Separator,
                        },
                        MenuNode {
                            id: "test.submenu".into(),
                            label: "子菜单".into(),
                            icon: None,
                            shortcut: None,
                            enabled: true,
                            kind: MenuNodeKind::Submenu(vec![MenuNode {
                                id: "test.child".into(),
                                label: "子动作".into(),
                                icon: None,
                                shortcut: None,
                                enabled: true,
                                kind: MenuNodeKind::ActionWithOptions {
                                    command: CommandTarget::Host(CommandId::new("test.host")),
                                    keep_open: false,
                                },
                            }]),
                        },
                    ],
                    target: MenuTarget::Map,
                    selection: Vec::new(),
                    pointer: MenuPointer::default(),
                    modifiers: MenuModifiers::default(),
                    revision: 0,
                };
                let host = Rc::new(RefCell::new(HashMap::new()));
                let menu = build_context_menu(tree, None, 0, host, window, cx);
                let _ = menu.read(cx).focus_handle(cx);
            })
            .unwrap();
    }

    /// A frame already swizzled by the render thread becomes a single-frame
    /// `RenderImage` of the same size without a second channel swap.
    #[test]
    fn frames_map_to_render_images_without_a_second_channel_swap() {
        let frame = FrameRgba {
            width: 2,
            height: 1,
            // The renderer has already converted RGBA to BGRA:
            // (B,G,R,A) = (30,20,10,40) and (70,60,50,80).
            bytes: vec![30, 20, 10, 40, 70, 60, 50, 80],
        };
        let image = frame_to_render_image(frame);

        assert_eq!(image.frame_count(), 1);
        let frame_size = image.size(0);
        assert_eq!((frame_size.width.0, frame_size.height.0), (2, 1));
        assert_eq!(
            image.as_bytes(0),
            Some([30, 20, 10, 40, 70, 60, 50, 80].as_slice()),
            "the render thread owns the one and only channel swap"
        );
    }

    /// A malformed readback — a buffer that does not match the stated size — is
    /// drawn as an empty frame instead of panicking. A panic raised while
    /// handling a window message becomes `process::abort()` in a debug build on
    /// Windows, taking the editor down.
    #[test]
    fn a_malformed_frame_does_not_panic() {
        let frame = FrameRgba {
            width: 4,
            height: 4,
            // Four bytes for a 4x4 frame: 64 bytes short.
            bytes: vec![0; 4],
        };
        let image = frame_to_render_image(frame);
        assert_eq!(image.size(0).width.0, 4);
        assert_eq!(image.size(0).height.0, 4);
    }

    /// Mouse positions map onto the viewer's frame: the image is centred with
    /// `ObjectFit::Contain`, and the frame's physical pixels are `scale` times
    /// its logical ones.
    #[test]
    fn mouse_positions_map_onto_the_viewers_frame() {
        let frame = (1280, 720);

        // A window exactly the frame's logical size at 1x: no offset, no scale.
        let centred = viewer_position(
            gpui::point(px(10.0), px(20.0)),
            Size {
                width: px(1280.0),
                height: px(720.0),
            },
            frame,
            1.0,
        );
        assert_eq!((centred.x.as_f32(), centred.y.as_f32()), (10.0, 20.0));

        // A window twice as wide (but the same height): `Cover` scales the
        // 1280x720 frame to 2560x1440, so the 740 px point is 370 frame px in
        // and the vertical crop offsets y by 360 before the 2x scale.
        let wide = viewer_position(
            gpui::point(px(640.0 + 100.0), px(50.0)),
            Size {
                width: px(2560.0),
                height: px(720.0),
            },
            frame,
            1.0,
        );
        assert_eq!((wide.x.as_f32(), wide.y.as_f32()), (370.0, 205.0));

        // At 2x, the same logical point is twice as far into the physical frame.
        let hidpi = viewer_position(
            gpui::point(px(10.0), px(20.0)),
            Size {
                width: px(640.0),
                height: px(360.0),
            },
            frame,
            2.0,
        );
        assert_eq!((hidpi.x.as_f32(), hidpi.y.as_f32()), (20.0, 40.0));
    }

    /// Only the keys the viewer documents become viewer keys, and a held key
    /// does not repeat a one-shot action.
    #[test]
    fn key_events_map_to_viewer_keys() {
        use gpui::{Keystroke, Modifiers};

        let event = |key: &str, control: bool, is_held: bool| KeyDownEvent {
            keystroke: Keystroke {
                modifiers: Modifiers {
                    control,
                    ..Modifiers::none()
                },
                key: key.to_string(),
                key_char: None,
            },
            is_held,
            prefer_character_input: false,
        };

        assert_eq!(
            viewer_key(&event("delete", false, false)),
            Some(ViewerKey::Delete)
        );
        assert_eq!(
            viewer_key(&event("z", true, false)),
            Some(ViewerKey::Undo),
            "Ctrl+Z undoes"
        );
        assert_eq!(viewer_key(&event("z", false, false)), None);
        assert_eq!(
            viewer_key(&event("escape", false, false)),
            Some(ViewerKey::Escape)
        );
        assert_eq!(
            viewer_key(&event("tab", false, true)),
            None,
            "a held key must not repeat"
        );
        assert_eq!(viewer_key(&event("a", false, false)), None);
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.01,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn should_cover_when_view_is_wider_than_frame() {
        // A 16:9 frame in a 2:1 view fills the width and crops the height.
        let fitted = fitted_size(
            Size {
                width: px(800.),
                height: px(400.),
            },
            (1600, 900),
        );
        assert_close(fitted.width.as_f32(), 800.0);
        assert_close(fitted.height.as_f32(), 450.0);
    }

    #[test]
    fn should_cover_when_view_is_taller_than_frame() {
        // A 16:9 frame in a 1:2 view fills the height and crops the width.
        let fitted = fitted_size(
            Size {
                width: px(400.),
                height: px(800.),
            },
            (1600, 900),
        );
        assert_close(fitted.width.as_f32(), 1422.22);
        assert_close(fitted.height.as_f32(), 800.0);
    }

    #[test]
    fn should_fill_view_when_aspect_matches_frame() {
        let fitted = fitted_size(
            Size {
                width: px(640.),
                height: px(360.),
            },
            (1280, 720),
        );
        assert_close(fitted.width.as_f32(), 640.0);
        assert_close(fitted.height.as_f32(), 360.0);
    }

    #[test]
    fn menu_helpers_cover_labels_icons_and_keep_open() {
        let shortcut = MenuShortcut("Ctrl+O".to_owned());
        let node = MenuNode {
            id: "copy".into(),
            label: "复制".into(),
            icon: Some(MenuIcon::Named("copy".into())),
            shortcut: Some(shortcut),
            enabled: true,
            kind: MenuNodeKind::ActionWithOptions {
                command: CommandTarget::Host(CommandId::new("copy")),
                keep_open: true,
            },
        };
        assert!(menu_label(&node).contains("Ctrl+O"));
        assert_eq!(menu_icon(node.icon.as_ref()), Some(IconName::Copy));
        assert!(node_keeps_open(&node));

        let child = MenuNode {
            id: "child".into(),
            label: "子项".into(),
            icon: None,
            shortcut: None,
            enabled: true,
            kind: MenuNodeKind::ActionWithOptions {
                command: CommandTarget::Host(CommandId::new("child")),
                keep_open: true,
            },
        };
        let parent = MenuNode {
            id: "parent".into(),
            label: "父项".into(),
            icon: None,
            shortcut: None,
            enabled: true,
            kind: MenuNodeKind::Submenu(vec![child]),
        };
        assert!(node_keeps_open(&parent));
        assert_eq!(menu_icon(Some(&MenuIcon::Named("missing".into()))), None);
    }

    #[test]
    fn menu_origin_clamps_to_panel_corners() {
        let panel = Size {
            width: px(800.),
            height: px(600.),
        };
        let menu = Size {
            width: px(200.),
            height: px(100.),
        };
        let top_left = menu_origin(gpui::point(px(20.), px(30.)), panel, menu, 8.0);
        assert_eq!(top_left.x, px(20.));
        assert_eq!(top_left.y, px(30.));

        let bottom_right = menu_origin(gpui::point(px(760.), px(560.)), panel, menu, 8.0);
        assert_eq!(bottom_right.x, px(560.));
        assert_eq!(bottom_right.y, px(460.));
    }
}

/// Dockable EW GIS panel for the main window's left dock.
pub struct EwGisPanel {
    view: Entity<EwGisView>,
    focus_handle: FocusHandle,
    active: bool,
}

impl EwGisPanel {
    pub async fn load(
        workspace: WeakEntity<Workspace>,
        mut cx: AsyncWindowContext,
    ) -> anyhow::Result<Entity<Self>> {
        workspace.update_in(&mut cx, |_workspace, window, cx| {
            let view = cx.new(|cx| EwGisView::new_with_focus(window, cx, false));
            let focus_handle = view.read(cx).focus_handle(cx);
            cx.new(|_| Self {
                view,
                focus_handle,
                active: false,
            })
        })
    }
}

impl Panel for EwGisPanel {
    fn persistent_name() -> &'static str {
        "EW GIS"
    }

    fn panel_key() -> &'static str {
        "EWGisPanel"
    }

    fn position(&self, _window: &Window, _cx: &App) -> DockPosition {
        DockPosition::Left
    }

    fn position_is_valid(&self, position: DockPosition) -> bool {
        matches!(
            position,
            DockPosition::Left | DockPosition::Right | DockPosition::Bottom
        )
    }

    fn set_position(
        &mut self,
        _position: DockPosition,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    fn default_size(&self, _window: &Window, _cx: &App) -> Pixels {
        px(520.)
    }

    fn min_size(&self, _window: &Window, _cx: &App) -> Option<Pixels> {
        Some(px(320.))
    }

    fn icon(&self, _window: &Window, _cx: &App) -> Option<IconName> {
        Some(IconName::EwGis)
    }

    fn icon_tooltip(&self, _window: &Window, _cx: &App) -> Option<&'static str> {
        Some("态势")
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        Box::new(TogglePanel)
    }

    fn activation_priority(&self) -> u32 {
        5
    }

    fn starts_open(&self, _window: &Window, _cx: &App) -> bool {
        false
    }

    fn set_active(&mut self, active: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.active = active;
        if active {
            self.focus_handle.focus(window, cx);
        }
    }
}

impl Focusable for EwGisPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<PanelEvent> for EwGisPanel {}

impl Render for EwGisPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let _ = self.active;
        div().size_full().child(self.view.clone())
    }
}
