//! SVG 导出。

use std::fmt::Write as _;

use ecolor::Color32;
use emath::{Rect, pos2};
use gpui_plot_core::{PlotShape, PlotStroke, PlotTransform, TextAlign};

use crate::{
    Plot,
    axis::ticks,
    legend::{LegendOrientation, LegendPosition},
    legend_layout::{self, LegendLayout},
    theme::PlotTheme,
};

struct ExportLegendPlan {
    entries: Vec<(String, Color32)>,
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

fn export_legend_entries(plot: &Plot) -> Vec<(String, Color32)> {
    plot.items
        .iter()
        .filter_map(|item| Some((item.name()?.to_owned(), item.color()?)))
        .collect()
}

fn export_legend_plan(plot: &Plot, base_area: Rect, width: f32) -> Option<ExportLegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = export_legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let title = plot.legend.title.clone();
    let text_width = entries
        .iter()
        .map(|(name, _)| name.chars().count() as f32 * 6.5)
        .fold(0.0_f32, f32::max);
    let title_width = title
        .as_ref()
        .map(|title| title.chars().count() as f32 * 6.5);
    let controls = plot.legend.show_controls;
    let show_all_width = if controls {
        legend_layout::SHOW_ALL_LABEL.chars().count() as f32 * 8.0
            + legend_layout::BUTTON_PADDING * 2.0
    } else {
        0.0
    };
    let hide_all_width = if controls {
        legend_layout::HIDE_ALL_LABEL.chars().count() as f32 * 8.0
            + legend_layout::BUTTON_PADDING * 2.0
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
            (layout.width + 8.0 + 8.0, 0.0)
        } else {
            (0.0, layout.width + 8.0 + 8.0)
        };
        return Some(ExportLegendPlan {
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
            (width - 16.0).max(120.0),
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
        plot.legend.orientation == LegendOrientation::Horizontal,
        max_width,
        max_height,
    );
    let (margin_top, margin_bottom, margin_left, margin_right) =
        if plot.legend.position.is_outside() {
            match plot.legend.position {
                LegendPosition::TopLeft | LegendPosition::Top | LegendPosition::TopRight => {
                    (layout.height + 8.0 + 8.0, 0.0, 0.0, 0.0)
                }
                LegendPosition::BottomLeft
                | LegendPosition::Bottom
                | LegendPosition::BottomRight => (0.0, layout.height + 8.0 + 8.0, 0.0, 0.0),
                _ => (0.0, 0.0, 0.0, 0.0),
            }
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
    Some(ExportLegendPlan {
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

fn export_legend_plan_in_area(plot: &Plot, area: Rect) -> Option<ExportLegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = export_legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let title = plot.legend.title.clone();
    let text_width = entries
        .iter()
        .map(|(name, _)| name.chars().count() as f32 * 6.5)
        .fold(0.0_f32, f32::max);
    let title_width = title
        .as_ref()
        .map(|title| title.chars().count() as f32 * 6.5);
    let layout = legend_layout::layout(
        title_width,
        text_width,
        entries.len(),
        plot.legend.orientation == LegendOrientation::Horizontal,
        (area.width() * 0.5).max(120.0),
        (area.height() * 0.5).max(60.0),
    );
    Some(ExportLegendPlan {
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

/// 将 Plot 导出为 SVG。
pub fn svg(plot: &Plot, width: f32, height: f32) -> String {
    let width = width.max(64.0);
    let height = height.max(64.0);
    let left = 58.0;
    let right = 20.0;
    let base_top = 26.0
        + if plot.title.is_some() { 18.0 } else { 0.0 }
        + if plot.subtitle.is_some() { 16.0 } else { 0.0 };
    let base_bottom = 44.0;
    let base_area = Rect::from_min_max(
        pos2(left, base_top),
        pos2(
            (width - right).max(left + 1.0),
            (height - base_bottom).max(base_top + 1.0),
        ),
    );
    let legend_plan = export_legend_plan(plot, base_area, width);
    let (margin_top, margin_bottom, margin_left, margin_right) = legend_plan
        .as_ref()
        .map(|plan| {
            (
                plan.margin_top,
                plan.margin_bottom,
                plan.margin_left,
                plan.margin_right,
            )
        })
        .unwrap_or((0.0, 0.0, 0.0, 0.0));
    let top = base_top + margin_top;
    let area = Rect::from_min_max(
        pos2(left + margin_left, top),
        pos2(
            (width - right - margin_right).max(left + margin_left + 1.0),
            (height - base_bottom - margin_bottom).max(top + 1.0),
        ),
    );
    let mut bounds = plot.initial_bounds();
    if let Some(shared_x) = &plot.shared_x {
        if let Ok(shared) = shared_x.lock() {
            bounds.min_x = shared.min_x;
            bounds.max_x = shared.max_x;
        }
    }
    if let Some(shared_y) = &plot.shared_y {
        if let Ok(shared) = shared_y.lock() {
            bounds.min_y = shared.min_y;
            bounds.max_y = shared.max_y;
        }
    }
    let transform = PlotTransform::new(bounds, area);
    let theme = plot.theme;
    let mut output = String::new();
    let _ = write!(
        output,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\">"
    );
    let _ = write!(
        output,
        "<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>",
        hex(theme.background)
    );
    if let Some(title) = plot.title.as_deref() {
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"18\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"14\" fill=\"{}\">{}</text>",
            width * 0.5,
            hex(theme.foreground),
            escape(title)
        );
    }
    if let Some(subtitle) = plot.subtitle.as_deref() {
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"{}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"{}\">{}</text>",
            width * 0.5,
            if plot.title.is_some() { 35.0 } else { 18.0 },
            hex(theme.foreground),
            escape(subtitle)
        );
    }
    let _ = write!(
        output,
        "<clipPath id=\"gpui-plot-area\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\"/></clipPath>",
        area.min.x,
        area.min.y,
        area.width(),
        area.height()
    );

    if plot.show_axes {
        let x_ticks = ticks(bounds.min_x, bounds.max_x, plot.x_axis.tick_count());
        let y_ticks = ticks(bounds.min_y, bounds.max_y, plot.y_axis.tick_count());
        if plot.x_axis.show_grid() {
            for tick in &x_ticks {
                let x = transform.screen_x(*tick);
                let _ = write!(
                    output,
                    "<line x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>",
                    area.min.y,
                    area.max.y,
                    hex(theme.grid)
                );
            }
        }
        if plot.y_axis.show_grid() {
            for tick in &y_ticks {
                let y = transform.screen_y(*tick);
                let _ = write!(
                    output,
                    "<line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"{}\" stroke-width=\"1\"/>",
                    area.min.x,
                    area.max.x,
                    hex(theme.grid)
                );
            }
        }
        let _ = write!(
            output,
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>",
            area.min.x,
            area.min.y,
            area.min.x,
            area.max.y,
            hex(theme.axis)
        );
        let _ = write!(
            output,
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>",
            area.min.x,
            area.max.y,
            area.max.x,
            area.max.y,
            hex(theme.axis)
        );
        for tick in &y_ticks {
            let y = transform.screen_y(*tick);
            let _ = write!(
                output,
                "<text x=\"{:.2}\" y=\"{y:.2}\" text-anchor=\"end\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{}\">{}</text>",
                area.min.x - 6.0,
                hex(theme.foreground),
                escape(&plot.y_axis.format(*tick))
            );
        }
        for tick in &x_ticks {
            let x = transform.screen_x(*tick);
            let _ = write!(
                output,
                "<text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{}\">{}</text>",
                area.max.y + 17.0,
                hex(theme.foreground),
                escape(&plot.x_axis.format(*tick))
            );
        }
        if let Some(title) = plot.y_axis.title() {
            let _ = write!(
                output,
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" font-family=\"sans-serif\" font-size=\"12\" fill=\"{}\">{}</text>",
                area.min.x,
                top - 8.0,
                hex(theme.foreground),
                escape(title)
            );
        }
        if let Some(title) = plot.x_axis.title() {
            let _ = write!(
                output,
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" font-family=\"sans-serif\" font-size=\"12\" fill=\"{}\">{}</text>",
                area.max.x,
                height - 8.0,
                hex(theme.foreground),
                escape(title)
            );
        }
    }

    let _ = write!(output, "<g clip-path=\"url(#gpui-plot-area)\">");
    let mut overlay_legends = String::new();
    let mut shapes = Vec::new();
    for item in &plot.items {
        item.shapes(&transform, &mut shapes);
    }
    for shape in &shapes {
        output.push_str(&shape_to_svg(shape));
    }
    for overlay in &plot.overlays {
        let mut overlay_bounds = overlay.initial_bounds();
        if let Some(shared_x) = &overlay.shared_x {
            if let Ok(shared) = shared_x.lock() {
                overlay_bounds.min_x = shared.min_x;
                overlay_bounds.max_x = shared.max_x;
            }
        }
        if let Some(shared_y) = &overlay.shared_y {
            if let Ok(shared) = shared_y.lock() {
                overlay_bounds.min_y = shared.min_y;
                overlay_bounds.max_y = shared.max_y;
            }
        }
        let overlay_transform = PlotTransform::new(overlay_bounds, area);
        let mut overlay_shapes = Vec::new();
        for item in &overlay.items {
            item.shapes(&overlay_transform, &mut overlay_shapes);
        }
        for shape in &overlay_shapes {
            output.push_str(&shape_to_svg(shape));
        }
        if let Some(plan) = export_legend_plan_in_area(overlay, area) {
            overlay_legends.push_str(&legend_to_svg(
                overlay,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(width, height)),
                area,
                &plan,
                overlay.theme,
            ));
        }
    }
    output.push_str("</g>");
    output.push_str(&overlay_legends);
    if let Some(plan) = &legend_plan {
        output.push_str(&legend_to_svg(
            plot,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(width, height)),
            area,
            plan,
            theme,
        ));
    }
    output.push_str("</svg>");
    output
}

fn shape_to_svg(shape: &PlotShape) -> String {
    match shape {
        PlotShape::Line { points, stroke } => {
            if points.len() < 2 {
                return String::new();
            }
            let points = points
                .iter()
                .map(|point| format!("{:.2},{:.2}", point.x, point.y))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "<polyline points=\"{points}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"{} />",
                hex(stroke.color),
                stroke.width,
                stroke_opacity(*stroke)
            )
        }
        PlotShape::Polygon {
            points,
            fill,
            stroke,
        } => {
            if points.len() < 3 {
                return String::new();
            }
            let points = points
                .iter()
                .map(|point| format!("{:.2},{:.2}", point.x, point.y))
                .collect::<Vec<_>>()
                .join(" ");
            let fill = fill
                .map(|color| format!("fill=\"{}\"{}", hex(color), fill_opacity(color)))
                .unwrap_or_else(|| "fill=\"none\"".to_string());
            let stroke = stroke
                .map(|stroke| {
                    format!(
                        " stroke=\"{}\" stroke-width=\"{:.2}\"{}",
                        hex(stroke.color),
                        stroke.width,
                        stroke_opacity(stroke)
                    )
                })
                .unwrap_or_default();
            format!("<polygon points=\"{points}\" {fill}{stroke} />")
        }
        PlotShape::Circle {
            center,
            radius,
            fill,
            stroke,
        } => {
            let stroke = stroke
                .map(|stroke| {
                    format!(
                        " stroke=\"{}\" stroke-width=\"{:.2}\"{}",
                        hex(stroke.color),
                        stroke.width,
                        stroke_opacity(stroke)
                    )
                })
                .unwrap_or_default();
            format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"{} />",
                center.x,
                center.y,
                radius,
                hex(*fill),
                stroke
            )
        }
        PlotShape::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => {
            let stroke = stroke
                .map(|stroke| {
                    format!(
                        " stroke=\"{}\" stroke-width=\"{:.2}\"{}",
                        hex(stroke.color),
                        stroke.width,
                        stroke_opacity(stroke)
                    )
                })
                .unwrap_or_default();
            format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{}\"{} />",
                rect.min.x,
                rect.min.y,
                rect.width(),
                rect.height(),
                radius,
                hex(*fill),
                stroke
            )
        }
        PlotShape::Text {
            position,
            text,
            color,
            size,
            align,
        } => {
            let anchor = match align {
                TextAlign::Left => "start",
                TextAlign::Center => "middle",
                TextAlign::Right => "end",
            };
            format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"{:.1}\" fill=\"{}\">{}</text>",
                position.x,
                position.y,
                size,
                hex(*color),
                escape(text)
            )
        }
    }
}

