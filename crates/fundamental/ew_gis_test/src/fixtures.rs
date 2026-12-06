//! Shared document/fixture builders used by the suites.

use ew_gis::{
    math::geo::Ellipsoid,
    scene::{
        SceneMode,
        plot::{
            CommonStyle, DashStyle, DemoShapes, Element, ElementId, FillStyle, LayerId,
            PlotDocument, PlotElement, PlotGeometry, PointElement, PointShape,
        },
    },
};

use crate::harness::Settings;

/// Create a clean document with the demo overlays disabled.
pub fn document() -> PlotDocument {
    PlotDocument::new(DemoShapes::empty())
}

/// Default layer of a document.
pub fn layer(document: &PlotDocument) -> LayerId {
    document.layers().default_layer()
}

/// Style derived from the suite settings.
pub fn common_style(settings: &Settings) -> CommonStyle {
    CommonStyle {
        fill: if settings.fill {
            settings.rgba("fill_rgba", [0.2, 0.6, 0.9, 0.55])
        } else {
            [0.0, 0.0, 0.0, 0.0]
        },
        stroke: settings.rgba("stroke_rgba", [0.8, 0.95, 1.0, 1.0]),
        stroke_px: if settings.stroke {
            settings.f32("stroke_px", 2.0)
        } else {
            0.0
        },
    }
}

/// Apply the common style and common element flags.
pub fn apply_common(document: &mut PlotDocument, id: ElementId, settings: &Settings) {
    if let Some(element) = document.element_mut(id) {
        element.set_style(common_style(settings));
        element.set_enabled(settings.flag("enabled", true));
        element.set_visible(settings.flag("visible", true));
        element.set_order(settings.f64("order", 100.0) as i32);
    }
}

/// Build the `PlotGeometry` for a document in plane mode.
pub fn geometry(document: &PlotDocument) -> PlotGeometry {
    PlotGeometry::from_document(document, SceneMode::Plane, Ellipsoid::WGS84)
}

/// Add points in a small grid and return their ids.
pub fn points(document: &mut PlotDocument, count: usize) -> Vec<ElementId> {
    let layer = layer(document);
    let lon = 116.0;
    let lat = 39.0;
    (0..count.max(1))
        .map(|index| document.add_point(layer, lon + index as f64 * 0.01, lat, 8.0))
        .collect()
}

/// Parse a fill style index used by detailed settings.
pub fn fill_style(settings: &Settings) -> FillStyle {
    let angle = settings.f32("gradient_angle", 30.0);
    match settings.usize("fill_style", 0) {
        1 => FillStyle::Hatch {
            spacing_px: 8.0,
            thickness_px: 2.0,
            angle_deg: angle,
        },
        2 => FillStyle::CrossHatch {
            spacing_px: 10.0,
            thickness_px: 1.5,
            angle_deg: angle,
        },
        3 => FillStyle::Dots {
            spacing_px: 12.0,
            radius_px: 2.0,
        },
        4 => FillStyle::LinearGradient {
            start: settings.rgba("fill_rgba", [1.0, 0.2, 0.2, 1.0]),
            end: settings.rgba("stroke_rgba", [0.2, 0.4, 1.0, 1.0]),
            angle_deg: angle,
        },
        5 => FillStyle::Checker { cell_px: 10.0 },
        _ => FillStyle::Solid,
    }
}

/// Parse a dash style index used by detailed settings.
pub fn dash_style(settings: &Settings, fallback: DashStyle) -> DashStyle {
    match settings.usize("dash_kind", 0) {
        1 => DashStyle::Dashed {
            dash_m: settings.f32("dash_m", 400.0),
            gap_m: settings.f32("gap_m", 200.0),
        },
        2 => DashStyle::Dotted {
            dash_m: settings.f32("dash_m", 400.0),
            gap_m: settings.f32("gap_m", 200.0),
        },
        _ => fallback,
    }
}

/// Set a fill style on any element that supports it.
pub fn apply_fill_style(document: &mut PlotDocument, id: ElementId, style: FillStyle) {
    if let Some(element) = document.element_mut(id) {
        match element {
            PlotElement::Area(area) => area.set_fill_style(style),
            PlotElement::Rectangle(rectangle) => rectangle.set_fill_style(style),
            PlotElement::Ellipse(ellipse) => ellipse.set_fill_style(style),
            PlotElement::Arrow(arrow) => arrow.set_fill_style(style),
            PlotElement::Sector(sector) => sector.set_fill_style(style),
            PlotElement::Curve(curve) => curve.set_fill_style(style),
            _ => {}
        }
    }
}

/// Deterministic batch positions for a page's batch form.
///
/// `layout`, `spacing_m`, `jitter_m` and `seed` all come from the element
/// page schema, so changing the batch section changes the actual fixtures.
pub fn positions(settings: &Settings, lon: f64, lat: f64) -> Vec<[f64; 2]> {
    let count = settings.count.max(1);
    let spacing = settings.f64("spacing_m", 2000.0) / 111_320.0;
    let jitter = settings.f64("jitter_m", 0.0) / 111_320.0;
    let layout = settings
        .values
        .get("layout")
        .map(String::as_str)
        .unwrap_or("row");
    let mut seed = settings.seed.max(1);
    let mut random = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    };
    (0..count)
        .map(|index| {
            let (dx, dy) = match layout {
                "grid" => {
                    let columns = (count as f64).sqrt().ceil().max(1.0) as usize;
                    (
                        (index % columns) as f64 * spacing.max(1e-6),
                        (index / columns) as f64 * spacing.max(1e-6),
                    )
                }
                "random" => (
                    random() * spacing.max(1e-6) * count as f64,
                    random() * spacing.max(1e-6) * count as f64,
                ),
                _ => (index as f64 * spacing.max(1e-6), 0.0),
            };
            [lon + dx + random() * jitter, lat + dy + random() * jitter]
        })
        .collect()
}

/// Offsets applied to a common style for alternating/random batch styles.
pub fn batch_color(settings: &Settings, base: [f32; 4], index: usize) -> [f32; 4] {
    match settings
        .values
        .get("batch_style")
        .map(String::as_str)
        .unwrap_or("same")
    {
        "alternate" if index % 2 == 1 => [base[2], base[0], base[1], base[3]],
        "random" => {
            let shift = ((index * 37) % 100) as f32 / 100.0;
            [shift, base[1], 1.0 - shift, base[3]]
        }
        _ => base,
    }
}
/// Set a point shape by encoded index.
pub fn point_shape(value: usize) -> PointShape {
    match value {
        1 => PointShape::Square,
        2 => PointShape::Diamond,
        _ => PointShape::Disc,
    }
}

/// Create a single point fixture.
pub fn one_point(document: &mut PlotDocument) -> ElementId {
    document.add_point(layer(document), 116.0, 39.0, 8.0)
}

/// Convert a point element back to its common shell for assertions.
pub fn as_point(document: &PlotDocument, id: ElementId) -> Option<&PointElement> {
    match document.element(id) {
        Some(PlotElement::Point(point)) => Some(point),
        _ => None,
    }
}
