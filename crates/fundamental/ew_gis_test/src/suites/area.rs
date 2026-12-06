//! Area polygon APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer, positions},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::PlotElement;

/// Area cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "area.polygon",
        category: Category::Area,
        name: "多边形、顶点、填充、环",
        apis: &[
            "PlotDocument::add_area",
            "AreaElement::set_ring",
            "AreaElement::set_dash",
            "AreaElement::set_fill_style",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let vertices = settings.vertices.max(3);
    let radius = settings.f64("radius_m", 30_000.0) / 111_320.0;
    let rotation = settings.f64("rotation_deg", 0.0).to_radians();
    for [lon, lat] in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    ) {
        let ring = (0..vertices)
            .map(|vertex| {
                let angle = rotation + std::f64::consts::TAU * vertex as f64 / vertices as f64;
                [lon + angle.cos() * radius, lat + angle.sin() * radius]
            })
            .collect();
        let id = document.add_area(layer, ring);
        if let Some(PlotElement::Area(area)) = document.element_mut(id) {
            area.set_dash(crate::fixtures::dash_style(
                settings,
                ew_gis::scene::plot::DashStyle::Solid,
            ));
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("面填充非空", !built.fill.is_empty());
    if let Some(PlotElement::Area(area)) = document.elements().first() {
        result.eq("面积顶点数", area.ring.len(), vertices);
        result.check("面积顶点数 >= 3", area.ring.len() >= 3);
    }
    result.finish()
}
