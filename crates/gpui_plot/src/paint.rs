//! Plot 的 GPUI 绘制实现。

use ecolor::Color32;
use emath::{Pos2, Rect, pos2};
use gpui::{
    App, BorderStyle, Bounds, ContentMask, FontWeight, Hsla, PathBuilder, Pixels, Point, Rgba,
    ShapedLine, SharedString, TextAlign, TextRun, Window, point, px, quad, size,
};
use gpui_plot_core::{PlotPoint, PlotShape, PlotTransform, TextAlign as PlotTextAlign};

use crate::{
    axis::ticks,
    legend::LegendPosition,
    legend_layout,
    plot::Plot,
    plot::PlotMemory,
    plot_layout::{self, LegendPlan},
    theme::PlotTheme,
};

/// 功能：图表区域（`plot_area`）。
/// 输入：`bounds`、`extra_top`。
/// 返回：返回 `Rect`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`plot_area` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `plot_area` 的实现时请同步检查调用方与回归测试。
pub(crate) fn plot_area(bounds: Bounds<Pixels>, extra_top: f32) -> Rect {
    plot_layout::plot_area_rect(rect_from_bounds(bounds), extra_top, 0.0, 0.0, 0.0, 0.0)
}

/// 功能：计算标题与副标题占用的额外上边距（`heading_extra_top`）。
/// 输入：`plot`。
/// 返回：返回 `f32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`heading_extra_top` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `heading_extra_top` 的实现时请同步检查调用方与回归测试。
pub(crate) fn heading_extra_top(plot: &Plot) -> f32 {
    plot_layout::heading_extra_top(plot)
}

/// 功能：矩形从范围（`rect_from_bounds`）。
/// 输入：`bounds`。
/// 返回：返回 `Rect`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`rect_from_bounds` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `rect_from_bounds` 的实现时请同步检查调用方与回归测试。
fn rect_from_bounds(bounds: Bounds<Pixels>) -> Rect {
    Rect::from_min_size(
        pos2(bounds.origin.x.as_f32(), bounds.origin.y.as_f32()),
        emath::vec2(bounds.size.width.as_f32(), bounds.size.height.as_f32()),
    )
}

/// 功能：计算图例布局（`legend_plan`）。
/// 输入：`plot`、`bounds`、`extra_top`、`window`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_plan` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_plan` 的实现时请同步检查调用方与回归测试。
fn legend_plan(
    plot: &Plot,
    bounds: Bounds<Pixels>,
    extra_top: f32,
    window: &mut Window,
) -> Option<LegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = plot_layout::legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let text_width = entries
        .iter()
        .map(|(_, name, _)| measure_text(name, legend_layout::FONT_SIZE, window))
        .fold(0.0_f32, f32::max);
    let title_width = plot
        .legend
        .title
        .as_ref()
        .map(|title| measure_text(title, legend_layout::FONT_SIZE + 1.0, window));
    let controls = plot.legend.show_controls;
    let show_all_width = if controls {
        measure_text(
            legend_layout::SHOW_ALL_LABEL,
            legend_layout::CONTROL_FONT_SIZE,
            window,
        ) + legend_layout::BUTTON_PADDING * 2.0
    } else {
        0.0
    };
    let hide_all_width = if controls {
        measure_text(
            legend_layout::HIDE_ALL_LABEL,
            legend_layout::CONTROL_FONT_SIZE,
            window,
        ) + legend_layout::BUTTON_PADDING * 2.0
    } else {
        0.0
    };
    let base_area = plot_area(bounds, extra_top);
    plot_layout::legend_plan(
        plot,
        rect_from_bounds(bounds),
        base_area,
        entries,
        text_width,
        title_width,
        show_all_width,
        hide_all_width,
    )
}

/// 功能：计算指定区域内的图例布局（`legend_plan_in_area`）。
/// 输入：`plot`、`area`、`window`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_plan_in_area` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_plan_in_area` 的实现时请同步检查调用方与回归测试。
fn legend_plan_in_area(plot: &Plot, area: Rect, window: &mut Window) -> Option<LegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = plot_layout::legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let text_width = entries
        .iter()
        .map(|(_, name, _)| measure_text(name, legend_layout::FONT_SIZE, window))
        .fold(0.0_f32, f32::max);
    let title_width = plot
        .legend
        .title
        .as_ref()
        .map(|title| measure_text(title, legend_layout::FONT_SIZE + 1.0, window));
    plot_layout::legend_plan_in_area(plot, area, entries, text_width, title_width)
}

/// 功能：准备图表布局（`prepare_plot_layout`）。
/// 输入：`plot`、`bounds`、`window`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`prepare_plot_layout` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `prepare_plot_layout` 的实现时请同步检查调用方与回归测试。
pub(crate) fn prepare_plot_layout(
    plot: &Plot,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) -> Option<LegendPlan> {
    let extra_top = heading_extra_top(plot);
    let plan = legend_plan(plot, bounds, extra_top, window);
    if let Some(handle) = &plot.area_alignment {
        let own_left =
            plot_layout::LEFT_GUTTER + plan.as_ref().map(|plan| plan.margin_left).unwrap_or(0.0);
        let own_right =
            plot_layout::RIGHT_MARGIN + plan.as_ref().map(|plan| plan.margin_right).unwrap_or(0.0);
        handle.update(plot.id.as_ref(), own_left, own_right);
    }
    plan
}

