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
    legend::{LegendOrientation, LegendPosition},
    legend_layout::{self, LegendLayout},
    plot::Plot,
    plot::PlotMemory,
    theme::PlotTheme,
};

const LEFT_GUTTER: f32 = 48.0;
const BOTTOM_GUTTER: f32 = 64.0;
const TOP_MARGIN: f32 = 28.0;
const TITLE_MARGIN: f32 = 18.0;
const SUBTITLE_MARGIN: f32 = 16.0;
const RIGHT_MARGIN: f32 = 12.0;
const LEGEND_GAP: f32 = 8.0;
const LEGEND_EDGE: f32 = 8.0;

pub(crate) fn plot_area(bounds: Bounds<Pixels>, extra_top: f32) -> Rect {
    plot_area_with_legend(bounds, extra_top, 0.0, 0.0, 0.0, 0.0)
}

fn plot_area_with_legend(
    bounds: Bounds<Pixels>,
    extra_top: f32,
    margin_top: f32,
    margin_bottom: f32,
    margin_left: f32,
    margin_right: f32,
) -> Rect {
    let left = bounds.origin.x.as_f32() + LEFT_GUTTER + margin_left;
    let right = bounds.origin.x.as_f32() + bounds.size.width.as_f32() - RIGHT_MARGIN - margin_right;
    let top = bounds.origin.y.as_f32() + TOP_MARGIN + extra_top + margin_top;
    let bottom =
        bounds.origin.y.as_f32() + bounds.size.height.as_f32() - BOTTOM_GUTTER - margin_bottom;
    Rect::from_min_max(
        pos2(left, top),
        pos2(right.max(left + 1.0), bottom.max(top + 1.0)),
    )
}

pub(crate) fn heading_extra_top(plot: &Plot) -> f32 {
    let title = if plot.title.is_some() {
        TITLE_MARGIN
    } else {
        0.0
    };
    let subtitle = if plot.subtitle.is_some() {
        SUBTITLE_MARGIN
    } else {
        0.0
    };
    title + subtitle
}

struct LegendPlan {
    entries: Vec<(usize, String, Color32)>,
    title: Option<String>,
    layout: LegendLayout,
    controls: bool,
    show_all_width: f32,
    hide_all_width: f32,
    margin_top: f32,
    margin_bottom: f32,
    margin_left: f32,
    margin_right: f32,
}

fn legend_entries(plot: &Plot) -> Vec<(usize, String, Color32)> {
    plot.items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let name = item.name()?.to_owned();
            let color = item.color()?;
            Some((index, name, color))
        })
        .collect()
}

