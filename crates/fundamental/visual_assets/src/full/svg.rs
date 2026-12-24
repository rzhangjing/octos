use std::f64::consts::TAU;
use std::fmt::Write as _;

use super::{ComponentCategory, FullComponent, FullTitle, TitleCategory};
use crate::theme::Theme;

/// Deterministic small PRNG so every generated asset is reproducible.
struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        let state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        Self { state }
    }

    fn next(&mut self) -> u64 {
        let mut value = self.state;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.state = value;
        value
    }

    fn range(&mut self, max: u64) -> u64 {
        if max == 0 { 0 } else { self.next() % max }
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / ((1_u64 << 53) as f64)
    }
}

fn start_svg(out: &mut String, id: &str, width: u32, height: u32, theme: &Theme) {
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\"><!-- {id} --><defs><linearGradient id=\"g0\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"0\" x2=\"{width}\" y2=\"{height}\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient><linearGradient id=\"g1\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{height}\" x2=\"{width}\" y2=\"0\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs><g fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
        theme.primary, theme.secondary, theme.secondary, theme.primary,
    );
}

fn end_svg(out: &mut String) {
    out.push_str("</g></svg>");
}

fn path(points: &[(f64, f64)], closed: bool) -> String {
    let mut result = String::new();
    for (index, (x, y)) in points.iter().enumerate() {
        if index == 0 {
            let _ = write!(result, "M{x:.2} {y:.2}");
        } else {
            let _ = write!(result, "L{x:.2} {y:.2}");
        }
    }
    if closed {
        result.push('Z');
    }
    result
}

fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> String {
    format!("M{x1:.2} {y1:.2}L{x2:.2} {y2:.2}")
}

fn diamond(cx: f64, cy: f64, size: f64) -> String {
    format!(
        "M{cx:.2} {:.2}L{:.2} {cy:.2}L{cx:.2} {:.2}L{:.2} {cy:.2}Z",
        cy - size,
        cx + size,
        cy + size,
        cx - size
    )
}

fn add_circle(out: &mut String, cx: f64, cy: f64, radius: f64, color: &str, opacity: f64) {
    let _ = write!(
        out,
        "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" stroke=\"none\"/>"
    );
}

fn add_diamond(out: &mut String, cx: f64, cy: f64, size: f64, color: &str, opacity: f64) {
    let d = diamond(cx, cy, size);
    let _ = write!(
        out,
        "<path d=\"{d}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" stroke=\"none\"/>"
    );
}

pub(super) fn component_svg(asset: &FullComponent, theme: &Theme) -> String {
    match asset.category {
        ComponentCategory::ChartFrame => frame_svg(asset, theme),
        ComponentCategory::DataChart => chart_svg(asset, theme),
        ComponentCategory::HeaderFrame => header_svg(asset, theme),
        ComponentCategory::Section => section_svg(asset, theme),
        ComponentCategory::Decoration => decoration_svg(asset, theme),
        ComponentCategory::Loading => loading_svg(asset, theme),
        ComponentCategory::Empty => empty_svg(asset, theme),
    }
}

pub(super) fn title_svg(asset: &FullTitle, theme: &Theme) -> String {
    match asset.category {
        TitleCategory::Main => main_title_svg(asset, theme),
        TitleCategory::Section => section_title_svg(asset, theme),
        TitleCategory::Framed => framed_title_svg(asset, theme),
    }
}