fn legend_controls_svg(
    plan: &ExportLegendPlan,
    x: f32,
    y: f32,
    width: f32,
    theme: PlotTheme,
) -> String {
    if !plan.controls {
        return String::new();
    }
    let button_y = y + legend_layout::PADDING;
    let hide_x = x + width - legend_layout::PADDING - plan.hide_all_width;
    let show_x = hide_x - legend_layout::BUTTON_GAP - plan.show_all_width;
    let mut output = String::new();
    for (label, button_x, button_width) in [
        (legend_layout::SHOW_ALL_LABEL, show_x, plan.show_all_width),
        (legend_layout::HIDE_ALL_LABEL, hide_x, plan.hide_all_width),
    ] {
        let _ = write!(
            output,
            "<rect x=\"{button_x:.2}\" y=\"{button_y:.2}\" width=\"{button_width:.2}\" height=\"{:.2}\" rx=\"4\" fill=\"{}\" fill-opacity=\"0.4\" stroke=\"{}\" stroke-opacity=\"0.7\"/>",
            legend_layout::BUTTON_HEIGHT,
            hex(theme.axis),
            hex(theme.foreground)
        );
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"10\" fill=\"{}\">{}</text>",
            button_x + button_width * 0.5,
            button_y + legend_layout::BUTTON_HEIGHT * 0.5,
            hex(theme.foreground),
            escape(label)
        );
    }
    output
}

