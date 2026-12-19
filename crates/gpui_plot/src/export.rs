//! SVG 导出。

use std::fmt::Write as _;

use ecolor::Color32;
use emath::{Rect, pos2};
use gpui_plot_core::{PlotShape, PlotStroke, PlotTransform, TextAlign};

use crate::{Plot, axis::ticks, legend::LegendPosition, theme::PlotTheme};

/// 将 Plot 导出为 SVG。
pub fn svg(plot: &Plot, width: f32, height: f32) -> String {
    let width = width.max(64.0);
    let height = height.max(64.0);
    let left = 58.0;
    let right = 20.0;
    let top = 26.0;
    let bottom = 44.0;
    let area = Rect::from_min_max(
        pos2(left, top),
        pos2(
            (width - right).max(left + 1.0),
            (height - bottom).max(top + 1.0),
        ),
    );
    let bounds = plot.initial_bounds();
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
    let mut shapes = Vec::new();
    for item in &plot.items {
        item.shapes(&transform, &mut shapes);
    }
    for shape in &shapes {
        output.push_str(&shape_to_svg(shape));
    }
    for overlay in &plot.overlays {
        let overlay_bounds = overlay.initial_bounds();
        let overlay_transform = PlotTransform::new(overlay_bounds, area);
        let mut overlay_shapes = Vec::new();
        for item in &overlay.items {
            item.shapes(&overlay_transform, &mut overlay_shapes);
        }
        for shape in &overlay_shapes {
            output.push_str(&shape_to_svg(shape));
        }
        if overlay.legend.visible {
            output.push_str(&legend_to_svg(overlay, area, overlay.theme));
        }
    }
    if plot.legend.visible {
        output.push_str(&legend_to_svg(plot, area, theme));
    }
    output.push_str("</g></svg>");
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

fn legend_to_svg(plot: &Plot, area: Rect, theme: PlotTheme) -> String {
    let entries = plot
        .items
        .iter()
        .filter_map(|item| Some((item.name()?.to_owned(), item.color()?)))
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return String::new();
    }
    let row = 17.0;
    let padding = 7.0;
    let swatch = 10.0;
    let width = entries
        .iter()
        .map(|(name, _)| name.len() as f32 * 6.5)
        .fold(0.0_f32, f32::max)
        + padding * 2.0
        + swatch
        + 6.0;
    let height = padding * 2.0 + row * entries.len() as f32;
    let margin = 8.0;
    let (x, y) = match plot.legend.position {
        LegendPosition::TopLeft => (area.min.x + margin, area.min.y + margin),
        LegendPosition::TopRight => (area.max.x - width - margin, area.min.y + margin),
        LegendPosition::BottomLeft => (area.min.x + margin, area.max.y - height - margin),
        LegendPosition::BottomRight => (area.max.x - width - margin, area.max.y - height - margin),
    };
    let mut output = format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\"0.85\" stroke=\"{}\" stroke-width=\"1\"/>",
        x,
        y,
        width,
        height,
        hex(theme.background),
        hex(theme.axis)
    );
    for (index, (name, color)) in entries.iter().enumerate() {
        let cy = y + padding + row * index as f32 + row * 0.5;
        let _ = write!(
            output,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{swatch:.2}\" height=\"{swatch:.2}\" fill=\"{}\"/>",
            x + padding,
            cy - swatch * 0.5,
            hex(*color)
        );
        let _ = write!(
            output,
            "<text x=\"{:.2}\" y=\"{cy:.2}\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{}\">{}</text>",
            x + padding + swatch + 6.0,
            hex(theme.foreground),
            escape(name)
        );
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

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, Plot, PlotBounds, PlotPoint, PlotPoints};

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
}