fn frame_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0xF4A3_0001 ^ asset.index as u64);
    let inset = 12.0 + rng.range(7) as f64;
    let cut = 14.0 + rng.range(10) as f64;
    let left = inset;
    let top = inset;
    let right = width - inset;
    let bottom = height - inset;
    let style = asset.index % 5;

    let panel = match style {
        0 | 3 => path(
            &[
                (left + cut, top),
                (right, top),
                (right, bottom - cut),
                (right - cut, bottom),
                (left, bottom),
                (left, top + cut),
            ],
            true,
        ),
        1 => path(
            &[(left, top), (right, top), (right, bottom), (left, bottom)],
            true,
        ),
        2 => path(
            &[
                (left + cut * 0.8, top),
                (right - cut * 0.8, top),
                (right, top + cut),
                (right, bottom - cut),
                (right - cut * 0.8, bottom),
                (left + cut * 0.8, bottom),
                (left, bottom - cut),
                (left, top + cut),
            ],
            true,
        ),
        _ => path(
            &[
                (left + 10.0, top),
                (right - 10.0, top),
                (right, top + 10.0),
                (right, bottom - 10.0),
                (right - 10.0, bottom),
                (left + 10.0, bottom),
                (left, bottom - 10.0),
                (left, top + 10.0),
            ],
            true,
        ),
    };

    let _ = write!(
        out,
        "<path d=\"{panel}\" fill=\"{}\" fill-opacity=\".40\" stroke=\"url(#g0)\" stroke-width=\"1.5\"/>",
        theme.background
    );
    let inner = inset + 5.0;
    let _ = write!(
        out,
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"4\" stroke=\"url(#g0)\" stroke-opacity=\".28\" stroke-width=\".8\"/>",
        inner,
        inner,
        width - inner * 2.0,
        height - inner * 2.0
    );

    match style {
        0 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}M{:.2} {:.2}V{:.2}M{:.2} {:.2}H{:.2}M{:.2} {:.2}V{:.2}\" stroke=\"{}\" stroke-width=\"1.1\"/>",
                left,
                top + cut,
                left + cut * 1.2,
                left,
                top,
                top + cut,
                right,
                bottom - cut,
                right - cut * 1.2,
                right,
                bottom,
                bottom - cut,
                theme.primary
            );
            add_diamond(
                &mut out,
                right - cut * 1.5,
                top + 12.0,
                4.0,
                theme.secondary,
                0.7,
            );
        }
        1 => {
            let corner = 34.0;
            for (x, y, sx, sy) in [
                (left, top, 1.0, 1.0),
                (right, top, -1.0, 1.0),
                (left, bottom, 1.0, -1.0),
                (right, bottom, -1.0, -1.0),
            ] {
                let _ = write!(
                    out,
                    "<path d=\"M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                    x + sx * corner,
                    y,
                    x,
                    y,
                    x,
                    y + sy * corner,
                    theme.secondary
                );
            }
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}M{:.2} {:.2}H{:.2}\" stroke=\"{}\" stroke-opacity=\".65\" stroke-width=\".8\"/>",
                left + 58.0,
                top,
                right - 58.0,
                left + 58.0,
                bottom,
                right - 58.0,
                theme.primary
            );
        }
        2 => {
            for (x, y, sx, sy) in [
                (left, top, 1.0, 1.0),
                (right, top, -1.0, 1.0),
                (left, bottom, 1.0, -1.0),
                (right, bottom, -1.0, -1.0),
            ] {
                let _ = write!(
                    out,
                    "<path d=\"M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}Z\" fill=\"{}\" fill-opacity=\".12\" stroke=\"{}\" stroke-width=\".8\"/>",
                    x + sx * cut * 0.8,
                    y,
                    x,
                    y + sy * cut,
                    x + sx * cut * 1.7,
                    y + sy * cut * 0.2,
                    theme.primary,
                    theme.secondary
                );
            }
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}L{:.2} {:.2}\" stroke=\"url(#g1)\" stroke-opacity=\".48\" stroke-width=\".8\"/>",
                width * 0.72,
                top + 8.0,
                width * 0.32,
                bottom - 8.0
            );
        }
        3 => {
            for index in 0..4 {
                let x = left + 22.0 + index as f64 * ((right - left - 44.0) / 4.0);
                let _ = write!(
                    out,
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"3\" fill=\"{}\" fill-opacity=\".5\" stroke=\"none\"/>",
                    top - 2.5,
                    10.0 + rng.range(16) as f64,
                    theme.secondary
                );
            }
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}V{:.2}M{:.2} {:.2}V{:.2}\" stroke=\"{}\" stroke-width=\"1.1\" stroke-opacity=\".65\"/>",
                left - 1.0,
                height * 0.30,
                height * 0.68,
                right + 1.0,
                height * 0.30,
                height * 0.68,
                theme.primary
            );
            add_diamond(&mut out, left + 20.0, height * 0.5, 3.5, theme.primary, 0.7);
        }
        _ => {
            for x in [left + 32.0, right - 32.0] {
                for y in [top + 26.0, bottom - 26.0] {
                    let _ = write!(
                        out,
                        "<path d=\"M{:.2} {y:.2}H{:.2}M{x:.2} {:.2}V{:.2}\" stroke=\"{}\" stroke-opacity=\".6\" stroke-width=\".8\"/>",
                        x - 7.0,
                        x + 7.0,
                        y - 7.0,
                        y + 7.0,
                        theme.secondary
                    );
                }
            }
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}M{:.2} {:.2}H{:.2}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                left + 70.0,
                top - 2.0,
                right - 70.0,
                left + 70.0,
                bottom + 2.0,
                right - 70.0,
                theme.primary
            );
        }
    }

    for _ in 0..(2 + rng.range(4)) {
        let x = left + 22.0 + rng.unit() * (right - left - 44.0);
        let y = top + 24.0 + rng.unit() * (bottom - top - 48.0);
        add_circle(&mut out, x, y, 1.0 + rng.unit() * 1.6, theme.primary, 0.45);
    }
    let scan_y = top + (height - inset * 2.0) * 0.18;
    let _ = write!(
        out,
        "<path d=\"M{:.2} {scan_y:.2}H{:.2}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\" stroke-dasharray=\"2 8\"/>",
        left + 10.0,
        right - 10.0,
        theme.primary
    );
    end_svg(&mut out);
    out
}

