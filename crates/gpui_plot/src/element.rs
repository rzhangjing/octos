//! Plot 的 GPUI Element 实现与输入处理。

use emath::pos2;
use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollDelta, ScrollEvent, Size, Style, Window,
};
use gpui_plot_core::{PlotBounds, PlotTransform};

use crate::{
    paint,
    plot::{DragState, Plot, SharedPlotMemory, new_memory},
    plot_layout::LegendPlan,
};

/// 功能：矩形包含（`rect_contains`）。
/// 输入：`rect`、`point`。
/// 返回：返回 `bool`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`rect_contains` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `rect_contains` 的实现时请同步检查调用方与回归测试。
fn rect_contains(rect: emath::Rect, point: emath::Pos2) -> bool {
    point.x >= rect.min.x && point.x <= rect.max.x && point.y >= rect.min.y && point.y <= rect.max.y
}

/// 规范化屏幕拖拽得到的矩形。
fn normalized_rect(start: emath::Pos2, current: emath::Pos2) -> emath::Rect {
    emath::Rect::from_min_max(
        pos2(start.x.min(current.x), start.y.min(current.y)),
        pos2(start.x.max(current.x), start.y.max(current.y)),
    )
}

/// 将框选区域转换为数据范围。
///
/// `plot_from_screen` 会把屏幕 Y 轴翻转为数据 Y 轴，因此框选方向任意变化时
/// 数据范围必须重新取 min/max；否则从右下往左上框选会得到 min > max 的无效
/// 范围，表现为缩小或异常跳动。
fn box_zoom_bounds(
    start: emath::Pos2,
    current: emath::Pos2,
    bounds: PlotBounds,
    plot_rect: emath::Rect,
) -> PlotBounds {
    let transform = PlotTransform::new(bounds, plot_rect);
    let a = transform.plot_from_screen(start);
    let b = transform.plot_from_screen(current);
    PlotBounds::new(a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y))
}

/// 为非数据范围图表（极坐标、雷达、饼图等）计算框选放大后的绘制画布。
///
/// 这类图表的 `view_rect` 是实际绘制画布而不是屏幕可见窗口：画布越大，图形
/// 显示得越大。框选一个小区域时应放大画布，并把框选中心映射到绘图区中心，
/// 而不是把画布缩小成框选矩形。
fn box_zoom_view_rect(
    start: emath::Pos2,
    current: emath::Pos2,
    plot_rect: emath::Rect,
    view_rect: Option<emath::Rect>,
) -> emath::Rect {
    let selection = normalized_rect(start, current);
    let canvas = view_rect.unwrap_or(plot_rect);
    let scale = (plot_rect.width() / selection.width().max(1.0))
        .min(plot_rect.height() / selection.height().max(1.0));
    let size = canvas.size() * scale;
    let center = plot_rect.center() + (canvas.center() - selection.center()) * scale;
    emath::Rect::from_center_size(center, size)
}

/// 为非数据范围图表计算滚轮缩放后的绘制画布。
///
/// `factor > 1` 表示放大，此时扩大画布并保持光标下的图形位置不变。
fn scroll_zoom_view_rect(
    cursor: emath::Pos2,
    plot_rect: emath::Rect,
    view_rect: Option<emath::Rect>,
    factor: f32,
) -> emath::Rect {
    let canvas = view_rect.unwrap_or(plot_rect);
    let size = canvas.size() * factor;
    let center = cursor + (canvas.center() - cursor) * factor;
    emath::Rect::from_center_size(center, size)
}

/// GPUI 中的 Plot 元素。
pub struct PlotElement {
    plot: Plot,
}

pub struct PrepaintState {
    memory: Option<SharedPlotMemory>,
    hitbox: Option<Hitbox>,
    legend_plan: Option<LegendPlan>,
}

impl PlotElement {
    /// 功能：创建新实例（`new`）。
    /// 输入：`plot`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`new` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `new` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn new(plot: Plot) -> Self {
        Self { plot }
    }
}

#[cfg(test)]
#[path = "element_tests.rs"]
mod tests;

impl IntoElement for Plot {
    type Element = PlotElement;

