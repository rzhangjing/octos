//! SVG 导出。

use std::fmt::Write as _;

use ecolor::Color32;
use emath::{Rect, pos2};
use gpui_plot_core::{PlotShape, PlotStroke, PlotTransform, TextAlign};

use crate::{
    Plot,
    axis::ticks,
    legend::LegendPosition,
    legend_layout,
    plot_layout::{self, LegendPlan},
    theme::PlotTheme,
};

/// 功能：导出图例布局方案（`export_legend_plan`）。
/// 输入：`plot`、`bounds`、`base_area`。
/// 返回：返回可选值。
/// 行为：导出当前内容。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`export_legend_plan` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `export_legend_plan` 的实现时请同步检查调用方与回归测试。
fn export_legend_plan(plot: &Plot, bounds: Rect, base_area: Rect) -> Option<LegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = plot_layout::legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let text_width = entries
        .iter()
        .map(|(_, name, _)| name.chars().count() as f32 * 6.5)
        .fold(0.0_f32, f32::max);
    let title_width = plot
        .legend
        .title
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
    plot_layout::legend_plan(
        plot,
        bounds,
        base_area,
        entries,
        text_width,
        title_width,
        show_all_width,
        hide_all_width,
    )
}

/// 功能：导出图例布局方案内区域（`export_legend_plan_in_area`）。
/// 输入：`plot`、`area`。
/// 返回：返回可选值。
/// 行为：导出当前内容。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`export_legend_plan_in_area` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `export_legend_plan_in_area` 的实现时请同步检查调用方与回归测试。
fn export_legend_plan_in_area(plot: &Plot, area: Rect) -> Option<LegendPlan> {
    if !plot.legend.visible {
        return None;
    }
    let entries = plot_layout::legend_entries(plot);
    if entries.is_empty() {
        return None;
    }
    let text_width = entries
        .iter()
        .map(|(_, name, _)| name.chars().count() as f32 * 6.5)
        .fold(0.0_f32, f32::max);
    let title_width = plot
        .legend
        .title
        .as_ref()
        .map(|title| title.chars().count() as f32 * 6.5);
    plot_layout::legend_plan_in_area(plot, area, entries, text_width, title_width)
}

/// 功能：准备图显区域对齐（`prepare_area_alignment`）。
/// 输入：`plot`、`width`、`height`。
/// 返回：无返回值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`prepare_area_alignment` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `prepare_area_alignment` 的实现时请同步检查调用方与回归测试。
pub(crate) fn prepare_area_alignment(plot: &Plot, width: f32, height: f32) {
    if plot.area_alignment.is_none() {
        return;
    }
    let width = width.max(64.0);
    let height = height.max(64.0);
    let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(width, height));
    let extra_top = plot_layout::heading_extra_top(plot);
    let base_area = plot_layout::plot_area_rect(bounds, extra_top, 0.0, 0.0, 0.0, 0.0);
    let plan = export_legend_plan(plot, bounds, base_area);
    let own_left =
        plot_layout::LEFT_GUTTER + plan.as_ref().map(|plan| plan.margin_left).unwrap_or(0.0);
    let own_right =
        plot_layout::RIGHT_MARGIN + plan.as_ref().map(|plan| plan.margin_right).unwrap_or(0.0);
    if let Some(handle) = &plot.area_alignment {
        handle.update(plot.id.as_ref(), own_left, own_right);
    }
}

