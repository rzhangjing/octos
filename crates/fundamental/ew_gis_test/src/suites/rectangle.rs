//! Rectangle APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, dash_style, document, geometry, layer, positions},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, PlotElement};

/// Rectangle cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "rectangle.shape",
        category: Category::Rectangle,
        name: "中心、尺寸、旋转、填充、环",
        apis: &[
            "PlotDocument::add_rectangle",
            "RectangleElement::set_center",
            "RectangleElement::set_size_m",
            "RectangleElement::set_rotation_deg",
            "RectangleElement::set_dash",
            "RectangleElement::set_fill_style",
            "RectangleElement::ring",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for [lon, lat] in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    ) {
        let id = document.add_rectangle(
            layer,
            lon,
            lat,
            settings.f64("width_m", 50_000.0),
            settings.f64("height_m", 30_000.0),
        );
        if let Some(PlotElement::Rectangle(rectangle)) = document.element_mut(id) {
            rectangle.set_rotation_deg(settings.f64("rotation_deg", 15.0));
            rectangle.set_dash(dash_style(settings, DashStyle::Solid));
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("矩形填充非空", !built.fill.is_empty());
    if let Some(PlotElement::Rectangle(rectangle)) = document.elements().first() {
        result.close(
            "中心经度",
            rectangle.position()[0],
            settings.f64("lon", 116.0),
            1e-9,
        );
        result.check("矩形环非空", !rectangle.ring().is_empty());
    }
    result.finish()
}
