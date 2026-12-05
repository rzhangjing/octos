//! Curve APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{CurveKind, LineArrow, PlotElement};

/// Curve cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "curve.kind",
        category: Category::Curve,
        name: "Bezier/Cardinal/Closed、点、箭头、路径",
        apis: &[
            "PlotDocument::add_curve",
            "CurveElement::set_points",
            "CurveElement::set_kind",
            "CurveElement::set_arrows",
            "CurveElement::set_arrow_head_width_m",
            "CurveElement::set_dash",
            "CurveElement::set_fill_style",
            "CurveElement::points",
            "CurveElement::path",
            "CurveElement::ring",
            "CurveElement::is_closed",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let lon = settings.f64("lon", 116.0) + index as f64 * 0.02;
        let lat = settings.f64("lat", 39.0);
        let step_lon = settings.f64("step_lon", 0.01);
        let step_lat = settings.f64("step_lat", 0.02);
        let kind = match settings.usize("kind", 0) {
            1 => CurveKind::Cardinal,
            2 => CurveKind::Closed,
            _ => CurveKind::Bezier,
        };
        let id = document.add_curve(
            layer,
            vec![
                [lon, lat],
                [lon + step_lon, lat + step_lat],
                [lon + step_lon * 2.0, lat],
            ],
            kind,
        );
        if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
            curve.set_points(vec![
                [lon, lat],
                [lon + step_lon, lat + step_lat],
                [lon + step_lon * 2.0, lat],
                [lon + step_lon * 3.0, lat + step_lat],
            ]);
            curve.set_kind(CurveKind::Closed);
            curve.set_arrows(LineArrow::End, settings.f64("width_m", 20_000.0));
            curve.set_arrow_head_width_m(8_000.0);
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("曲线线几何非空", !built.lines.is_empty());
    result.check("曲线填充/箭头非空", !built.fill.is_empty());
    if let Some(PlotElement::Curve(curve)) = document.elements().first() {
        result.eq("控制点数", curve.points().len(), 4);
        result.check("闭合曲线", curve.is_closed());
        result.check("路径非空", !curve.path().is_empty());
        result.check("闭合环非空", !curve.ring().is_empty());
    }
    result.finish()
}