/// 功能：绘制图表（`paint_plot`）。
/// 输入：`plot`、`memory`、`bounds`、`plan`、`hovered`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_plot` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_plot` 的实现时请同步检查调用方与回归测试。
pub(crate) fn paint_plot(
    plot: &Plot,
    memory: &mut PlotMemory,
    bounds: Bounds<Pixels>,
    plan: Option<&LegendPlan>,
    hovered: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let extra_top = heading_extra_top(plot);
    let (margin_top, margin_bottom) = plan
        .map(|plan| (plan.margin_top, plan.margin_bottom))
        .unwrap_or((0.0, 0.0));
    let own_left = plot_layout::LEFT_GUTTER + plan.map(|plan| plan.margin_left).unwrap_or(0.0);
    let own_right = plot_layout::RIGHT_MARGIN + plan.map(|plan| plan.margin_right).unwrap_or(0.0);
    let (left_inset, right_inset) = if let Some(handle) = &plot.area_alignment {
        let left = handle.left();
        let right = handle.right();
        if left > 0.0 || right > 0.0 {
            (left, right)
        } else {
            (own_left, own_right)
        }
    } else {
        (own_left, own_right)
    };
    let area = plot_layout::plot_area_rect(
        rect_from_bounds(bounds),
        extra_top,
        margin_top,
        margin_bottom,
        left_inset - plot_layout::LEFT_GUTTER,
        right_inset - plot_layout::RIGHT_MARGIN,
    );
    memory.plot_area = Some(area);
    paint_plot_in_area(plot, memory, bounds, area, plan, hovered, window, cx);
}

