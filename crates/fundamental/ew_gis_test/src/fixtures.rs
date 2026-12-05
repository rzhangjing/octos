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