fn legend_plan(
    plot: &Plot,
    bounds: Bounds<Pixels>,
    extra_top: f32,
    window: &mut Window,
) -> Option<LegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let title = plot.legend.title.clone();
    let text_width = entries
        .iter()
        .map(|(_, name, _)| measure_text(name, legend_layout::FONT_SIZE, window))
        .fold(0.0_f32, f32::max);
    let title_width = title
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
    let header_width = match (title_width, controls) {
        (Some(title), true) => Some(
            title
                + legend_layout::HEADER_GAP
                + show_all_width
                + legend_layout::BUTTON_GAP
                + hide_all_width,
        ),
        (Some(title), false) => Some(title),
        (None, true) => Some(show_all_width + legend_layout::BUTTON_GAP + hide_all_width),
        (None, false) => None,
    };
    let horizontal = plot.legend.orientation == LegendOrientation::Horizontal;
    let base_area = plot_area(bounds, extra_top);
    if matches!(
        plot.legend.position,
        LegendPosition::Left | LegendPosition::Right
    ) {
        let title_height = if header_width.is_some() {
            legend_layout::ROW_HEIGHT + legend_layout::TITLE_GAP
        } else {
            0.0
        };
        let content_height = legend_layout::PADDING * 2.0
            + title_height
            + entries.len() as f32 * legend_layout::ROW_HEIGHT;
        let scrollable = content_height > base_area.height();
        let auto_width = legend_layout::PADDING * 2.0
            + legend_layout::SWATCH
            + legend_layout::GAP
            + text_width.max(header_width.unwrap_or(0.0))
            + if scrollable {
                legend_layout::SCROLLBAR_WIDTH
            } else {
                0.0
            };
        let panel_width = plot.legend.width.unwrap_or(auto_width);
        let layout = legend_layout::dock(header_width, entries.len(), panel_width);
        let (margin_left, margin_right) = if plot.legend.position == LegendPosition::Left {
            (layout.width + LEGEND_GAP + LEGEND_EDGE, 0.0)
        } else {
            (0.0, layout.width + LEGEND_GAP + LEGEND_EDGE)
        };
        return Some(LegendPlan {
            entries,
            title,
            layout,
            controls,
            show_all_width,
            hide_all_width,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left,
            margin_right,
        });
    }
    let (max_width, max_height) = match plot.legend.position {
        position if position.is_outside() => (
            (bounds.size.width.as_f32() - 16.0).max(120.0),
            (base_area.height() * 0.35).max(60.0),
        ),
        _ => (
            (base_area.width() * 0.5).max(120.0),
            (base_area.height() * 0.5).max(60.0),
        ),
    };
    let layout = legend_layout::layout(
        header_width,
        text_width,
        entries.len(),
        horizontal,
        max_width,
        max_height,
    );
    let (margin_top, margin_bottom, margin_left, margin_right) =
        if plot.legend.position.is_outside() {
            match plot.legend.position {
                LegendPosition::TopLeft | LegendPosition::Top | LegendPosition::TopRight => {
                    (layout.height + LEGEND_GAP + LEGEND_EDGE, 0.0, 0.0, 0.0)
                }
                LegendPosition::BottomLeft
                | LegendPosition::Bottom
                | LegendPosition::BottomRight => {
                    (0.0, layout.height + LEGEND_GAP + LEGEND_EDGE, 0.0, 0.0)
                }
                _ => (0.0, 0.0, 0.0, 0.0),
            }
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
    Some(LegendPlan {
        entries,
        title,
        layout,
        controls,
        show_all_width,
        hide_all_width,
        margin_top,
        margin_bottom,
        margin_left,
        margin_right,
    })
}

fn legend_plan_in_area(plot: &Plot, area: Rect, window: &mut Window) -> Option<LegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let title = plot.legend.title.clone();
    let text_width = entries
        .iter()
        .map(|(_, name, _)| measure_text(name, legend_layout::FONT_SIZE, window))
        .fold(0.0_f32, f32::max);
    let title_width = title
        .as_ref()
        .map(|title| measure_text(title, legend_layout::FONT_SIZE + 1.0, window));
    let layout = legend_layout::layout(
        title_width,
        text_width,
        entries.len(),
        plot.legend.orientation == LegendOrientation::Horizontal,
        (area.width() * 0.5).max(120.0),
        (area.height() * 0.5).max(60.0),
    );
    Some(LegendPlan {
        entries,
        title,
        layout,
        controls: false,
        show_all_width: 0.0,
        hide_all_width: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        margin_left: 0.0,
        margin_right: 0.0,
    })
}

