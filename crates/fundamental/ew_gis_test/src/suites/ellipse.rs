//! Ellipse APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, PlotElement};

/// Ellipse cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "ellipse.shape",
        category: Category::Ellipse,
        name: "半轴、旋转、填充、环",
        apis: &[
            "PlotDocument::add_ellipse",
            "EllipseElement::set_center",
            "EllipseElement::set_radii_m",
            "EllipseElement::set_rotation_deg",
            "EllipseElement::set_dash",
            "EllipseElement::set_fill_style",
            "EllipseElement::ring",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_ellipse(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            settings.f64("semi_major_m", 40_000.0),
            settings.f64("semi_minor_m", 20_000.0),
        );
        if let Some(PlotElement::Ellipse(ellipse)) = document.element_mut(id) {
            ellipse.set_center(116.2, 39.2);
            ellipse.set_radii_m(30_000.0, 10_000.0);
            ellipse.set_rotation_deg(settings.f64("rotation_deg", 20.0));
            ellipse.set_dash(DashStyle::Dotted {
                dash_m: 300.0,
                gap_m: 150.0,
            });
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("椭圆填充非空", !built.fill.is_empty());
    result.check("椭圆描边非空", !built.lines.is_empty());
    if let Some(PlotElement::Ellipse(ellipse)) = document.elements().first() {
        result.close("椭圆中心经度", ellipse.position()[0], 116.2, 1e-9);
        result.check("椭圆环非空", !ellipse.ring().is_empty());
    }
    result.finish()
}