/// 功能：在指定区域内绘制图表（`paint_plot_in_area`）。
/// 输入：`plot`、`memory`、`bounds`、`area`、`legend_plan`、`hovered`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_plot_in_area` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_plot_in_area` 的实现时请同步检查调用方与回归测试。
fn paint_plot_in_area(
    plot: &Plot,
    memory: &mut PlotMemory,
    bounds: Bounds<Pixels>,
    area: Rect,
    legend_plan: Option<&LegendPlan>,
    hovered: bool,
    window: &mut Window,
    cx: &mut App,
) {
    memory.legend_hits.clear();
    memory.legend_area = None;
    memory.legend_scroll_area = None;
    memory.legend_scrollbar_track = None;
    memory.legend_scrollbar_thumb = None;
    memory.legend_scroll_max = 0.0;
    memory.legend_show_all_hit = None;
    memory.legend_hide_all_hit = None;
    let theme = plot.theme;
    if let Some(shared_x) = &plot.shared_x {
        let shared = shared_x.bounds();
        let shared_x = (shared.min_x, shared.max_x);
        if memory.last_shared_x != Some(shared_x) {
            memory.bounds.min_x = shared_x.0;
            memory.bounds.max_x = shared_x.1;
            memory.last_shared_x = Some(shared_x);
        }
    }
    if let Some(shared_y) = &plot.shared_y {
        let shared = shared_y.bounds();
        let shared_y = (shared.min_y, shared.max_y);
        if memory.last_shared_y != Some(shared_y) {
            memory.bounds.min_y = shared_y.0;
            memory.bounds.max_y = shared_y.1;
            memory.last_shared_y = Some(shared_y);
        }
    }
    if plot.show_background {
        paint_quad(window, bounds, 0.0, theme.background, None);
    }

    let transform = PlotTransform::new(memory.bounds, area)
        .with_camera(memory.camera_yaw, memory.camera_pitch)
        .with_camera_zoom(memory.camera_zoom)
        .with_view_rect(memory.view_rect);

    paint_grid_and_axes(plot, &transform, bounds, area, window, cx);

    if let Some(title) = &plot.title {
        paint_text(
            title,
            point(
                px(bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5),
                px(bounds.origin.y.as_f32() + 4.0),
            ),
            color_to_hsla(theme.foreground),
            px(13.0),
            TextAlign::Center,
            window,
            cx,
        );
    }
    if let Some(subtitle) = &plot.subtitle {
        paint_text(
            subtitle,
            point(
                px(bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5),
                px(bounds.origin.y.as_f32() + if plot.title.is_some() { 20.0 } else { 4.0 }),
            ),
            color_to_hsla(theme.foreground),
            px(11.0),
            TextAlign::Center,
            window,
            cx,
        );
    }

    let clip_bounds = bounds_from_rect(area);
    window.with_content_mask(
        Some(ContentMask {
            bounds: clip_bounds,
        }),
        |window| {
            let mut shapes = Vec::new();
            for (index, item) in plot.items.iter().enumerate() {
                if memory.is_hidden(index) {
                    continue;
                }
                item.shapes(&transform, &mut shapes);
            }
            for shape in &shapes {
                paint_shape(shape, window, cx);
            }

            for overlay in &plot.overlays {
                let mut overlay_memory = PlotMemory::new(overlay.initial_bounds());
                overlay_memory.camera_yaw = memory.camera_yaw;
                overlay_memory.camera_pitch = memory.camera_pitch;
                overlay_memory.camera_zoom = memory.camera_zoom;
                overlay_memory.view_rect = memory.view_rect;
                let overlay_plan = legend_plan_in_area(overlay, area, window);
                paint_plot_in_area(
                    overlay,
                    &mut overlay_memory,
                    bounds,
                    area,
                    overlay_plan.as_ref(),
                    false,
                    window,
                    cx,
                );
            }

            if let Some(selection) = memory.selection {
                let a =
                    transform.position_from_point(PlotPoint::new(selection.min_x, selection.min_y));
                let b =
                    transform.position_from_point(PlotPoint::new(selection.max_x, selection.max_y));
                let rect = Rect::from_min_max(
                    pos2(a.x.min(b.x), a.y.min(b.y)),
                    pos2(a.x.max(b.x), a.y.max(b.y)),
                );
                paint_quad(
                    window,
                    bounds_from_rect(rect),
                    0.0,
                    Color32::from_rgba_unmultiplied(244, 135, 113, 40),
                    Some((1.0, Color32::from_rgb(244, 135, 113))),
                );
            }

            if hovered
                && memory.drag.is_none()
                && area.contains(memory.cursor.unwrap_or(pos2(-1.0, -1.0)))
            {
                if let Some(cursor) = memory.cursor {
                    let mut hit = plot
                        .items
                        .iter()
                        .filter_map(|item| item.find_closest(cursor, &transform, 12.0))
                        .min_by(|a, b| {
                            let da = (a.screen.x - cursor.x).hypot(a.screen.y - cursor.y);
                            let db = (b.screen.x - cursor.x).hypot(b.screen.y - cursor.y);
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        });
                    for overlay in &plot.overlays {
                        let overlay_transform = PlotTransform::new(overlay.initial_bounds(), area)
                            .with_camera(memory.camera_yaw, memory.camera_pitch)
                            .with_camera_zoom(memory.camera_zoom)
                            .with_view_rect(memory.view_rect);
                        if let Some(overlay_hit) = overlay
                            .items
                            .iter()
                            .filter_map(|item| item.find_closest(cursor, &overlay_transform, 12.0))
                            .min_by(|a, b| {
                                let da = (a.screen.x - cursor.x).hypot(a.screen.y - cursor.y);
                                let db = (b.screen.x - cursor.x).hypot(b.screen.y - cursor.y);
                                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                            })
                        {
                            let overlay_distance = (overlay_hit.screen.x - cursor.x)
                                .hypot(overlay_hit.screen.y - cursor.y);
                            let replace = hit.as_ref().is_none_or(|current| {
                                overlay_distance
                                    < (current.screen.x - cursor.x)
                                        .hypot(current.screen.y - cursor.y)
                            });
                            if replace {
                                hit = Some(overlay_hit);
                            }
                        }
                    }
                    if let Some(hit) = hit {
                        let label = hit.label;
                        let text =
                            shape_text(&label, color_to_hsla(theme.foreground), px(11.0), window);
                        let width = text.width().as_f32() + 12.0;
                        let origin = point(px(hit.screen.x + 8.0), px(hit.screen.y - 24.0));
                        paint_quad(
                            window,
                            Bounds::new(origin, size(px(width), px(20.0))),
                            3.0,
                            Color32::from_rgb(32, 32, 36),
                            Some((1.0, Color32::from_rgb(90, 90, 96))),
                        );
                        paint_text(
                            &label,
                            origin + point(px(6.0), px(3.0)),
                            color_to_hsla(theme.foreground),
                            px(11.0),
                            TextAlign::Left,
                            window,
                            cx,
                        );
                    }
                }
            }
        },
    );

    if let Some(plan) = legend_plan {
        paint_legend(plot, bounds, area, plan, memory, window, cx);
    }
    if let Some(crate::plot::DragState::BoxZoom { start, current }) = memory.drag {
        let rect = Rect::from_min_max(
            pos2(start.x.min(current.x), start.y.min(current.y)),
            pos2(start.x.max(current.x), start.y.max(current.y)),
        );
        let drag_bounds = bounds_from_rect(rect);
        paint_quad(
            window,
            drag_bounds,
            0.0,
            Color32::from_rgba_unmultiplied(79, 143, 247, 28),
            Some((1.0, Color32::from_rgb(79, 143, 247))),
        );
    }
    if let Some(crate::plot::DragState::Select { start, current }) = memory.drag {
        let rect = Rect::from_min_max(
            pos2(start.x.min(current.x), start.y.min(current.y)),
            pos2(start.x.max(current.x), start.y.max(current.y)),
        );
        paint_quad(
            window,
            bounds_from_rect(rect),
            0.0,
            Color32::from_rgba_unmultiplied(244, 135, 113, 32),
            Some((1.0, Color32::from_rgb(244, 135, 113))),
        );
    }

    if hovered && plot.show_tooltips {
        paint_hover(plot, memory, area, window, cx);
    }
    if let Some(shared_x) = &plot.shared_x {
        let current = (memory.bounds.min_x, memory.bounds.max_x);
        if memory.last_shared_x != Some(current) {
            if let Ok(mut shared) = shared_x.handle().lock() {
                shared.min_x = current.0;
                shared.max_x = current.1;
                memory.last_shared_x = Some(current);
            }
        }
    }
    if let Some(shared_y) = &plot.shared_y {
        let current = (memory.bounds.min_y, memory.bounds.max_y);
        if memory.last_shared_y != Some(current) {
            if let Ok(mut shared) = shared_y.handle().lock() {
                shared.min_y = current.0;
                shared.max_y = current.1;
                memory.last_shared_y = Some(current);
            }
        }
    }
}