fn dock_legend_to_svg(
    plot: &Plot,
    area: Rect,
    plan: &ExportLegendPlan,
    theme: PlotTheme,
) -> String {
    let layout = &plan.layout;
    let width = layout.width;
    let panel_height = area.height().max(1.0);
    let x = if plot.legend.position == LegendPosition::Left {
        area.min.x - 58.0 - 8.0 - width
    } else {
        area.max.x + 8.0
    };
    let y = area.min.y;
    let mut output = format!(
        "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{width:.2}\" height=\"{panel_height:.2}\" fill=\"{}\" fill-opacity=\"0.85\" stroke=\"{}\" stroke-width=\"1\"/>",
        hex(theme.background),
        hex(theme.axis)
    );
    if let Some(title) = plan.title.as_deref() {
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"{:.2}\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"{}\">{}</text>",
            x + legend_layout::PADDING,
            y + legend_layout::PADDING + legend_layout::ROW_HEIGHT * 0.5,
            hex(theme.foreground),
            escape(title)
        );
    }
    output.push_str(&legend_controls_svg(plan, x, y, width, theme));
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
    let viewport_width = (width - legend_layout::PADDING * 2.0 - scrollbar_width).max(1.0);
    let viewport_x = x + legend_layout::PADDING;
    let _ = write!(
        output,
        "<clipPath id=\"gpui-plot-legend-viewport\"><rect x=\"{viewport_x:.2}\" y=\"{viewport_top:.2}\" width=\"{viewport_width:.2}\" height=\"{viewport_height:.2}\"/></clipPath>"
    );
    output.push_str("<g clip-path=\"url(#gpui-plot-legend-viewport)\">");
    for (row, (name, color)) in plan.entries.iter().enumerate() {
        let row_y = viewport_top + row as f32 * legend_layout::ROW_HEIGHT;
        if row_y + legend_layout::ROW_HEIGHT <= viewport_top
            || row_y >= viewport_top + viewport_height
        {
            continue;
        }
        let cy = row_y + legend_layout::ROW_HEIGHT * 0.5;
        let _ = write!(
            output,
            "<rect x=\"{viewport_x:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
            cy - legend_layout::SWATCH * 0.5,
            legend_layout::SWATCH,
            legend_layout::SWATCH,
            hex(*color)
        );
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"{cy:.2}\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{}\">{}</text>",
            viewport_x + legend_layout::SWATCH + legend_layout::GAP,
            hex(theme.foreground),
            escape(name)
        );
    }
    output.push_str("</g>");
    if has_scrollbar {
        let track_x = x + width - legend_layout::PADDING - 4.0;
        let thumb_height = legend_layout::scrollbar_thumb_height(viewport_height, content_height);
        let _ = write!(
            output,
            "<rect x=\"{track_x:.2}\" y=\"{viewport_top:.2}\" width=\"4\" height=\"{viewport_height:.2}\" fill=\"{}\" fill-opacity=\"0.28\"/>",
            hex(theme.axis)
        );
        let _ = write!(
            output,
            "<rect x=\"{track_x:.2}\" y=\"{viewport_top:.2}\" width=\"4\" height=\"{thumb_height:.2}\" fill=\"{}\" fill-opacity=\"0.67\"/>",
            hex(theme.foreground)
        );
    }
    output
}