    /// 功能：转换为元素（`into_element`）。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：将当前值转换为目标类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`into_element` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `into_element` 的实现时请同步检查调用方与回归测试。
    fn into_element(self) -> Self::Element {
        PlotElement::new(self)
    }
}

impl Element for PlotElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    /// 功能：返回ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`id` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `id` 的实现时请同步检查调用方与回归测试。
    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(self.plot.id.clone()))
    }

    /// 功能：来源位置（`source_location`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`source_location` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `source_location` 的实现时请同步检查调用方与回归测试。
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    /// 功能：request布局（`request_layout`）。
    /// 输入：`self`、`_`、`_`、`window`、`cx`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`request_layout` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `request_layout` 的实现时请同步检查调用方与回归测试。
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style_size = match self.plot.size {
            Some(size) => Size {
                width: size.width.into(),
                height: size.height.into(),
            },
            None => Size::full(),
        };
        let style = Style {
            size: style_size,
            ..Default::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    /// 功能：处理 prepaint 相关逻辑（`prepaint`）。
    /// 输入：`self`、`global_id`、`_`、`bounds`、`self`、`window`、`cx`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`prepaint` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `prepaint` 的实现时请同步检查调用方与回归测试。
    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let initial_bounds = self.plot.initial_bounds();
        let memory = global_id.map(|global_id| {
            window.with_element_state(global_id, |previous, _| {
                let memory: SharedPlotMemory =
                    previous.unwrap_or_else(|| new_memory(initial_bounds));
                (memory.clone(), memory)
            })
        });
        let hitbox = global_id.map(|_| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        let legend_plan = paint::prepare_plot_layout(&self.plot, bounds, window);
        let _ = cx;
        PrepaintState {
            memory,
            hitbox,
            legend_plan,
        }
    }

    /// 功能：绘制（`paint`）。
    /// 输入：`self`、`_`、`_`、`bounds`、`self`、`self`、`window`、`cx`。
    /// 返回：无返回值。
    /// 行为：执行绘制流程并更新当前内存状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`paint` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `paint` 的实现时请同步检查调用方与回归测试。
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(memory) = prepaint.memory.clone() else {
            return;
        };
        let hovered = prepaint
            .hitbox
            .as_ref()
            .is_some_and(|hitbox| hitbox.is_hovered(window));

        {
            let mut memory = memory.borrow_mut();
            paint::paint_plot(
                &self.plot,
                &mut memory,
                bounds,
                prepaint.legend_plan.as_ref(),
                hovered,
                window,
                cx,
            );
        }

        let Some(hitbox) = prepaint.hitbox.clone() else {
            return;
        };
        let view = window.current_view();
        let plot_rect = memory
            .borrow()
            .plot_area
            .unwrap_or_else(|| paint::plot_area(bounds, paint::heading_extra_top(&self.plot)));
        let interactions = self.plot.interactions;
        let has_3d = self.plot.has_3d();
        let uses_data_bounds = self.plot.uses_data_bounds();
        let legend_indices = self.plot.legend_entry_indices();
        let on_selection = self.plot.on_selection.clone();
        let on_legend_toggle = self.plot.on_legend_toggle.clone();
        let on_bounds_change = self.plot.on_bounds_change.clone();

        window.on_mouse_event({
            let memory = memory.clone();
            let hitbox = hitbox.clone();
            let on_legend_toggle = on_legend_toggle.clone();
            let on_bounds_change = on_bounds_change.clone();
            move |event: &MouseDownEvent, _phase, window, cx| {
                if !hitbox.is_hovered(window) {
                    return;
                }
                let screen = pos2(event.position.x.as_f32(), event.position.y.as_f32());
                let mut state = memory.borrow_mut();
                if event.button == MouseButton::Left {
                    let legend_hit = state
                        .legend_hits
                        .iter()
                        .find(|(rect, _)| {
                            screen.x >= rect.min.x
                                && screen.x <= rect.max.x
                                && screen.y >= rect.min.y
                                && screen.y <= rect.max.y
                        })
                        .map(|(_, index)| *index);
                    if let Some(index) = legend_hit {
                        if !state.should_toggle_legend(screen) {
                            return;
                        }
                        state.toggle_hidden(index);
                        let hidden = state.is_hidden(index);
                        state.drag = None;
                        drop(state);
                        if let Some(callback) = &on_legend_toggle {
                            callback(index, hidden);
                        }
                        cx.notify(view);
                        return;
                    }
                }
                if event.button == MouseButton::Left {
                    if state
                        .legend_show_all_hit
                        .is_some_and(|rect| rect_contains(rect, screen))
                    {
                        let changed = state.set_legend_visibility(&legend_indices, false);
                        state.drag = None;
                        drop(state);
                        if let Some(callback) = &on_legend_toggle {
                            for (index, hidden) in changed {
                                callback(index, hidden);
                            }
                        }
                        cx.notify(view);
                        return;
                    }
                    if state
                        .legend_hide_all_hit
                        .is_some_and(|rect| rect_contains(rect, screen))
                    {
                        let changed = state.set_legend_visibility(&legend_indices, true);
                        state.drag = None;
                        drop(state);
                        if let Some(callback) = &on_legend_toggle {
                            for (index, hidden) in changed {
                                callback(index, hidden);
                            }
                        }
                        cx.notify(view);
                        return;
                    }
                }
                if event.button == MouseButton::Left {
                    if let Some(thumb) = state.legend_scrollbar_thumb {
                        if rect_contains(thumb, screen) {
                            let track_height = state
                                .legend_scrollbar_track
                                .map(|track| track.height())
                                .unwrap_or(0.0);
                            state.drag = Some(DragState::LegendScroll {
                                start_y: screen.y,
                                start_scroll: state.legend_scroll,
                                track_height,
                                thumb_height: thumb.height(),
                                max_scroll: state.legend_scroll_max,
                            });
                            drop(state);
                            cx.notify(view);
                            return;
                        }
                    }
                    if let Some(track) = state.legend_scrollbar_track {
                        if rect_contains(track, screen) {
                            let step = state
                                .legend_scroll_area
                                .map(|area| area.height() * 0.8)
                                .unwrap_or(0.0);
                            let above_thumb = state
                                .legend_scrollbar_thumb
                                .map(|thumb| screen.y < thumb.min.y)
                                .unwrap_or(false);
                            let scroll = if above_thumb {
                                state.legend_scroll - step
                            } else {
                                state.legend_scroll + step
                            };
                            state.legend_scroll = scroll.clamp(0.0, state.legend_scroll_max);
                            drop(state);
                            cx.notify(view);
                            return;
                        }
                    }
                    if state
                        .legend_area
                        .is_some_and(|area| rect_contains(area, screen))
                    {
                        return;
                    }
                }
                if event.button == MouseButton::Left {
                    if event.click_count >= 2 && interactions.reset {
                        let reset = state.initial_bounds;
                        state.bounds = reset;
                        state.camera_yaw = 0.0;
                        state.camera_pitch = 0.0;
                        state.camera_zoom = 1.0;
                        state.view_rect = None;
                        state.legend_scroll = 0.0;
                        state.selection = None;
                        state.drag = None;
                        drop(state);
                        if let Some(callback) = &on_bounds_change {
                            callback(reset);
                        }
                        cx.notify(view);
                        return;
                    }
                    if event.modifiers.shift && interactions.selection {
                        state.drag = Some(DragState::Select {
                            start: screen,
                            current: screen,
                        });
                    } else if has_3d && interactions.rotate_3d {
                        state.drag = Some(DragState::Rotate {
                            start_screen: screen,
                            start_camera: (state.camera_yaw, state.camera_pitch),
                        });
                    } else if interactions.pan {
                        state.drag = Some(DragState::Pan {
                            start_screen: screen,
                            start_bounds: state.bounds,
                            start_view: state.view_rect,
                        });
                    }
                } else if event.button == MouseButton::Right && interactions.box_zoom {
                    state.drag = Some(DragState::BoxZoom {
                        start: screen,
                        current: screen,
                    });
                }
            }
        });

        window.on_mouse_event({
            let memory = memory.clone();
            let hitbox = hitbox.clone();
            move |event: &MouseMoveEvent, _phase, window, cx| {
                let screen = pos2(event.position.x.as_f32(), event.position.y.as_f32());
                {
                    let mut state = memory.borrow_mut();
                    state.cursor = Some(screen);
                    state.legend_show_all_hovered = state
                        .legend_show_all_hit
                        .is_some_and(|rect| rect_contains(rect, screen));
                    state.legend_hide_all_hovered = state
                        .legend_hide_all_hit
                        .is_some_and(|rect| rect_contains(rect, screen));
                }
                if hitbox.is_hovered(window) && memory.borrow().drag.is_none() {
                    cx.notify(view);
                }
                let drag = {
                    let state = memory.borrow();
                    state.drag
                };
                let Some(drag) = drag else {
                    return;
                };
                let mut state = memory.borrow_mut();
                match drag {
                    DragState::Pan {
                        start_screen,
                        start_bounds,
                        start_view,
                    } => {
                        if event.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        let dx = f64::from(screen.x - start_screen.x);
                        let dy = f64::from(screen.y - start_screen.y);
                        if uses_data_bounds {
                            let width = f64::from(plot_rect.width().max(1.0));
                            let height = f64::from(plot_rect.height().max(1.0));
                            let x_offset = dx / width * start_bounds.width();
                            let y_offset = dy / height * start_bounds.height();
                            state.bounds = PlotBounds::new(
                                start_bounds.min_x - x_offset,
                                start_bounds.max_x - x_offset,
                                start_bounds.min_y + y_offset,
                                start_bounds.max_y + y_offset,
                            );
                        } else {
                            let view = start_view.unwrap_or(plot_rect);
                            state.view_rect = Some(emath::Rect::from_min_max(
                                pos2(view.min.x + dx as f32, view.min.y + dy as f32),
                                pos2(view.max.x + dx as f32, view.max.y + dy as f32),
                            ));
                        }
                        drop(state);
                        cx.notify(view);
                    }
                    DragState::BoxZoom { start, .. } => {
                        state.drag = Some(DragState::BoxZoom {
                            start,
                            current: screen,
                        });
                        drop(state);
                        cx.notify(view);
                    }
                    DragState::Rotate {
                        start_screen,
                        start_camera,
                    } => {
                        if event.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        let dx = screen.x - start_screen.x;
                        let dy = screen.y - start_screen.y;
                        state.camera_yaw = start_camera.0 - dx * 0.01;
                        state.camera_pitch = (start_camera.1 + dy * 0.01).clamp(-1.2, 1.2);
                        drop(state);
                        cx.notify(view);
                    }
                    DragState::Select { start, .. } => {
                        state.drag = Some(DragState::Select {
                            start,
                            current: screen,
                        });
                        drop(state);
                        cx.notify(view);
                    }
                    DragState::LegendScroll {
                        start_y,
                        start_scroll,
                        track_height,
                        thumb_height,
                        max_scroll,
                    } => {
                        if event.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        let range = track_height - thumb_height;
                        let scroll = if range > 0.0 {
                            start_scroll + (screen.y - start_y) / range * max_scroll
                        } else {
                            start_scroll
                        };
                        state.legend_scroll = scroll.clamp(0.0, max_scroll);
                        drop(state);
                        cx.notify(view);
                    }
                }
            }
        });

        window.on_mouse_event({
            let memory = memory.clone();
            move |_: &MouseExitEvent, _phase, _window, cx| {
                {
                    let mut state = memory.borrow_mut();
                    state.cursor = None;
                    state.legend_show_all_hovered = false;
                    state.legend_hide_all_hovered = false;
                }
                cx.notify(view);
            }
        });

        window.on_mouse_event({
            let memory = memory.clone();
            let on_selection = on_selection.clone();
            let on_bounds_change = on_bounds_change.clone();
            move |_event: &MouseUpEvent, _phase, _window, cx| {
                let drag = {
                    let mut state = memory.borrow_mut();
                    state.drag.take()
                };
                if let Some(DragState::BoxZoom { start, current }) = drag {
                    let screen_width = (current.x - start.x).abs();
                    let screen_height = (current.y - start.y).abs();
                    if screen_width > 4.0 && screen_height > 4.0 {
                        if has_3d {
                            // 3D 图的框选缩放由滚轮相机缩放负责，这里不修改数据范围。
                        } else if uses_data_bounds {
                            let state_bounds = memory.borrow().bounds;
                            let zoomed = box_zoom_bounds(start, current, state_bounds, plot_rect);
                            memory.borrow_mut().bounds = zoomed;
                            if let Some(callback) = &on_bounds_change {
                                callback(zoomed);
                            }
                        } else {
                            let previous_view = memory.borrow().view_rect;
                            let zoomed =
                                box_zoom_view_rect(start, current, plot_rect, previous_view);
                            memory.borrow_mut().view_rect = Some(zoomed);
                        }
                    }
                    cx.notify(view);
                } else if let Some(DragState::Select { start, current }) = drag {
                    let screen_width = (current.x - start.x).abs();
                    let screen_height = (current.y - start.y).abs();
                    if screen_width > 4.0 && screen_height > 4.0 {
                        let state_bounds = memory.borrow().bounds;
                        let transform = PlotTransform::new(state_bounds, plot_rect);
                        let a = transform.plot_from_screen(start);
                        let b = transform.plot_from_screen(current);
                        let selection =
                            PlotBounds::new(a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y));
                        memory.borrow_mut().selection = Some(selection);
                        if let Some(callback) = &on_selection {
                            callback(selection);
                        }
                    }
                    cx.notify(view);
                } else if drag.is_some() {
                    if let Some(DragState::Pan { start_bounds, .. }) = drag {
                        let current = memory.borrow().bounds;
                        if (current.min_x - start_bounds.min_x).abs() > f64::EPSILON
                            || (current.max_x - start_bounds.max_x).abs() > f64::EPSILON
                            || (current.min_y - start_bounds.min_y).abs() > f64::EPSILON
                            || (current.max_y - start_bounds.max_y).abs() > f64::EPSILON
                        {
                            if let Some(callback) = &on_bounds_change {
                                callback(current);
                            }
                        }
                    }
                    cx.notify(view);
                }
            }
        });

        window.on_mouse_event({
            let memory = memory.clone();
            let on_bounds_change = on_bounds_change.clone();
            move |event: &ScrollEvent, _phase, window, cx| {
                if !hitbox.is_hovered(window) {
                    return;
                }
                let delta = match event.delta {
                    ScrollDelta::Pixels(delta) => delta.y.as_f32(),
                    ScrollDelta::Lines(delta) => delta.y * 32.0,
                };
                if delta == 0.0 {
                    return;
                }
                let cursor = pos2(event.position.x.as_f32(), event.position.y.as_f32());
                let mut state = memory.borrow_mut();
                let over_legend = state
                    .legend_area
                    .is_some_and(|area| rect_contains(area, cursor))
                    || state
                        .legend_scrollbar_track
                        .is_some_and(|track| rect_contains(track, cursor));
                if over_legend {
                    if state.legend_scroll_max > 0.0 {
                        state.legend_scroll =
                            (state.legend_scroll - delta * 0.6).clamp(0.0, state.legend_scroll_max);
                        drop(state);
                        cx.notify(view);
                    }
                    return;
                }
                if !interactions.scroll_zoom {
                    return;
                }
                let factor = (f64::from(delta) * 0.0018).exp().clamp(0.1, 10.0);
                if has_3d {
                    state.camera_zoom = (state.camera_zoom * factor as f32).clamp(0.25, 4.0);
                    drop(state);
                    cx.notify(view);
                    return;
                }
                if !uses_data_bounds {
                    state.view_rect = Some(scroll_zoom_view_rect(
                        cursor,
                        plot_rect,
                        state.view_rect,
                        factor as f32,
                    ));
                    drop(state);
                    cx.notify(view);
                    return;
                }
                let old = state.bounds;
                let transform = PlotTransform::new(old, plot_rect);
                let anchor = transform.plot_from_screen(cursor);
                state.bounds = PlotBounds::new(
                    anchor.x - (anchor.x - old.min_x) / factor,
                    anchor.x + (old.max_x - anchor.x) / factor,
                    anchor.y - (anchor.y - old.min_y) / factor,
                    anchor.y + (old.max_y - anchor.y) / factor,
                );
                let zoomed = state.bounds;
                drop(state);
                if let Some(callback) = &on_bounds_change {
                    callback(zoomed);
                }
                cx.notify(view);
            }
        });
    }
}