fn chart_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0xC4A7_0002 ^ asset.index as u64);
    let kind = asset.index % 8;
    let variant = asset.index / 8;
    let left = 36.0;
    let top = 48.0;
    let right = width - 36.0;
    let bottom = height - 28.0;

    let _ = write!(
        out,
        "<rect x=\"10\" y=\"10\" width=\"{:.2}\" height=\"{:.2}\" rx=\"8\" fill=\"{}\" fill-opacity=\".35\" stroke=\"url(#g0)\" stroke-width=\"1\"/>",
        width - 20.0,
        height - 20.0,
        theme.background
    );
    let _ = write!(
        out,
        "<path d=\"M{left:.2} {top:.2}H{right:.2}V{bottom:.2}H{left:.2}Z\" stroke=\"{}\" stroke-opacity=\".16\" stroke-width=\".6\"/>",
        theme.primary
    );
    for row in 0..4 {
        let y = top + (bottom - top) * row as f64 / 3.0;
        let _ = write!(
            out,
            "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".12\" stroke-width=\".5\"/>",
            line(left, y, right, y),
            theme.secondary
        );
    }
    let plot_w = right - left;
    let plot_h = bottom - top;
    let cx = (left + right) * 0.5;
    let cy = (top + bottom) * 0.5;
    let stroke_width = 1.4 + variant as f64 * 0.25;

    match kind {
        0 => {
            let count = 9 + variant * 2;
            let points: Vec<(f64, f64)> = (0..count)
                .map(|index| {
                    let x = left + plot_w * index as f64 / (count - 1) as f64;
                    let y = top + plot_h * (0.22 + rng.unit() * 0.62);
                    (x, y)
                })
                .collect();
            let line_d = path(&points, false);
            let mut area = line_d.clone();
            if let Some((x, _)) = points.last() {
                let _ = write!(area, "L{x:.2} {bottom:.2}L{left:.2} {bottom:.2}Z");
            }
            let _ = write!(
                out,
                "<path d=\"{area}\" fill=\"url(#g0)\" fill-opacity=\".16\" stroke=\"none\"/><path d=\"{line_d}\" stroke=\"url(#g0)\" stroke-width=\"{stroke_width:.2}\"/>"
            );
            for (index, (x, y)) in points.iter().enumerate() {
                if index % 3 == 0 {
                    add_circle(&mut out, *x, *y, 1.8, theme.primary, 0.85);
                }
            }
        }
        1 => {
            let count = 6 + variant * 2;
            let gap = plot_w / (count as f64 + 1.0);
            let bar_width = gap * 0.56;
            for index in 0..count {
                let height_value = plot_h * (0.2 + rng.unit() * 0.68);
                let x = left + gap * (index as f64 + 1.0) - bar_width * 0.5;
                let y = bottom - height_value;
                let color = if index % 2 == 0 {
                    theme.primary
                } else {
                    theme.secondary
                };
                let _ = write!(
                    out,
                    "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{bar_width:.2}\" height=\"{height_value:.2}\" rx=\"1.5\" fill=\"{color}\" fill-opacity=\".75\" stroke=\"none\"/>"
                );
            }
        }
        2 => {
            let radius = plot_h * 0.40;
            let segments = 4 + variant;
            let weights: Vec<f64> = (0..segments).map(|_| 0.5 + rng.unit()).collect();
            let total: f64 = weights.iter().sum();
            let mut offset = 0.0;
            for (index, weight) in weights.iter().enumerate() {
                let length = weight / total * 100.0;
                let color = match index % 3 {
                    0 => theme.primary,
                    1 => theme.secondary,
                    _ => "#dff7ff",
                };
                let _ = write!(
                    out,
                    "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" pathLength=\"100\" stroke=\"{color}\" stroke-width=\"18\" stroke-opacity=\".75\" stroke-dasharray=\"{length:.2} {:.2}\" stroke-dashoffset=\"{:.2}\" transform=\"rotate(-90 {cx:.2} {cy:.2})\" stroke-linecap=\"butt\"/>",
                    100.0 - length,
                    -offset,
                );
                offset += length;
            }
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{:.2}\" stroke=\"url(#g0)\" stroke-opacity=\".5\" stroke-width=\"1\"/>",
                radius - 5.0
            );
        }
        3 => {
            let radius = plot_h * 0.38;
            let value = 54.0 + rng.range(34) as f64;
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" stroke=\"{}\" stroke-opacity=\".18\" stroke-width=\"11\"/><circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" pathLength=\"100\" stroke=\"url(#g0)\" stroke-width=\"11\" stroke-linecap=\"round\" stroke-dasharray=\"{value:.2} 100\" transform=\"rotate(-90 {cx:.2} {cy:.2})\"/>",
                theme.secondary
            );
            for tick in 0..12 {
                let angle = tick as f64 / 12.0 * TAU;
                let x1 = cx + (radius + 8.0) * angle.cos();
                let y1 = cy + (radius + 8.0) * angle.sin();
                let x2 = cx + (radius + 13.0) * angle.cos();
                let y2 = cy + (radius + 13.0) * angle.sin();
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".8\"/>",
                    line(x1, y1, x2, y2),
                    theme.secondary
                );
            }
            add_circle(&mut out, cx, cy, 3.0, theme.primary, 0.8);
        }
        4 => {
            let radius = plot_h * 0.40;
            let axes = 6 + variant;
            for ring in [0.35, 0.65, 1.0] {
                let points: Vec<(f64, f64)> = (0..axes)
                    .map(|index| {
                        let angle = index as f64 / axes as f64 * TAU - TAU / 4.0;
                        (
                            cx + radius * ring * angle.cos(),
                            cy + radius * ring * angle.sin(),
                        )
                    })
                    .collect();
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".22\" stroke-width=\".6\"/>",
                    path(&points, true),
                    theme.secondary
                );
            }
            for index in 0..axes {
                let angle = index as f64 / axes as f64 * TAU - TAU / 4.0;
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".18\" stroke-width=\".6\"/>",
                    line(cx, cy, cx + radius * angle.cos(), cy + radius * angle.sin()),
                    theme.secondary
                );
            }
            let data: Vec<(f64, f64)> = (0..axes)
                .map(|index| {
                    let angle = index as f64 / axes as f64 * TAU - TAU / 4.0;
                    let distance = radius * (0.35 + rng.unit() * 0.55);
                    (cx + distance * angle.cos(), cy + distance * angle.sin())
                })
                .collect();
            let _ = write!(
                out,
                "<path d=\"{}\" fill=\"url(#g0)\" fill-opacity=\".16\" stroke=\"url(#g0)\" stroke-width=\"{stroke_width:.2}\"/>",
                path(&data, true)
            );
        }
        5 => {
            let columns = 9 + variant * 2;
            let rows = 5;
            let cell_w = plot_w / columns as f64;
            let cell_h = plot_h / rows as f64;
            for row in 0..rows {
                for column in 0..columns {
                    let value = rng.unit();
                    let color = if value > 0.66 {
                        theme.primary
                    } else {
                        theme.secondary
                    };
                    let _ = write!(
                        out,
                        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"1.2\" fill=\"{color}\" fill-opacity=\"{:.2}\" stroke=\"none\"/>",
                        left + column as f64 * cell_w + 2.0,
                        top + row as f64 * cell_h + 2.0,
                        cell_w - 4.0,
                        cell_h - 4.0,
                        0.15 + value * 0.6
                    );
                }
            }
        }
        6 => {
            let count = 18 + variant * 4;
            for _ in 0..count {
                let x = left + 12.0 + rng.unit() * (plot_w - 24.0);
                let y = top + 12.0 + rng.unit() * (plot_h - 24.0);
                let radius = 1.8 + rng.unit() * 4.2;
                let color = if rng.range(2) == 0 {
                    theme.primary
                } else {
                    theme.secondary
                };
                add_circle(&mut out, x, y, radius, color, 0.45);
            }
        }
        _ => {
            let waves = 2 + variant;
            for wave in 0..waves {
                let amplitude = plot_h * (0.10 + rng.unit() * 0.16);
                let mut points = Vec::with_capacity(48);
                for index in 0..=40 {
                    let t = index as f64 / 40.0;
                    let x = left + t * plot_w;
                    let y = cy
                        + (t * TAU * (1.5 + wave as f64 * 0.7)).sin() * amplitude
                        + (t * TAU * (3.2 + rng.unit())).sin() * amplitude * 0.25;
                    points.push((x, y));
                }
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"url(#g0)\" stroke-opacity=\"{:.2}\" stroke-width=\"{stroke_width:.2}\"/>",
                    path(&points, false),
                    0.8 - wave as f64 * 0.12
                );
            }
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".6\" stroke-dasharray=\"3 5\"/>",
                line(left, cy, right, cy),
                theme.secondary
            );
        }
    }
    end_svg(&mut out);
    out
}