fn legend_to_svg(
    plot: &Plot,
    bounds: Rect,
    area: Rect,
    plan: &ExportLegendPlan,
    theme: PlotTheme,
) -> String {
    if matches!(
        plot.legend.position,
        LegendPosition::Left | LegendPosition::Right
    ) {
        return dock_legend_to_svg(plot, area, plan, theme);
    }
    let layout = &plan.layout;
    let width = layout.width;
    let height = layout.height;
    let (mut x, mut y) = match plot.legend.position {
        LegendPosition::TopLeft => (bounds.min.x + 8.0, area.min.y - 8.0 - height),
        LegendPosition::Top => (bounds.center().x - width * 0.5, area.min.y - 8.0 - height),
        LegendPosition::TopRight => (bounds.max.x - width - 8.0, area.min.y - 8.0 - height),
        LegendPosition::BottomLeft => (bounds.min.x + 8.0, area.max.y + 44.0 + 8.0),
        LegendPosition::Bottom => (bounds.center().x - width * 0.5, area.max.y + 44.0 + 8.0),
        LegendPosition::BottomRight => (bounds.max.x - width - 8.0, area.max.y + 44.0 + 8.0),
        LegendPosition::Left => (
            area.min.x - 58.0 - 8.0 - width,
            area.center().y - height * 0.5,
        ),
        LegendPosition::Right => (area.max.x + 8.0, area.center().y - height * 0.5),
        LegendPosition::InsideTopLeft => (area.min.x + 8.0, area.min.y + 8.0),
        LegendPosition::InsideTopRight => (area.max.x - width - 8.0, area.min.y + 8.0),
        LegendPosition::InsideBottomLeft => (area.min.x + 8.0, area.max.y - height - 8.0),
        LegendPosition::InsideBottomRight => (area.max.x - width - 8.0, area.max.y - height - 8.0),
    };
    let max_x = (bounds.max.x - width - 4.0).max(bounds.min.x + 4.0);
    let max_y = (bounds.max.y - height - 4.0).max(bounds.min.y + 4.0);
    x = x.clamp(bounds.min.x + 4.0, max_x);
    y = y.clamp(bounds.min.y + 4.0, max_y);
    let mut output = format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"0.85\" stroke=\"{}\" stroke-width=\"1\"/>",
        x,
        y,
        width,
        height,
        hex(theme.background),
        hex(theme.axis)
    );
    if let Some(title) = plan.title.as_deref() {
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"{:.2}\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"{}\">{}</text>",
            x + legend_layout::PADDING,
            y + legend_layout::PADDING + legend_layout::ROW_HEIGHT * 0.5,
            hex(theme.foreground),
            escape(title)
        );
    }
    output.push_str(&legend_controls_svg(plan, x, y, width, theme));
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
            let (name, color) = &plan.entries[*entry_index];
            let cy = row_y + legend_layout::ROW_HEIGHT * 0.5;
            let _ = write!(
                output,
                "<rect x=\"{entry_x:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
                cy - legend_layout::SWATCH * 0.5,
                legend_layout::SWATCH,
                legend_layout::SWATCH,
                hex(*color)
            );
            let _ = write!(
                output,
                "<text x=\"{:.2}\" y=\"{cy:.2}\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{}\">{}</text>",
                entry_x + legend_layout::SWATCH + legend_layout::GAP,
                hex(theme.foreground),
                escape(name)
            );
        }
    }
    output
}