/// 功能：绘制图例（`paint_legend`）。
/// 输入：`plot`、`bounds`、`area`、`plan`、`memory`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_legend` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_legend` 的实现时请同步检查调用方与回归测试。
fn paint_legend(
    plot: &Plot,
    bounds: Bounds<Pixels>,
    area: Rect,
    plan: &LegendPlan,
    memory: &mut PlotMemory,
    window: &mut Window,
    cx: &mut App,
) {
    memory.legend_hits.clear();
    memory.legend_area = None;
    memory.legend_scroll_area = None;
    memory.legend_scrollbar_track = None;
    memory.legend_scrollbar_thumb = None;
    memory.legend_scroll_max = 0.0;
    memory.legend_show_all_hit = None;
    memory.legend_hide_all_hit = None;
    if matches!(
        plot.legend.position,
        LegendPosition::Left | LegendPosition::Right
    ) {
        paint_dock_legend(plot, area, plan, memory, window, cx);
        return;
    }
    memory.legend_scroll = 0.0;
    let layout = &plan.layout;
    let width = layout.width;
    let height = layout.height;
    let (x, y) = plot_layout::legend_position(
        plot.legend.position,
        rect_from_bounds(bounds),
        area,
        width,
        height,
    );
    let box_bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
    memory.legend_area = Some(Rect::from_min_size(pos2(x, y), emath::vec2(width, height)));
    paint_quad(
        window,
        box_bounds,
        2.0,
        plot.theme.background,
        Some((1.0, plot.theme.axis)),
    );
    if let Some(title) = plan.title.as_deref() {
        paint_text(
            title,
            point(
                px(x + legend_layout::PADDING),
                px(y + legend_layout::PADDING),
            ),
            color_to_hsla(plot.theme.foreground),
            px(legend_layout::FONT_SIZE + 1.0),
            TextAlign::Left,
            window,
            cx,
        );
    }
    paint_legend_controls(plot, plan, x, y, width, memory, window, cx);
    for (cell_index, cell) in layout.cells.iter().enumerate() {
        for (item_index, entry_index) in cell.iter().enumerate() {
            let (row_index, column_index) = if layout.horizontal {
                (cell_index, item_index)
            } else {
                (item_index, cell_index)
            };
            let row_y = y
                + legend_layout::PADDING
                + layout.title_height
                + row_index as f32 * legend_layout::ROW_HEIGHT;
            let entry_x = x
                + legend_layout::PADDING
                + column_index as f32 * (layout.entry_width + legend_layout::ENTRY_GAP);
            let (index, name, color) = &plan.entries[*entry_index];
            memory.legend_hits.push((
                Rect::from_min_size(
                    pos2(entry_x, row_y),
                    emath::vec2(layout.entry_width, legend_layout::ROW_HEIGHT),
                ),
                *index,
            ));
            let visible_color = if memory.is_hidden(*index) {
                Color32::from_rgb(80, 80, 80)
            } else {
                *color
            };
            paint_quad(
                window,
                Bounds::new(
                    point(px(entry_x), px(row_y + 3.0)),
                    size(px(legend_layout::SWATCH), px(legend_layout::SWATCH)),
                ),
                1.0,
                visible_color,
                None,
            );
            paint_text(
                name,
                point(
                    px(entry_x + legend_layout::SWATCH + legend_layout::GAP),
                    px(row_y),
                ),
                color_to_hsla(plot.theme.foreground),
                px(legend_layout::FONT_SIZE),
                TextAlign::Left,
                window,
                cx,
            );
        }
    }
}

/// 功能：绘制图例控件集合（`paint_legend_controls`）。
/// 输入：`plot`、`plan`、`x`、`y`、`width`、`memory`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_legend_controls` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_legend_controls` 的实现时请同步检查调用方与回归测试。
fn paint_legend_controls(
    plot: &Plot,
    plan: &LegendPlan,
    x: f32,
    y: f32,
    width: f32,
    memory: &mut PlotMemory,
    window: &mut Window,
    cx: &mut App,
) {
    if !plan.controls {
        return;
    }
    let button_y = y + legend_layout::PADDING;
    let hide_x = x + width - legend_layout::PADDING - plan.hide_all_width;
    let show_x = hide_x - legend_layout::BUTTON_GAP - plan.show_all_width;
    let show_rect = Rect::from_min_size(
        pos2(show_x, button_y),
        emath::vec2(plan.show_all_width, legend_layout::BUTTON_HEIGHT),
    );
    let hide_rect = Rect::from_min_size(
        pos2(hide_x, button_y),
        emath::vec2(plan.hide_all_width, legend_layout::BUTTON_HEIGHT),
    );
    memory.legend_show_all_hit = Some(show_rect);
    memory.legend_hide_all_hit = Some(hide_rect);
    paint_legend_button(
        plot.theme,
        show_rect,
        memory.legend_show_all_hovered,
        legend_layout::SHOW_ALL_LABEL,
        window,
        cx,
    );
    paint_legend_button(
        plot.theme,
        hide_rect,
        memory.legend_hide_all_hovered,
        legend_layout::HIDE_ALL_LABEL,
        window,
        cx,
    );
}