fn header_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0x4EAD_0003 ^ asset.index as u64);
    let style = asset.index % 5;
    let top = height * 0.25;
    let bottom = height * 0.75;
    let center = width * 0.5;
    let half = width * (0.14 + rng.unit() * 0.04);

    let _ = write!(
        out,
        "<rect x=\"{:.2}\" y=\"{top:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" fill-opacity=\".28\" stroke=\"none\"/>",
        width * 0.05,
        width * 0.90,
        bottom - top,
        theme.background
    );

    match style {
        0 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}Z\" fill=\"url(#g0)\" fill-opacity=\".18\" stroke=\"url(#g0)\" stroke-width=\"1.4\"/>",
                center - half,
                top,
                center + half,
                top,
                center + half - 18.0,
                bottom,
                center - half + 18.0,
                bottom
            );
            for direction in [-1.0_f64, 1.0] {
                let x0 = if direction < 0.0 { 30.0 } else { width - 30.0 };
                let x1 = center + direction * (half + 8.0);
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                    line(x0, bottom, x1, bottom),
                    line(x0, top, x1, top),
                    theme.secondary
                );
                add_diamond(
                    &mut out,
                    x0 + direction * 10.0,
                    top,
                    4.0,
                    theme.secondary,
                    0.75,
                );
            }
        }
        1 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}Q{center:.2} {top:.2} {:.2} {:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.5\"/><path d=\"M{:.2} {:.2}Q{center:.2} {bottom:.2} {:.2} {:.2}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\"1\"/>",
                center - half,
                bottom,
                center + half,
                bottom,
                center - half,
                top,
                center + half,
                top,
                theme.secondary
            );
            for offset in [0.15, 0.22, 0.29] {
                let x = width * offset;
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\"/>",
                    line(x, top + 12.0, x, bottom - 12.0),
                    theme.secondary
                );
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\"/>",
                    line(width - x, top + 12.0, width - x, bottom - 12.0),
                    theme.secondary
                );
            }
            add_circle(&mut out, center, top + 2.0, 3.0, theme.primary, 0.8);
        }
        2 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}L{:.2} {top:.2}L{:.2} {top:.2}L{:.2} {:.2}Z\" fill=\"url(#g0)\" fill-opacity=\".16\" stroke=\"url(#g0)\" stroke-width=\"1.3\"/>",
                center - half,
                bottom,
                center - half * 0.6,
                center + half * 0.6,
                center + half,
                bottom
            );
            for direction in [-1.0_f64, 1.0] {
                let x = center + direction * (half + 28.0);
                let _ = write!(
                    out,
                    "<path d=\"M{:.2} {:.2}H{:.2}V{:.2}H{:.2}Z\" stroke=\"{}\" stroke-width=\".9\"/>",
                    x - 28.0,
                    top + 10.0,
                    x + 28.0,
                    bottom - 10.0,
                    x - 28.0,
                    theme.secondary
                );
                add_diamond(&mut out, x, (top + bottom) * 0.5, 4.0, theme.primary, 0.7);
            }
        }
        3 => {
            let _ = write!(
                out,
                "<rect x=\"{:.2}\" y=\"{top:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"5\" stroke=\"url(#g0)\" stroke-width=\"1\"/><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" stroke=\"{}\" stroke-opacity=\".5\" stroke-width=\".7\"/>",
                center - half,
                half * 2.0,
                bottom - top,
                center - half + 10.0,
                top + 10.0,
                half * 2.0 - 20.0,
                bottom - top - 20.0,
                theme.secondary
            );
            for index in 0..6 {
                let x = center - half + 20.0 + index as f64 * (half * 2.0 - 40.0) / 5.0;
                let bar_h = 4.0 + rng.range(12) as f64;
                let _ = write!(
                    out,
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"2\" height=\"{bar_h:.2}\" fill=\"{}\" fill-opacity=\".55\" stroke=\"none\"/>",
                    bottom + 3.0,
                    theme.primary
                );
            }
        }
        _ => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}M{:.2} {:.2}H{:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/>",
                width * 0.15,
                top + 6.0,
                width * 0.85,
                width * 0.15,
                bottom - 6.0,
                width * 0.85
            );
            for offset in [0.22, 0.28, 0.72, 0.78] {
                let x = width * offset;
                let count = 4 + rng.range(4);
                for index in 0..count {
                    let bar_h = 3.0 + rng.range(15) as f64;
                    let _ = write!(
                        out,
                        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"2\" height=\"{bar_h:.2}\" fill=\"{}\" fill-opacity=\".65\" stroke=\"none\"/>",
                        x + index as f64 * 4.0,
                        bottom - 8.0 - bar_h,
                        theme.primary
                    );
                }
            }
            add_diamond(&mut out, center, top + 8.0, 4.5, theme.secondary, 0.8);
        }
    }

    let _ = write!(
        out,
        "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".6\" stroke-dasharray=\"2 9\"/>",
        line(width * 0.04, height * 0.14, width * 0.96, height * 0.14),
        theme.secondary
    );
    end_svg(&mut out);
    out
}

fn section_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0x5EC7_0004 ^ asset.index as u64);
    let style = asset.index % 4;
    let y = height * 0.5;
    let left = 24.0;
    let right = width - 24.0;

    match style {
        0 => {
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.3\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".4\" stroke-width=\".6\"/>",
                line(left + 24.0, y, right, y),
                line(left + 24.0, y + 7.0, right - 40.0, y + 7.0),
                theme.secondary
            );
            add_diamond(&mut out, left + 8.0, y, 5.0, theme.primary, 0.85);
        }
        1 => {
            let _ = write!(
                out,
                "<path d=\"M{left:.2} {y:.2}H{}\" stroke=\"url(#g0)\" stroke-width=\"1.6\"/>",
                right - 40.0
            );
            for index in 0..6 {
                let x = left + 30.0 + index as f64 * 20.0;
                let h = 4.0 + rng.range(8) as f64;
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".7\"/>",
                    line(x, y - h, x, y + h),
                    theme.secondary
                );
            }
        }
        2 => {
            let _ = write!(
                out,
                "<path d=\"M{left:.2} {y:.2}L{:.2} {:.2}H{:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.3\"/>",
                left + 26.0,
                y - 9.0,
                right - 60.0
            );
            let _ = write!(
                out,
                "<path d=\"M{:.2} {y:.2}H{right:.2}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                left + 42.0,
                theme.secondary
            );
            add_circle(&mut out, left + 34.0, y - 9.0, 3.0, theme.primary, 0.8);
        }
        _ => {
            let _ = write!(
                out,
                "<rect x=\"{left:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"3\" stroke=\"url(#g0)\" stroke-width=\"1\"/>",
                y - 15.0,
                150.0 + rng.range(80) as f64,
                30.0
            );
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".4\" stroke-width=\".7\"/>",
                line(left + 12.0, y, left + 120.0, y),
                theme.secondary
            );
        }
    }
    let _ = write!(
        out,
        "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".3\" stroke-width=\".6\"/>",
        line(right - 80.0, y, right, y),
        theme.secondary
    );
    end_svg(&mut out);
    out
}