pub(crate) fn paint_plot(
    plot: &Plot,
    memory: &mut PlotMemory,
    bounds: Bounds<Pixels>,
    hovered: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let extra_top = heading_extra_top(plot);
    let plan = legend_plan(plot, bounds, extra_top, window);
    let (margin_top, margin_bottom) = plan
        .as_ref()
        .map(|plan| (plan.margin_top, plan.margin_bottom))
        .unwrap_or((0.0, 0.0));
    let own_left = LEFT_GUTTER + plan.as_ref().map(|plan| plan.margin_left).unwrap_or(0.0);
    let own_right = RIGHT_MARGIN + plan.as_ref().map(|plan| plan.margin_right).unwrap_or(0.0);
    let (left_inset, right_inset, alignment_changed) = if let Some(handle) = &plot.area_alignment {
        let (left, right, changed) = {
            let mut alignment = handle.lock().unwrap_or_else(|error| error.into_inner());
            alignment.update(plot.id.as_ref(), own_left, own_right)
        };
        (left, right, changed)
    } else {
        (own_left, own_right, false)
    };
    let area = plot_area_with_legend(
        bounds,
        extra_top,
        margin_top,
        margin_bottom,
        left_inset - LEFT_GUTTER,
        right_inset - RIGHT_MARGIN,
    );
    memory.plot_area = Some(area);
    if alignment_changed {
        let view = window.current_view();
        cx.notify(view);
    }
    paint_plot_in_area(
        plot,
        memory,
        bounds,
        area,
        plan.as_ref(),
        hovered,
        window,
        cx,
    );
}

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
        if let Ok(shared) = shared_x.lock() {
            let shared_x = (shared.min_x, shared.max_x);
            if memory.last_shared_x != Some(shared_x) {
                memory.bounds.min_x = shared_x.0;
                memory.bounds.max_x = shared_x.1;
                memory.last_shared_x = Some(shared_x);
            }
        }
    }
    if let Some(shared_y) = &plot.shared_y {
        if let Ok(shared) = shared_y.lock() {
            let shared_y = (shared.min_y, shared.max_y);
            if memory.last_shared_y != Some(shared_y) {
                memory.bounds.min_y = shared_y.0;
                memory.bounds.max_y = shared_y.1;
                memory.last_shared_y = Some(shared_y);
            }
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
            if let Ok(mut shared) = shared_x.lock() {
                shared.min_x = current.0;
                shared.max_x = current.1;
                memory.last_shared_x = Some(current);
            }
        }
    }
    if let Some(shared_y) = &plot.shared_y {
        let current = (memory.bounds.min_y, memory.bounds.max_y);
        if memory.last_shared_y != Some(current) {
            if let Ok(mut shared) = shared_y.lock() {
                shared.min_y = current.0;
                shared.max_y = current.1;
                memory.last_shared_y = Some(current);
            }
        }
    }
}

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
    let (mut x, mut y) = match plot.legend.position {
        LegendPosition::TopLeft => (
            bounds.origin.x.as_f32() + LEGEND_EDGE,
            area.min.y - LEGEND_GAP - height,
        ),
        LegendPosition::Top => (
            bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5 - width * 0.5,
            area.min.y - LEGEND_GAP - height,
        ),
        LegendPosition::TopRight => (
            bounds.origin.x.as_f32() + bounds.size.width.as_f32() - width - LEGEND_EDGE,
            area.min.y - LEGEND_GAP - height,
        ),
        LegendPosition::BottomLeft => (
            bounds.origin.x.as_f32() + LEGEND_EDGE,
            area.max.y + BOTTOM_GUTTER + LEGEND_GAP,
        ),
        LegendPosition::Bottom => (
            bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5 - width * 0.5,
            area.max.y + BOTTOM_GUTTER + LEGEND_GAP,
        ),
        LegendPosition::BottomRight => (
            bounds.origin.x.as_f32() + bounds.size.width.as_f32() - width - LEGEND_EDGE,
            area.max.y + BOTTOM_GUTTER + LEGEND_GAP,
        ),
        LegendPosition::Left => (
            area.min.x - LEFT_GUTTER - LEGEND_GAP - width,
            area.center().y - height * 0.5,
        ),
        LegendPosition::Right => (area.max.x + LEGEND_GAP, area.center().y - height * 0.5),
        LegendPosition::InsideTopLeft => (area.min.x + 8.0, area.min.y + 8.0),
        LegendPosition::InsideTopRight => (area.max.x - width - 8.0, area.min.y + 8.0),
        LegendPosition::InsideBottomLeft => (area.min.x + 8.0, area.max.y - height - 8.0),
        LegendPosition::InsideBottomRight => (area.max.x - width - 8.0, area.max.y - height - 8.0),
    };
    let max_x = (bounds.origin.x.as_f32() + bounds.size.width.as_f32() - width - 4.0)
        .max(bounds.origin.x.as_f32() + 4.0);
    let max_y = (bounds.origin.y.as_f32() + bounds.size.height.as_f32() - height - 4.0)
        .max(bounds.origin.y.as_f32() + 4.0);
    x = x.clamp(bounds.origin.x.as_f32() + 4.0, max_x);
    y = y.clamp(bounds.origin.y.as_f32() + 4.0, max_y);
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
    let (x, y) = match plot.legend.position {
        LegendPosition::Left => (area.min.x - LEFT_GUTTER - LEGEND_GAP - width, area.min.y),
        _ => (area.max.x + LEGEND_GAP, area.min.y),
    };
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

fn bounds_from_rect(rect: Rect) -> Bounds<Pixels> {
    Bounds::new(
        point(px(rect.min.x), px(rect.min.y)),
        size(px(rect.width()), px(rect.height())),
    )
}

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
pub(crate) fn _theme_marker(theme: &PlotTheme, area: Rect) -> bool {
    theme.background.a() > 0 && area.width() >= 0.0
}