/// 功能：绘制图例按钮（`paint_legend_button`）。
/// 输入：`theme`、`rect`、`hovered`、`label`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_legend_button` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_legend_button` 的实现时请同步检查调用方与回归测试。
fn paint_legend_button(
    theme: PlotTheme,
    rect: Rect,
    hovered: bool,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let (fill, border) = if hovered {
        let [r, g, b, _] = theme.series[0].to_array();
        (
            Color32::from_rgba_unmultiplied(r, g, b, 95),
            Color32::from_rgba_unmultiplied(r, g, b, 235),
        )
    } else {
        let [r, g, b, _] = theme.axis.to_array();
        let fill = Color32::from_rgba_unmultiplied(r, g, b, 80);
        let [r, g, b, _] = theme.foreground.to_array();
        let border = Color32::from_rgba_unmultiplied(r, g, b, 150);
        (fill, border)
    };
    paint_quad(
        window,
        bounds_from_rect(rect),
        4.0,
        fill,
        Some((1.0, border)),
    );
    let line = shape_text(
        label,
        color_to_hsla(theme.foreground),
        px(legend_layout::CONTROL_FONT_SIZE),
        window,
    );
    let _ = line.paint(
        point(px(rect.min.x), px(rect.min.y)),
        px(rect.height()),
        TextAlign::Center,
        Some(px(rect.width())),
        window,
        cx,
    );
}

/// 功能：绘制停靠图例（`paint_dock_legend`）。
/// 输入：`plot`、`area`、`plan`、`memory`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_dock_legend` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_dock_legend` 的实现时请同步检查调用方与回归测试。
fn paint_dock_legend(
    plot: &Plot,
    area: Rect,
    plan: &LegendPlan,
    memory: &mut PlotMemory,
    window: &mut Window,
    cx: &mut App,
) {
    let layout = &plan.layout;
    let width = layout.width;
    let panel_height = area.height().max(1.0);
    let x = plot_layout::dock_legend_x(plot.legend.position, area, width);
    let y = area.min.y;
    let panel = Rect::from_min_size(pos2(x, y), emath::vec2(width, panel_height));
    memory.legend_area = Some(panel);
    paint_quad(
        window,
        bounds_from_rect(panel),
        0.0,
        plot.theme.background,
        Some((1.0, plot.theme.axis)),
    );
    if let Some(title) = plan.title.as_deref() {
        paint_text(
            title,
            point(
                px(x + legend_layout::PADDING),
                px(y + legend_layout::PADDING),
            ),
            color_to_hsla(plot.theme.foreground),
            px(legend_layout::FONT_SIZE + 1.0),
            TextAlign::Left,
            window,
            cx,
        );
    }
    paint_legend_controls(plot, plan, x, y, width, memory, window, cx);
    let viewport_top = y + legend_layout::PADDING + layout.title_height;
    let viewport_height =
        (panel_height - legend_layout::PADDING * 2.0 - layout.title_height).max(1.0);
    let content_height = plan.entries.len() as f32 * legend_layout::ROW_HEIGHT;
    let has_scrollbar = content_height > viewport_height + 0.5;
    let scrollbar_width = if has_scrollbar {
        legend_layout::SCROLLBAR_WIDTH
    } else {
        0.0
    };
    let viewport_right = x + width - legend_layout::PADDING - scrollbar_width;
    let viewport = Rect::from_min_max(
        pos2(x + legend_layout::PADDING, viewport_top),
        pos2(
            viewport_right.max(x + legend_layout::PADDING + 1.0),
            viewport_top + viewport_height,
        ),
    );
    memory.legend_scroll_area = Some(viewport);
    let max_scroll = (content_height - viewport_height).max(0.0);
    let scroll = memory.legend_scroll.clamp(0.0, max_scroll);
    memory.legend_scroll = scroll;
    memory.legend_scroll_max = max_scroll;

    let viewport_bounds = bounds_from_rect(viewport);
    window.with_content_mask(
        Some(ContentMask {
            bounds: viewport_bounds,
        }),
        |window| {
            for (row, (index, name, color)) in plan.entries.iter().enumerate() {
                let row_y = viewport_top + row as f32 * legend_layout::ROW_HEIGHT - scroll;
                if row_y + legend_layout::ROW_HEIGHT <= viewport_top
                    || row_y >= viewport_top + viewport_height
                {
                    continue;
                }
                memory.legend_hits.push((
                    Rect::from_min_size(
                        pos2(x + legend_layout::PADDING, row_y),
                        emath::vec2(viewport.width(), legend_layout::ROW_HEIGHT),
                    ),
                    *index,
                ));
                let visible_color = if memory.is_hidden(*index) {
                    Color32::from_rgb(80, 80, 80)
                } else {
                    *color
                };
                paint_quad(
                    window,
                    Bounds::new(
                        point(px(x + legend_layout::PADDING), px(row_y + 3.0)),
                        size(px(legend_layout::SWATCH), px(legend_layout::SWATCH)),
                    ),
                    1.0,
                    visible_color,
                    None,
                );
                paint_text(
                    name,
                    point(
                        px(x + legend_layout::PADDING + legend_layout::SWATCH + legend_layout::GAP),
                        px(row_y),
                    ),
                    color_to_hsla(plot.theme.foreground),
                    px(legend_layout::FONT_SIZE),
                    TextAlign::Left,
                    window,
                    cx,
                );
            }
        },
    );

    if has_scrollbar {
        let track_x = x + width - legend_layout::PADDING - 4.0;
        let track = Rect::from_min_size(
            pos2(track_x, viewport_top),
            emath::vec2(4.0, viewport_height),
        );
        let thumb_height = legend_layout::scrollbar_thumb_height(viewport_height, content_height);
        let thumb_y = if max_scroll > 0.0 {
            viewport_top + scroll / max_scroll * (viewport_height - thumb_height)
        } else {
            viewport_top
        };
        let thumb = Rect::from_min_size(pos2(track_x, thumb_y), emath::vec2(4.0, thumb_height));
        memory.legend_scrollbar_track = Some(track);
        memory.legend_scrollbar_thumb = Some(thumb);
        let [r, g, b, _] = plot.theme.axis.to_array();
        paint_quad(
            window,
            bounds_from_rect(track),
            2.0,
            Color32::from_rgba_unmultiplied(r, g, b, 70),
            None,
        );
        let [r, g, b, _] = plot.theme.foreground.to_array();
        paint_quad(
            window,
            bounds_from_rect(thumb),
            2.0,
            Color32::from_rgba_unmultiplied(r, g, b, 170),
            None,
        );
    }
}