fn decoration_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0xDEC0_0005 ^ asset.index as u64);
    let motif = asset.index % 7;
    let variant = asset.index / 7;
    let cx = width * 0.5;
    let cy = height * 0.5;

    match motif {
        0 => {
            for ring in 1..=3 {
                let radius = 18.0 + ring as f64 * 13.0 + variant as f64 * 1.5;
                let _ = write!(
                    out,
                    "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" stroke=\"url(#g0)\" stroke-opacity=\"{:.2}\" stroke-width=\"1\"/>",
                    0.75 - ring as f64 * 0.13
                );
            }
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{:.2}\" pathLength=\"100\" stroke=\"{}\" stroke-width=\"1.6\" stroke-dasharray=\"18 82\" transform=\"rotate({} {cx:.2} {cy:.2})\"/>",
                48.0,
                theme.primary,
                30.0 + rng.range(120) as f64
            );
            add_circle(&mut out, cx, cy, 3.0, theme.primary, 0.8);
        }
        1 => {
            let bars = 5 + variant * 2;
            let gap = 5.0;
            let bar_w = 4.0;
            let total = bars as f64 * (bar_w + gap) - gap;
            for index in 0..bars {
                let x = cx - total * 0.5 + index as f64 * (bar_w + gap);
                let bar_h = 15.0 + rng.unit() * 70.0;
                let _ = write!(
                    out,
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{bar_w:.2}\" height=\"{bar_h:.2}\" rx=\"1\" fill=\"url(#g1)\" fill-opacity=\".75\" stroke=\"none\"/>",
                    cy - bar_h * 0.5
                );
            }
        }
        2 => {
            let span = 70.0 + rng.range(24) as f64;
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.3\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".4\" stroke-width=\".7\"/>",
                line(cx - span, cy, cx + span, cy),
                line(cx - span + 18.0, cy + 8.0, cx + span - 18.0, cy + 8.0),
                theme.secondary
            );
            add_diamond(&mut out, cx, cy, 6.0 + variant as f64, theme.primary, 0.75);
        }
        3 => {
            let size = 36.0 + variant as f64 * 3.0;
            let points = hexagon(cx, cy, size);
            let _ = write!(
                out,
                "<path d=\"{}\" fill=\"url(#g0)\" fill-opacity=\".12\" stroke=\"url(#g0)\" stroke-width=\"1.3\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".8\"/>",
                path(&points, true),
                path(&hexagon(cx, cy, size * 0.62), true),
                theme.secondary
            );
            add_circle(&mut out, cx, cy, 4.0, theme.primary, 0.85);
        }
        4 => {
            let radius = 28.0 + variant as f64 * 4.0;
            for index in 0..4 {
                let angle = index as f64 * TAU / 4.0 + rng.unit();
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\"1\"/>",
                    line(cx, cy, cx + radius * angle.cos(), cy + radius * angle.sin()),
                    theme.secondary
                );
            }
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.2\" stroke-dasharray=\"{:.2} {:.2}\"/>",
                9.0 + variant as f64,
                4.0
            );
            add_diamond(&mut out, cx, cy, 7.0, theme.primary, 0.8);
        }
        5 => {
            for index in 0..6 + variant {
                let angle = index as f64 / (6 + variant) as f64 * TAU + rng.unit();
                let radius = 36.0 + rng.range(24) as f64;
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".9\"/>",
                    line(
                        cx + 22.0 * angle.cos(),
                        cy + 22.0 * angle.sin(),
                        cx + radius * angle.cos(),
                        cy + radius * angle.sin()
                    ),
                    theme.secondary
                );
                add_circle(
                    &mut out,
                    cx + radius * angle.cos(),
                    cy + radius * angle.sin(),
                    2.0,
                    theme.primary,
                    0.8,
                );
            }
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"22\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/>"
            );
        }
        _ => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}V{:.2}H{:.2}Z\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/>",
                cx - 45.0,
                cy - 28.0,
                cx + 45.0,
                cy + 28.0,
                cx - 45.0
            );
            for index in 0..5 + variant {
                let x = cx - 34.0 + index as f64 * 14.0;
                let _ = write!(
                    out,
                    "<path d=\"M{x:.2} {:.2}V{:.2}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                    cy - 18.0,
                    cy + 18.0,
                    theme.secondary
                );
            }
            add_diamond(&mut out, cx, cy, 5.0, theme.primary, 0.7);
        }
    }
    end_svg(&mut out);
    out
}

fn hexagon(cx: f64, cy: f64, radius: f64) -> Vec<(f64, f64)> {
    (0..6)
        .map(|index| {
            let angle = index as f64 * TAU / 6.0 - TAU / 12.0;
            (cx + radius * angle.cos(), cy + radius * angle.sin())
        })
        .collect()
}

