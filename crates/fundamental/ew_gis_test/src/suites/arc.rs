//! Arc APIs.

use crate::{
    fixtures::{apply_common, dash_style, document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, PlotElement};

/// Arc cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "arc.path",
        category: Category::Arc,
        name: "圆心、半径、扫角、虚线、路径",
        apis: &[
            "PlotDocument::add_arc",
            "ArcElement::set_center",
            "ArcElement::set_radius_m",
            "ArcElement::set_sweep",
            "ArcElement::set_dash",
            "ArcElement::path",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_arc(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            settings.f64("radius_m", 80_000.0),
            settings.f64("start_deg", 0.0),
            settings.f64("end_deg", 180.0),
        );
        if let Some(PlotElement::Arc(arc)) = document.element_mut(id) {
            arc.set_center(116.3, 39.3);
            arc.set_radius_m(70_000.0);
            arc.set_sweep(15.0, 165.0);
            arc.set_dash(dash_style(
                settings,
                DashStyle::Dashed {
                    dash_m: 400.0,
                    gap_m: 200.0,
                },
            ));
        }
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("圆弧线几何非空", !built.lines.is_empty());
    if let Some(PlotElement::Arc(arc)) = document.elements().first() {
        result.close("圆心经度", arc.position()[0], 116.3, 1e-9);
        result.check("圆弧路径非空", !arc.path().is_empty());
    }
    result.finish()
}