/// 功能：绘制悬停（`paint_hover`）。
/// 输入：`plot`、`memory`、`area`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_hover` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_hover` 的实现时请同步检查调用方与回归测试。
fn paint_hover(plot: &Plot, memory: &PlotMemory, area: Rect, window: &mut Window, cx: &mut App) {
    let cursor = window.mouse_position();
    let cursor = pos2(cursor.x.as_f32(), cursor.y.as_f32());
    if cursor.x < area.min.x
        || cursor.x > area.max.x
        || cursor.y < area.min.y
        || cursor.y > area.max.y
    {
        return;
    }
    let transform = PlotTransform::new(memory.bounds, area)
        .with_camera(memory.camera_yaw, memory.camera_pitch)
        .with_camera_zoom(memory.camera_zoom)
        .with_view_rect(memory.view_rect);
    let mut closest: Option<(f32, gpui_plot_core::PlotHit)> = None;
    for (index, item) in plot.items.iter().enumerate() {
        if memory.is_hidden(index) {
            continue;
        }
        if let Some(hit) = item.find_closest(cursor, &transform, 14.0) {
            let distance = (hit.screen.x - cursor.x).hypot(hit.screen.y - cursor.y);
            if closest
                .as_ref()
                .is_none_or(|(best_distance, _)| distance < *best_distance)
            {
                closest = Some((distance, hit));
            }
        }
    }
    for overlay in &plot.overlays {
        let overlay_transform = PlotTransform::new(overlay.resolved_bounds(), area)
            .with_camera(memory.camera_yaw, memory.camera_pitch)
            .with_camera_zoom(memory.camera_zoom)
            .with_view_rect(memory.view_rect);
        for item in &overlay.items {
            if let Some(hit) = item.find_closest(cursor, &overlay_transform, 14.0) {
                let distance = (hit.screen.x - cursor.x).hypot(hit.screen.y - cursor.y);
                if closest
                    .as_ref()
                    .is_none_or(|(best_distance, _)| distance < *best_distance)
                {
                    closest = Some((distance, hit));
                }
            }
        }
    }
    let Some((_, hit)) = closest else {
        return;
    };
    paint_quad(
        window,
        Bounds::new(
            point(px(hit.screen.x - 4.0), px(hit.screen.y - 4.0)),
            size(px(8.0), px(8.0)),
        ),
        4.0,
        plot.theme.foreground,
        Some((1.0, plot.theme.background)),
    );

    let font_size = 11.0;
    let width = measure_text(&hit.label, font_size, window) + 14.0;
    let height = 24.0;
    let x = (cursor.x + 12.0).min(area.max.x - width).max(area.min.x);
    let y = (cursor.y + 12.0).min(area.max.y - height).max(area.min.y);
    paint_quad(
        window,
        Bounds::new(point(px(x), px(y)), size(px(width), px(height))),
        3.0,
        plot.theme.background,
        Some((1.0, plot.theme.axis)),
    );
    paint_text(
        &hit.label,
        point(px(x + 7.0), px(y + 5.0)),
        color_to_hsla(plot.theme.foreground),
        px(font_size),
        TextAlign::Left,
        window,
        cx,
    );
}