fn loading_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0x10AD_0006 ^ asset.index as u64);
    let motif = asset.index % 7;
    let variant = asset.index / 7;
    let cx = width * 0.5;
    let cy = height * 0.5;

    match motif {
        0 => {
            let radius = 28.0 + variant as f64 * 2.5;
            for ring in 1..=2 {
                let r = radius - ring as f64 * 9.0;
                let _ = write!(
                    out,
                    "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{r:.2}\" stroke=\"url(#g0)\" stroke-opacity=\"{:.2}\" stroke-width=\"1.4\" stroke-dasharray=\"{:.2} {:.2}\" transform=\"rotate({} {cx:.2} {cy:.2})\"/>",
                    0.75 - ring as f64 * 0.18,
                    20.0 + variant as f64 * 3.0,
                    100.0,
                    ring as f64 * 35.0 + rng.range(40) as f64
                );
            }
            add_circle(&mut out, cx, cy, 3.5, theme.primary, 0.85);
        }
        1 => {
            let radius = 36.0 + variant as f64 * 1.8;
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" stroke=\"{}\" stroke-opacity=\".25\" stroke-width=\"1\"/>",
                theme.secondary
            );
            for ring in 1..=2 {
                let _ = write!(
                    out,
                    "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{:.2}\" stroke=\"url(#g0)\" stroke-opacity=\".55\" stroke-width=\".8\"/>",
                    radius * ring as f64 / 2.0
                );
            }
            let angle = rng.range(12) as f64 * 30.0;
            let _ = write!(
                out,
                "<path d=\"M{cx:.2} {cy:.2}L{:.2} {:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.4\"/>",
                cx + radius * (angle.to_radians()).cos(),
                cy + radius * (angle.to_radians()).sin()
            );
            add_circle(&mut out, cx, cy, 3.0, theme.primary, 0.85);
        }
        2 => {
            let radius = 32.0 + variant as f64 * 2.0;
            let dots = 6 + variant;
            for index in 0..dots {
                let angle = index as f64 / dots as f64 * TAU;
                let size = 1.5 + (index % 3) as f64;
                add_circle(
                    &mut out,
                    cx + radius * angle.cos(),
                    cy + radius * angle.sin(),
                    size,
                    theme.primary,
                    0.8,
                );
            }
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" stroke=\"{}\" stroke-opacity=\".25\" stroke-width=\".7\" stroke-dasharray=\"2 6\"/>",
                theme.secondary
            );
        }
        3 => {
            let bars = 5 + variant * 2;
            let gap = 4.0;
            let bar_w = 3.5;
            let total = bars as f64 * (bar_w + gap) - gap;
            for index in 0..bars {
                let x = cx - total * 0.5 + index as f64 * (bar_w + gap);
                let bar_h = 12.0 + rng.unit() * 54.0;
                let _ = write!(
                    out,
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{bar_w:.2}\" height=\"{bar_h:.2}\" rx=\"1\" fill=\"url(#g1)\" fill-opacity=\".8\" stroke=\"none\"/>",
                    cy - bar_h * 0.5
                );
            }
        }
        4 => {
            let hexes = 3 + variant % 4;
            for index in 0..hexes {
                let angle = index as f64 / hexes as f64 * TAU;
                let hx = cx + 24.0 * angle.cos();
                let hy = cy + 24.0 * angle.sin();
                let points = hexagon(hx, hy, 12.0 + rng.unit() * 6.0);
                let _ = write!(
                    out,
                    "<path d=\"{}\" fill=\"url(#g0)\" fill-opacity=\".12\" stroke=\"{}\" stroke-width=\".9\"/>",
                    path(&points, true),
                    theme.primary
                );
            }
            let points = hexagon(cx, cy, 14.0 + variant as f64);
            let _ = write!(
                out,
                "<path d=\"{}\" fill=\"{}\" fill-opacity=\".4\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/>",
                path(&points, true),
                theme.background
            );
        }
        5 => {
            let radius = 30.0 + variant as f64 * 2.0;
            let segments = 8 + variant;
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius:.2}\" stroke=\"url(#g0)\" stroke-width=\"6\" stroke-opacity=\".7\" pathLength=\"100\" stroke-dasharray=\"{segments} {:.2}\" transform=\"rotate(-90 {cx:.2} {cy:.2})\"/>",
                100.0 - segments as f64 * 2.0
            );
            for index in 0..segments {
                let angle = index as f64 / segments as f64 * TAU;
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".5\" stroke-width=\".7\"/>",
                    line(
                        cx + (radius + 4.0) * angle.cos(),
                        cy + (radius + 4.0) * angle.sin(),
                        cx + (radius + 9.0) * angle.cos(),
                        cy + (radius + 9.0) * angle.sin()
                    ),
                    theme.secondary
                );
            }
            add_circle(&mut out, cx, cy, 3.0, theme.primary, 0.85);
        }
        _ => {
            let size = 30.0 + variant as f64 * 2.0;
            let d = format!(
                "M{cx:.2} {:.2}L{:.2} {:.2}L{cx:.2} {:.2}L{:.2} {:.2}Z",
                cy - size,
                cx + size,
                cy + size * 0.35,
                cy + size,
                cx - size,
                cy + size * 0.35
            );
            let _ = write!(
                out,
                "<path d=\"{d}\" fill=\"url(#g0)\" fill-opacity=\".10\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".5\" stroke-width=\".7\"/>",
                line(cx - size, cy, cx + size, cy),
                theme.secondary
            );
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\"/>",
                line(cx, cy - size, cx, cy + size),
                theme.secondary
            );
        }
    }
    end_svg(&mut out);
    out
}

