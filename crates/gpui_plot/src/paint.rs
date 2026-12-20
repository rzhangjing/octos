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

pub(crate) fn plot_area(bounds: Bounds<Pixels>, extra_top: f32) -> Rect {
    let left = bounds.origin.x.as_f32() + LEFT_GUTTER;
    let right = bounds.origin.x.as_f32() + bounds.size.width.as_f32() - RIGHT_MARGIN;
    let top = bounds.origin.y.as_f32() + TOP_MARGIN + extra_top;
    let bottom = bounds.origin.y.as_f32() + bounds.size.height.as_f32() - BOTTOM_GUTTER;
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

pub(crate) fn paint_plot(
    plot: &Plot,
    memory: &mut PlotMemory,
    bounds: Bounds<Pixels>,
    hovered: bool,
    window: &mut Window,
    cx: &mut App,
) {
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

    let area = plot_area(bounds, heading_extra_top(plot));
    let transform =
        PlotTransform::new(memory.bounds, area).with_camera(memory.camera_yaw, memory.camera_pitch);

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

            paint_legend(plot, area, memory, window, cx);

            for overlay in &plot.overlays {
                let mut overlay_memory = PlotMemory::new(overlay.initial_bounds());
                overlay_memory.camera_yaw = memory.camera_yaw;
                overlay_memory.camera_pitch = memory.camera_pitch;
                paint_plot(overlay, &mut overlay_memory, bounds, false, window, cx);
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
                            .with_camera(memory.camera_yaw, memory.camera_pitch);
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
    area: Rect,
    memory: &mut PlotMemory,
    window: &mut Window,
    cx: &mut App,
) {
    if !plot.legend.visible {
        return;
    }
    let entries = plot
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let name = item.name()?.to_owned();
            let color = item.color()?;
            Some((index, name, color))
        })
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return;
    }

    let font_size = 11.0;
    let row_height = 17.0;
    let padding = 7.0;
    let swatch = 10.0;
    let gap = 6.0;
    let entry_gap = 12.0;
    let text_width = entries
        .iter()
        .map(|(_, name, _)| measure_text(name, font_size, window))
        .fold(0.0_f32, f32::max);
    let title = plot.legend.title.as_deref();
    let title_width = title
        .map(|title| measure_text(title, font_size + 1.0, window))
        .unwrap_or(0.0);
    let horizontal = plot.legend.orientation == LegendOrientation::Horizontal;
    let content_width = if horizontal {
        padding * 2.0
            + entries.len() as f32 * (swatch + gap + text_width)
            + entries.len().saturating_sub(1) as f32 * entry_gap
    } else {
        padding * 2.0 + swatch + gap + text_width
    };
    let width = content_width.max(padding * 2.0 + title_width);
    let title_height = if title.is_some() {
        row_height + 2.0
    } else {
        0.0
    };
    let height = padding * 2.0
        + title_height
        + if horizontal {
            row_height
        } else {
            row_height * entries.len() as f32
        };
    let margin = 8.0;
    let (x, y) = match plot.legend.position {
        LegendPosition::TopRight => (area.max.x - width - margin, area.min.y + margin),
        LegendPosition::TopLeft => (area.min.x + margin, area.min.y + margin),
        LegendPosition::BottomRight => (area.max.x - width - margin, area.max.y - height - margin),
        LegendPosition::BottomLeft => (area.min.x + margin, area.max.y - height - margin),
    };
    let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
    paint_quad(
        window,
        bounds,
        2.0,
        plot.theme.background,
        Some((1.0, plot.theme.axis)),
    );
    memory.legend_hits.clear();
    if let Some(title) = title {
        paint_text(
            title,
            point(px(x + padding), px(y + padding)),
            color_to_hsla(plot.theme.foreground),
            px(font_size + 1.0),
            TextAlign::Left,
            window,
            cx,
        );
    }
    for (row_index, (index, name, color)) in entries.iter().enumerate() {
        let row_y = y
            + padding
            + title_height
            + if horizontal {
                0.0
            } else {
                row_index as f32 * row_height
            };
        let entry_x = if horizontal {
            x + padding + row_index as f32 * (swatch + gap + text_width + entry_gap)
        } else {
            x
        };
        let entry_width = if horizontal {
            swatch + gap + text_width
        } else {
            width
        };
        let swatch_x = if horizontal { entry_x } else { x + padding };
        memory.legend_hits.push((
            Rect::from_min_size(pos2(entry_x, row_y), emath::vec2(entry_width, row_height)),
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
                point(px(swatch_x), px(row_y + 3.0)),
                size(px(swatch), px(swatch)),
            ),
            1.0,
            visible_color,
            None,
        );
        paint_text(
            name,
            point(
                px(if horizontal {
                    entry_x + swatch + gap
                } else {
                    x + padding + swatch + gap
                }),
                px(row_y),
            ),
            color_to_hsla(plot.theme.foreground),
            px(font_size),
            TextAlign::Left,
            window,
            cx,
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
    let transform =
        PlotTransform::new(memory.bounds, area).with_camera(memory.camera_yaw, memory.camera_pitch);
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
            .with_camera(memory.camera_yaw, memory.camera_pitch);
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