/// 功能：绘制网格并且坐标轴集合（`paint_grid_and_axes`）。
/// 输入：`plot`、`transform`、`bounds`、`area`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_grid_and_axes` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_grid_and_axes` 的实现时请同步检查调用方与回归测试。
fn paint_grid_and_axes(
    plot: &Plot,
    transform: &PlotTransform,
    bounds: Bounds<Pixels>,
    area: Rect,
    window: &mut Window,
    cx: &mut App,
) {
    if !plot.show_axes {
        return;
    }
    let theme = plot.theme;
    let data = transform.bounds();

    let x_ticks = ticks(data.min_x, data.max_x, plot.x_axis.tick_count());
    let y_ticks = ticks(data.min_y, data.max_y, plot.y_axis.tick_count());

    if plot.x_axis.show_grid() {
        for tick in &x_ticks {
            let x = transform.screen_x(*tick);
            stroke_line(
                window,
                &[pos2(x, area.min.y), pos2(x, area.max.y)],
                theme.grid,
                1.0,
            );
        }
    }
    if plot.y_axis.show_grid() {
        for tick in &y_ticks {
            let y = transform.screen_y(*tick);
            stroke_line(
                window,
                &[pos2(area.min.x, y), pos2(area.max.x, y)],
                theme.grid,
                1.0,
            );
        }
    }

    // 坐标轴。
    stroke_line(
        window,
        &[pos2(area.min.x, area.min.y), pos2(area.min.x, area.max.y)],
        theme.axis,
        1.0,
    );
    stroke_line(
        window,
        &[pos2(area.min.x, area.max.y), pos2(area.max.x, area.max.y)],
        theme.axis,
        1.0,
    );

    let y_label_x = area.min.x - 6.0;
    for tick in &y_ticks {
        paint_text(
            &plot.y_axis.format(*tick),
            point(px(y_label_x), px(transform.screen_y(*tick) - 6.0)),
            color_to_hsla(theme.foreground),
            px(11.),
            TextAlign::Right,
            window,
            cx,
        );
    }

    let x_label_y = area.max.y + 6.0;
    for tick in &x_ticks {
        paint_text(
            &plot.x_axis.format(*tick),
            point(px(transform.screen_x(*tick)), px(x_label_y)),
            color_to_hsla(theme.foreground),
            px(11.),
            TextAlign::Center,
            window,
            cx,
        );
    }

    if let Some(title) = plot.x_axis.title() {
        paint_text(
            title,
            point(px(area.max.x), px(area.max.y + 21.0)),
            color_to_hsla(theme.foreground),
            px(12.),
            TextAlign::Right,
            window,
            cx,
        );
    }
    if let Some(title) = plot.y_axis.title() {
        paint_text(
            title,
            point(px(area.min.x), px(area.min.y - 7.0)),
            color_to_hsla(theme.foreground),
            px(12.),
            TextAlign::Left,
            window,
            cx,
        );
    }

    let _ = bounds;
}

/// 功能：绘制形状（`paint_shape`）。
/// 输入：`shape`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_shape` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_shape` 的实现时请同步检查调用方与回归测试。
fn paint_shape(shape: &PlotShape, window: &mut Window, cx: &mut App) {
    match shape {
        PlotShape::Line { points, stroke } => {
            stroke_line(window, points, stroke.color, stroke.width);
        }
        PlotShape::Polygon {
            points,
            fill,
            stroke,
        } => {
            if let Some(fill) = fill {
                fill_polygon(window, points, *fill);
            }
            if let Some(stroke) = stroke {
                stroke_line(window, points, stroke.color, stroke.width);
                if points.len() >= 3 {
                    stroke_line(
                        window,
                        &[points[points.len() - 1], points[0]],
                        stroke.color,
                        stroke.width,
                    );
                }
            }
        }
        PlotShape::Circle {
            center,
            radius,
            fill,
            stroke,
        } => {
            let bounds = Bounds::new(
                point(px(center.x - radius), px(center.y - radius)),
                size(px(radius * 2.0), px(radius * 2.0)),
            );
            paint_quad(
                window,
                bounds,
                *radius,
                *fill,
                stroke.map(|stroke| (stroke.width, stroke.color)),
            );
        }
        PlotShape::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => {
            let bounds = bounds_from_rect(*rect);
            paint_quad(
                window,
                bounds,
                *radius,
                *fill,
                stroke.map(|stroke| (stroke.width, stroke.color)),
            );
        }
        PlotShape::Text {
            position,
            text,
            color,
            size,
            align,
        } => {
            let align = match align {
                PlotTextAlign::Left => TextAlign::Left,
                PlotTextAlign::Center => TextAlign::Center,
                PlotTextAlign::Right => TextAlign::Right,
            };
            paint_text(
                text,
                point(px(position.x), px(position.y)),
                color_to_hsla(*color),
                px(*size),
                align,
                window,
                cx,
            );
        }
    }
}