fn empty_svg(asset: &FullComponent, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0xE11E_0007 ^ asset.index as u64);
    let motif = asset.index % 10;
    let cx = width * 0.5;
    let cy = height * 0.5;
    let icon = 40.0 + rng.range(10) as f64;

    let _ = write!(
        out,
        "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{:.2}\" stroke=\"url(#g0)\" stroke-opacity=\".25\" stroke-width=\".8\" stroke-dasharray=\"3 6\"/>",
        icon + 24.0
    );

    match motif {
        0 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}V{:.2}H{:.2}Z\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/><path d=\"M{:.2} {:.2}H{:.2}\" stroke=\"{}\" stroke-opacity=\".5\" stroke-width=\".7\"/>",
                cx - icon,
                cy - 20.0,
                cx + icon,
                cy + 18.0,
                cx - icon,
                cx - 14.0,
                cy - 2.0,
                cx + 14.0,
                theme.secondary
            );
        }
        1 => {
            for index in 0..3 {
                let r = icon - index as f64 * 10.0;
                let _ = write!(
                    out,
                    "<path d=\"M{:.2} {:.2}Q{cx:.2} {:.2} {:.2} {:.2}\" stroke=\"url(#g0)\" stroke-opacity=\"{:.2}\" stroke-width=\"1\"/>",
                    cx - r,
                    cy + 8.0 - index as f64 * 4.0,
                    cy - r * 0.75,
                    cx + r,
                    cy + 8.0 - index as f64 * 4.0,
                    0.8 - index as f64 * 0.2
                );
            }
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                line(cx - icon, cy + icon * 0.55, cx + icon, cy - icon * 0.6),
                theme.secondary
            );
        }
        2 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}L{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}Z\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/>",
                cx - 22.0,
                cy - 28.0,
                cx + 22.0,
                cx + 14.0,
                cy,
                cx - 14.0,
                cy,
                cx - 22.0,
                cy - 28.0
            );
            add_circle(&mut out, cx, cy - 8.0, 3.0, theme.primary, 0.8);
        }
        3 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}H{:.2}L{:.2} {:.2}V{:.2}L{:.2} {:.2}Z\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/>",
                cx - icon,
                cy - 22.0,
                cx + icon,
                cx + 10.0,
                cy + 6.0,
                cy + 28.0,
                cx - 10.0,
                cy + 6.0
            );
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
                line(cx - 10.0, cy + 6.0, cx + 14.0, cy - 16.0),
                theme.secondary
            );
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
                line(cx + 14.0, cy - 16.0, cx + 28.0, cy + 6.0),
                theme.secondary
            );
        }
        4 => {
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{icon:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/><path d=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                line(cx, cy - icon * 0.55, cx, cy - icon * 0.15),
                theme.primary
            );
            add_circle(&mut out, cx, cy + 15.0, 3.0, theme.primary, 0.8);
        }
        5 => {
            let _ = write!(
                out,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"5\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/><path d=\"M{:.2} {:.2}V{:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}V{:.2}\" stroke=\"{}\" stroke-width=\"1.1\"/>",
                cx - 26.0,
                cy - 8.0,
                52.0,
                46.0,
                cx - 14.0,
                cy - 8.0,
                cy - 30.0,
                cx - 14.0,
                cy - 46.0,
                cx + 14.0,
                cy - 46.0,
                cx + 14.0,
                cy - 30.0,
                cy - 8.0,
                theme.secondary
            );
            add_circle(&mut out, cx, cy + 12.0, 3.0, theme.primary, 0.8);
        }
        6 => {
            let _ = write!(
                out,
                "<path d=\"M{:.2} {:.2}L{:.2} {:.2}H{:.2}L{:.2} {:.2}H{:.2}Z\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/>",
                cx - icon,
                cy - 10.0,
                cx - 18.0,
                cy - 24.0,
                cx + 30.0,
                cx + icon,
                cy + 22.0,
                cx - 18.0
            );
            let _ = write!(
                out,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".5\" stroke-width=\".7\"/>",
                line(cx - 18.0, cy - 24.0, cx - 18.0, cy + 22.0),
                theme.secondary
            );
        }
        7 => {
            let _ = write!(
                out,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{icon:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/><path d=\"M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}Z\" stroke=\"{}\" stroke-width=\"1\"/>",
                cx - 10.0,
                cy - 15.0,
                cx + 18.0,
                cy,
                cx - 10.0,
                cy + 15.0,
                theme.secondary
            );
        }
        8 => {
            for index in 0..8 {
                let angle = index as f64 / 8.0 * TAU;
                let _ = write!(
                    out,
                    "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.6\"/>",
                    line(
                        cx + (icon - 20.0) * angle.cos(),
                        cy + (icon - 20.0) * angle.sin(),
                        cx + (icon + 2.0) * angle.cos(),
                        cy + (icon + 2.0) * angle.sin()
                    )
                );
            }
            add_circle(&mut out, cx, cy, icon * 0.45, theme.primary, 0.25);
        }
        _ => {
            let points: Vec<(f64, f64)> = (0..10)
                .map(|index| {
                    let angle = index as f64 * TAU / 10.0 - TAU / 4.0;
                    let radius = if index % 2 == 0 { icon } else { icon * 0.44 };
                    (cx + radius * angle.cos(), cy + radius * angle.sin())
                })
                .collect();
            let star = path(&points, true);
            let _ = write!(
                out,
                "<path d=\"{star}\" stroke=\"url(#g0)\" stroke-width=\"1\"/>"
            );
            add_circle(&mut out, cx, cy + 6.0, icon * 0.35, theme.secondary, 0.3);
        }
    }
    end_svg(&mut out);
    out
}

fn title_frame(width: f64, height: f64) -> (f64, f64) {
    (width * 0.5, height * 0.5)
}

fn main_title_svg(asset: &FullTitle, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let (cx, cy) = title_frame(width, height);
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0x71A1_0008 ^ asset.index as u64);
    let style = asset.index % 5;
    let variant = asset.index / 5;
    let inner = cx - width * 0.25;
    let outer = width * 0.055;
    let mut wing = String::new();

    let _ = write!(
        wing,
        "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.4\"/><path d=\"{}\" stroke=\"url(#g0)\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
        line(outer, cy, inner, cy),
        line(outer + 24.0, cy + 7.0, inner - 8.0, cy + 7.0)
    );
    match style {
        0 => {
            add_diamond(
                &mut wing,
                inner - 12.0,
                cy,
                8.0 + rng.unit() * 4.0,
                theme.primary,
                0.8,
            );
            add_diamond(&mut wing, outer + 48.0, cy + 7.0, 4.0, theme.secondary, 0.7);
            for index in 0..3 + variant % 2 {
                let x = outer + 95.0 + index as f64 * 42.0;
                let h = 8.0 + rng.unit() * 14.0;
                let _ = write!(
                    wing,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".8\"/>",
                    line(x, cy - h, x, cy + h),
                    theme.secondary
                );
            }
        }
        1 => {
            let tip = outer + 46.0 + rng.range(20) as f64;
            let _ = write!(
                wing,
                "<path d=\"M{tip:.2} {cy:.2}L{:.2} {:.2}L{:.2} {:.2}Z\" fill=\"url(#g0)\" fill-opacity=\".14\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/>",
                outer + 110.0,
                cy - 24.0,
                inner - 32.0,
                cy + 20.0
            );
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                line(outer + 90.0, cy, inner - 20.0, cy),
                theme.secondary
            );
            add_circle(&mut wing, inner - 14.0, cy, 3.5, theme.primary, 0.8);
        }
        2 => {
            for index in 0..2 + variant % 2 {
                let offset = index as f64 * 8.0;
                let _ = write!(
                    wing,
                    "<path d=\"M{:.2} {cy:.2}Q{:.2} {:.2} {:.2} {cy:.2}\" stroke=\"url(#g0)\" stroke-opacity=\"{:.2}\" stroke-width=\"1\"/>",
                    outer + offset,
                    cx - 180.0,
                    cy - 52.0 - offset,
                    inner - offset,
                    0.7 - index as f64 * 0.18
                );
            }
            add_diamond(&mut wing, inner - 10.0, cy, 7.0, theme.primary, 0.75);
        }
        3 => {
            for index in 0..4 + variant % 2 {
                let x = outer + 60.0 + index as f64 * 68.0;
                let w = 18.0 + rng.range(26) as f64;
                let h = 5.0;
                let _ = write!(
                    wing,
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"1\" fill=\"{}\" fill-opacity=\".75\" stroke=\"none\"/>",
                    cy - h * 0.5,
                    if index % 2 == 0 {
                        theme.primary
                    } else {
                        theme.secondary
                    }
                );
            }
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".8\"/>",
                line(outer, cy + 12.0, inner, cy + 12.0),
                theme.secondary
            );
        }
        _ => {
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".8\"/>",
                line(outer, cy - 10.0, inner, cy - 10.0),
                theme.secondary
            );
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                line(outer + 30.0, cy + 18.0, inner - 20.0, cy + 18.0),
                theme.secondary
            );
            for index in 0..3 + variant % 2 {
                let x = outer + 100.0 + index as f64 * 44.0;
                add_circle(
                    &mut wing,
                    x,
                    cy,
                    2.0 + index as f64 * 0.6,
                    theme.primary,
                    0.8,
                );
            }
        }
    }
    let _ = write!(
        out,
        "{wing}<g transform=\"translate({width:.2} 0) scale(-1 1)\">{wing}</g>"
    );
    let _ = write!(
        out,
        "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\" stroke-dasharray=\"2 7\"/>",
        line(cx - 140.0, height - 14.0, cx + 140.0, height - 14.0),
        theme.secondary
    );
    end_svg(&mut out);
    out
}