/// 将 Plot 导出为 SVG。
/// 输入：`plot`、`width`、`height`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为公开接口使用。
/// 相关：`svg` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `svg` 的实现时请同步检查调用方与回归测试。
pub fn svg(plot: &Plot, width: f32, height: f32) -> String {
    let width = width.max(64.0);
    let height = height.max(64.0);
    let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(width, height));
    let extra_top = plot_layout::heading_extra_top(plot);
    let base_area = plot_layout::plot_area_rect(bounds, extra_top, 0.0, 0.0, 0.0, 0.0);
    let legend_plan = export_legend_plan(plot, bounds, base_area);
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
    let own_left = plot_layout::LEFT_GUTTER + margin_left;
    let own_right = plot_layout::RIGHT_MARGIN + margin_right;
    let (left_inset, right_inset) = if let Some(handle) = &plot.area_alignment {
        handle.update(plot.id.as_ref(), own_left, own_right);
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
        bounds,
        extra_top,
        margin_top,
        margin_bottom,
        left_inset - plot_layout::LEFT_GUTTER,
        right_inset - plot_layout::RIGHT_MARGIN,
    );
    let mut bounds = plot.initial_bounds();
    if let Some(shared_x) = &plot.shared_x {
        let shared = shared_x.bounds();
        bounds.min_x = shared.min_x;
        bounds.max_x = shared.max_x;
    }
    if let Some(shared_y) = &plot.shared_y {
        let shared = shared_y.bounds();
        bounds.min_y = shared.min_y;
        bounds.max_y = shared.max_y;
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

    if plot.show_axes && !plot.is_pure_3d() {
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
                area.min.y - 8.0,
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
    if plot.show_axes {
        if let Some(item) = plot.items.iter().find(|item| item.is_3d()) {
            item.draw_axes_3d(&transform, plot.axes_3d_style(), &mut shapes);
        }
    }
    for shape in &shapes {
        output.push_str(&shape_to_svg(shape));
    }
    for overlay in &plot.overlays {
        let mut overlay_bounds = overlay.initial_bounds();
        if let Some(shared_x) = &overlay.shared_x {
            let shared = shared_x.bounds();
            overlay_bounds.min_x = shared.min_x;
            overlay_bounds.max_x = shared.max_x;
        }
        if let Some(shared_y) = &overlay.shared_y {
            let shared = shared_y.bounds();
            overlay_bounds.min_y = shared.min_y;
            overlay_bounds.max_y = shared.max_y;
        }
        let overlay_transform = PlotTransform::new(overlay_bounds, area);
        let mut overlay_shapes = Vec::new();
        for item in &overlay.items {
            item.shapes(&overlay_transform, &mut overlay_shapes);
        }
        if overlay.show_axes {
            if let Some(item) = overlay.items.iter().find(|item| item.is_3d()) {
                item.draw_axes_3d(
                    &overlay_transform,
                    overlay.axes_3d_style(),
                    &mut overlay_shapes,
                );
            }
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

/// 功能：形状转换为SVG（`shape_to_svg`）。
/// 输入：`shape`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`shape_to_svg` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `shape_to_svg` 的实现时请同步检查调用方与回归测试。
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

/// 功能：图例控件集合SVG（`legend_controls_svg`）。
/// 输入：`plan`、`x`、`y`、`width`、`theme`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_controls_svg` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_controls_svg` 的实现时请同步检查调用方与回归测试。
fn legend_controls_svg(plan: &LegendPlan, x: f32, y: f32, width: f32, theme: PlotTheme) -> String {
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

/// 功能：停靠图例转换为SVG（`dock_legend_to_svg`）。
/// 输入：`plot`、`area`、`plan`、`theme`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`dock_legend_to_svg` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `dock_legend_to_svg` 的实现时请同步检查调用方与回归测试。
fn dock_legend_to_svg(plot: &Plot, area: Rect, plan: &LegendPlan, theme: PlotTheme) -> String {
    let layout = &plan.layout;
    let width = layout.width;
    let panel_height = area.height().max(1.0);
    let x = plot_layout::dock_legend_x(plot.legend.position, area, width);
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
    for (row, (_, name, color)) in plan.entries.iter().enumerate() {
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

/// 功能：图例转换为SVG（`legend_to_svg`）。
/// 输入：`plot`、`bounds`、`area`、`plan`、`theme`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_to_svg` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_to_svg` 的实现时请同步检查调用方与回归测试。
fn legend_to_svg(
    plot: &Plot,
    bounds: Rect,
    area: Rect,
    plan: &LegendPlan,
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
    let (x, y) = plot_layout::legend_position(plot.legend.position, bounds, area, width, height);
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
            let (_, name, color) = &plan.entries[*entry_index];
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

/// 功能：处理 hex 相关逻辑（`hex`）。
/// 输入：`color`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`hex` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `hex` 的实现时请同步检查调用方与回归测试。
fn hex(color: Color32) -> String {
    let [r, g, b, _] = color.to_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// 功能：填充透明度（`fill_opacity`）。
/// 输入：`color`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`fill_opacity` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `fill_opacity` 的实现时请同步检查调用方与回归测试。
fn fill_opacity(color: Color32) -> String {
    let alpha = f32::from(color.a()) / 255.0;
    if color.a() == 255 {
        String::new()
    } else {
        format!(" fill-opacity=\"{alpha:.3}\"")
    }
}

/// 功能：描边透明度（`stroke_opacity`）。
/// 输入：`stroke`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`stroke_opacity` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `stroke_opacity` 的实现时请同步检查调用方与回归测试。
fn stroke_opacity(stroke: PlotStroke) -> String {
    let alpha = f32::from(stroke.color.a()) / 255.0;
    if stroke.color.a() == 255 {
        String::new()
    } else {
        format!(" stroke-opacity=\"{alpha:.3}\"")
    }
}

/// 功能：处理 escape 相关逻辑（`escape`）。
/// 输入：`text`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`escape` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `escape` 的实现时请同步检查调用方与回归测试。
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

    /// 功能：验证 `exports_shapes_and_axes` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `exports_shapes_and_axes` 对应的行为路径。
    /// 备注：调整 `exports_shapes_and_axes` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `exports_plot_and_legend_titles` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `exports_plot_and_legend_titles` 对应的行为路径。
    /// 备注：调整 `exports_plot_and_legend_titles` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `exports_legend_outside_plot_clip_group` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `exports_legend_outside_plot_clip_group` 对应的行为路径。
    /// 备注：调整 `exports_legend_outside_plot_clip_group` 的断言时请保持测试意图一致。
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

    /// 功能：验证 `exports_legend_controls_can_be_disabled` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `exports_legend_controls_can_be_disabled` 对应的行为路径。
    /// 备注：调整 `exports_legend_controls_can_be_disabled` 的断言时请保持测试意图一致。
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