fn hex(color: Color32) -> String {
    let [r, g, b, _] = color.to_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn fill_opacity(color: Color32) -> String {
    let alpha = f32::from(color.a()) / 255.0;
    if color.a() == 255 {
        String::new()
    } else {
        format!(" fill-opacity=\"{alpha:.3}\"")
    }
}

fn stroke_opacity(stroke: PlotStroke) -> String {
    let alpha = f32::from(stroke.color.a()) / 255.0;
    if stroke.color.a() == 255 {
        String::new()
    } else {
        format!(" stroke-opacity=\"{alpha:.3}\"")
    }
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Legend, Line, Plot, PlotBounds, PlotPoint, PlotPoints};

    #[test]
    fn exports_shapes_and_axes() {
        let plot = Plot::new("export").build(|ui| {
            ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
            ui.line(
                Line::new(PlotPoints::from(vec![
                    PlotPoint::new(0.0, 0.0),
                    PlotPoint::new(1.0, 1.0),
                ]))
                .name("line"),
            );
        });
        let output = svg(&plot, 640.0, 480.0);
        assert!(output.starts_with("<svg"));
        assert!(output.contains("gpui-plot-area"));
        assert!(output.contains("<polyline"));
        assert!(output.contains("line"));
        assert!(output.ends_with("</svg>"));
    }

    #[test]
    fn exports_plot_and_legend_titles() {
        let plot = Plot::new("titles")
            .title("Main Title")
            .subtitle("Plot Subtitle")
            .legend(Legend::top_left().title("Legend Title"))
            .build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.line(
                    Line::new(PlotPoints::from(vec![
                        PlotPoint::new(0.0, 0.0),
                        PlotPoint::new(1.0, 1.0),
                    ]))
                    .name("line"),
                );
            });
        let output = svg(&plot, 640.0, 480.0);
        assert!(output.contains("Main Title"));
        assert!(output.contains("Plot Subtitle"));
        assert!(output.contains("Legend Title"));
        assert!(output.contains("全部显示"));
        assert!(output.contains("全部隐藏"));
    }

    #[test]
    fn exports_legend_outside_plot_clip_group() {
        let plot = Plot::new("legend")
            .legend(Legend::top_left().title("Outside Legend"))
            .build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.line(
                    Line::new(PlotPoints::from(vec![
                        PlotPoint::new(0.0, 0.0),
                        PlotPoint::new(1.0, 1.0),
                    ]))
                    .name("line"),
                );
            });
        let output = svg(&plot, 640.0, 480.0);
        let clip_close = output.find("</g>").unwrap();
        let legend = output.find("Outside Legend").unwrap();
        assert!(clip_close < legend);
    }

    #[test]
    fn exports_legend_controls_can_be_disabled() {
        let plot = Plot::new("no-controls")
            .legend(Legend::right().show_controls(false))
            .build(|ui| {
                ui.set_bounds(PlotBounds::new(0.0, 1.0, 0.0, 1.0));
                ui.line(
                    Line::new(PlotPoints::from(vec![
                        PlotPoint::new(0.0, 0.0),
                        PlotPoint::new(1.0, 1.0),
                    ]))
                    .name("line"),
                );
            });
        let output = svg(&plot, 640.0, 480.0);
        assert!(!output.contains("全部显示"));
        assert!(!output.contains("全部隐藏"));
    }
}