fn section_title_svg(asset: &FullTitle, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let (cx, cy) = title_frame(width, height);
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0x71B2_0009 ^ asset.index as u64);
    let style = asset.index % 4;
    let inner = cx - width * 0.28;
    let outer = width * 0.06;
    let mut wing = String::new();

    let _ = write!(
        wing,
        "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.3\"/>",
        line(outer, cy, inner, cy)
    );
    match style {
        0 => {
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".7\"/>",
                line(outer + 24.0, cy - 8.0, inner - 18.0, cy - 8.0),
                theme.secondary
            );
            add_diamond(&mut wing, inner - 8.0, cy, 6.0, theme.primary, 0.8);
        }
        1 => {
            for index in 0..2 + rng.range(3) {
                let x = outer + 60.0 + index as f64 * 34.0;
                let _ = write!(
                    wing,
                    "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".7\"/>",
                    line(x, cy - 11.0, x, cy + 11.0),
                    theme.secondary
                );
            }
            add_circle(&mut wing, inner - 6.0, cy, 3.0, theme.primary, 0.85);
        }
        2 => {
            let _ = write!(
                wing,
                "<path d=\"M{:.2} {:.2}L{:.2} {:.2}H{:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.1\"/>",
                outer,
                cy + 12.0,
                outer + 50.0,
                cy - 10.0,
                inner - 24.0
            );
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".4\" stroke-width=\".7\"/>",
                line(outer + 56.0, cy + 12.0, inner, cy + 12.0),
                theme.secondary
            );
        }
        _ => {
            for index in 0..3 + rng.range(2) {
                let x = outer + 70.0 + index as f64 * 36.0;
                add_circle(&mut wing, x, cy - 7.0, 2.0, theme.primary, 0.75);
                add_circle(&mut wing, x, cy + 7.0, 2.0, theme.secondary, 0.6);
            }
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".4\" stroke-width=\".7\"/>",
                line(outer + 20.0, cy, inner - 20.0, cy),
                theme.secondary
            );
        }
    }
    let _ = write!(
        out,
        "{wing}<g transform=\"translate({width:.2} 0) scale(-1 1)\">{wing}</g>"
    );
    end_svg(&mut out);
    out
}

fn framed_title_svg(asset: &FullTitle, theme: &Theme) -> String {
    let width = asset.width as f64;
    let height = asset.height as f64;
    let (cx, cy) = title_frame(width, height);
    let mut out = String::new();
    start_svg(&mut out, &asset.id, asset.width, asset.height, theme);
    let mut rng = Rng::new(0x71C3_000A ^ asset.index as u64);
    let style = asset.index % 3;
    let inner = cx - width * 0.28;
    let outer = width * 0.075;
    let mut wing = String::new();

    let _ = write!(
        wing,
        "<path d=\"{}\" stroke=\"url(#g0)\" stroke-width=\"1.5\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".8\"/>",
        line(outer, cy, inner, cy),
        line(outer + 30.0, cy + 20.0, inner - 20.0, cy + 20.0),
        theme.secondary
    );
    let _ = write!(
        wing,
        "<path d=\"M{outer:.2} {:.2}V{:.2}H{:.2}\" stroke=\"url(#g0)\" stroke-width=\"1.2\"/>",
        cy - 26.0,
        cy + 32.0,
        inner - 8.0
    );
    match style {
        0 => {
            let _ = write!(
                wing,
                "<path d=\"M{outer:.2} {:.2}H{:.2}M{outer:.2} {:.2}H{:.2}\" stroke=\"{}\" stroke-opacity=\".55\" stroke-width=\".8\"/>",
                height * 0.13,
                outer + 150.0 + rng.range(60) as f64,
                height * 0.87,
                outer + 120.0 + rng.range(80) as f64,
                theme.secondary
            );
            add_diamond(&mut wing, inner - 18.0, cy, 8.0, theme.primary, 0.8);
        }
        1 => {
            for index in 0..3 + rng.range(2) {
                let x = outer + 100.0 + index as f64 * 46.0;
                add_diamond(&mut wing, x, cy, 5.0 + index as f64, theme.primary, 0.65);
            }
            let _ = write!(
                wing,
                "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".45\" stroke-width=\".7\"/>",
                line(outer, cy - 22.0, inner, cy - 22.0),
                theme.secondary
            );
        }
        _ => {
            let _ = write!(
                wing,
                "<path d=\"M{outer:.2} {:.2}H{:.2}L{:.2} {:.2}V{:.2}H{:.2}\" stroke=\"url(#g0)\" stroke-width=\"1\"/>",
                cy - 32.0,
                inner - 22.0,
                inner - 10.0,
                cy - 22.0,
                cy + 22.0,
                outer + 20.0
            );
            for index in 0..2 + rng.range(2) {
                let x = outer + 160.0 + index as f64 * 40.0;
                add_circle(&mut wing, x, cy, 2.0 + index as f64, theme.primary, 0.8);
            }
        }
    }
    let _ = write!(
        out,
        "{wing}<g transform=\"translate({width:.2} 0) scale(-1 1)\">{wing}</g>"
    );
    let _ = write!(
        out,
        "<path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\"/><path d=\"{}\" stroke=\"{}\" stroke-opacity=\".35\" stroke-width=\".7\"/>",
        line(cx - 250.0, height * 0.15, cx - 180.0, height * 0.15),
        theme.secondary,
        line(cx + 180.0, height * 0.15, cx + 250.0, height * 0.15),
        theme.secondary
    );
    end_svg(&mut out);
    out
}
