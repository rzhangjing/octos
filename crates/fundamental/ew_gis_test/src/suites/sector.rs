//! Sector APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, PlotElement};

/// Sector cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "sector.shape",
        category: Category::Sector,
        name: "圆心、半径、扫角、填充、环、整圆",
        apis: &[
            "PlotDocument::add_sector",
            "SectorElement::set_center",
            "SectorElement::set_radius_m",
            "SectorElement::set_sweep",
            "SectorElement::set_dash",
            "SectorElement::set_fill_style",
            "SectorElement::ring",
            "SectorElement::is_full_circle",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_sector(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            settings.f64("radius_m", 100_000.0),
            settings.f64("start_deg", 0.0),
            settings.f64("end_deg", 90.0),
        );
        if let Some(PlotElement::Sector(sector)) = document.element_mut(id) {
            sector.set_center(116.4, 39.4);
            sector.set_radius_m(90_000.0);
            sector.set_sweep(15.0, 75.0);
            sector.set_dash(DashStyle::Solid);
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("扇区填充非空", !built.fill.is_empty());
    result.check("扇区描边非空", !built.lines.is_empty());
    if let Some(PlotElement::Sector(sector)) = document.elements().first() {
        result.close("圆心经度", sector.position()[0], 116.4, 1e-9);
        result.check("扇区环非空", !sector.ring().is_empty());
        result.check("非整圆", !sector.is_full_circle());
    }
    result.finish()
}