/// 功能：描边折线（`stroke_line`）。
/// 输入：`window`、`points`、`color`、`width`。
/// 返回：无返回值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`stroke_line` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `stroke_line` 的实现时请同步检查调用方与回归测试。
fn stroke_line(window: &mut Window, points: &[Pos2], color: Color32, width: f32) {
    if points.len() < 2 {
        return;
    }
    let mut builder = PathBuilder::stroke(px(width));
    let first = points[0];
    builder.move_to(point(px(first.x), px(first.y)));
    for p in &points[1..] {
        builder.line_to(point(px(p.x), px(p.y)));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color_to_hsla(color));
    }
}

/// 功能：填充多边形（`fill_polygon`）。
/// 输入：`window`、`points`、`color`。
/// 返回：无返回值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`fill_polygon` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `fill_polygon` 的实现时请同步检查调用方与回归测试。
fn fill_polygon(window: &mut Window, points: &[Pos2], color: Color32) {
    if points.len() < 3 {
        return;
    }
    let mut builder = PathBuilder::fill();
    let first = points[0];
    builder.move_to(point(px(first.x), px(first.y)));
    for p in &points[1..] {
        builder.line_to(point(px(p.x), px(p.y)));
    }
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color_to_hsla(color));
    }
}

/// 功能：绘制四边形（`paint_quad`）。
/// 输入：`window`、`bounds`、`radius`、`fill`、`border`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_quad` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_quad` 的实现时请同步检查调用方与回归测试。
fn paint_quad(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    fill: Color32,
    border: Option<(f32, Color32)>,
) {
    let (border_width, border_color) = border.unwrap_or((0.0, Color32::TRANSPARENT));
    window.paint_quad(quad(
        bounds,
        px(radius),
        color_to_hsla(fill),
        px(border_width),
        color_to_hsla(border_color),
        BorderStyle::default(),
    ));
}

/// 功能：范围从矩形（`bounds_from_rect`）。
/// 输入：`rect`。
/// 返回：返回 `Bounds<Pixels>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`bounds_from_rect` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `bounds_from_rect` 的实现时请同步检查调用方与回归测试。
fn bounds_from_rect(rect: Rect) -> Bounds<Pixels> {
    Bounds::new(
        point(px(rect.min.x), px(rect.min.y)),
        size(px(rect.width()), px(rect.height())),
    )
}

/// 功能：绘制文本（`paint_text`）。
/// 输入：`text`、`origin`、`color`、`font_size`、`align`、`window`、`cx`。
/// 返回：无返回值。
/// 行为：执行绘制流程并更新当前内存状态。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`paint_text` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `paint_text` 的实现时请同步检查调用方与回归测试。
fn paint_text(
    text: &str,
    origin: Point<Pixels>,
    color: Hsla,
    font_size: Pixels,
    align: TextAlign,
    window: &mut Window,
    cx: &mut App,
) {
    let line = shape_text(text, color, font_size, window);
    let origin = match align {
        TextAlign::Left => origin,
        TextAlign::Center => origin - point(line.width() / 2.0, px(0.0)),
        TextAlign::Right => origin - point(line.width(), px(0.0)),
    };
    let _ = line.paint(origin, font_size, align, None, window, cx);
}

/// 功能：形状文本（`shape_text`）。
/// 输入：`text`、`color`、`font_size`、`window`。
/// 返回：返回 `ShapedLine`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`shape_text` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `shape_text` 的实现时请同步检查调用方与回归测试。
fn shape_text(text: &str, color: Hsla, font_size: Pixels, window: &mut Window) -> ShapedLine {
    let text = SharedString::from(text.to_owned());
    let mut font = window.text_style().font();
    font.weight = FontWeight::NORMAL;
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text, font_size, &[run], None)
}

/// 功能：测量文本宽度（`measure_text`）。
/// 输入：`text`、`font_size`、`window`。
/// 返回：返回 `f32`。
/// 行为：测量文本或几何尺寸。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`measure_text` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `measure_text` 的实现时请同步检查调用方与回归测试。
fn measure_text(text: &str, font_size: f32, window: &mut Window) -> f32 {
    let color = Hsla {
        h: 0.0,
        s: 0.0,
        l: 1.0,
        a: 1.0,
    };
    shape_text(text, color, px(font_size), window)
        .width()
        .as_f32()
}

/// 功能：颜色转换为HSLA（`color_to_hsla`）。
/// 输入：`color`。
/// 返回：返回 `Hsla`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`color_to_hsla` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `color_to_hsla` 的实现时请同步检查调用方与回归测试。
pub(crate) fn color_to_hsla(color: Color32) -> Hsla {
    let [r, g, b, a] = color.to_array();
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
    .into()
}

/// 让编译器确认主题和边界在适配层中确实被使用。
/// 输入：`theme`、`area`。
/// 返回：返回 `bool`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`_theme_marker` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `_theme_marker` 的实现时请同步检查调用方与回归测试。
pub(crate) fn _theme_marker(theme: &PlotTheme, area: Rect) -> bool {
    theme.background.a() > 0 && area.width() >= 0.0
}
