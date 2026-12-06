//! Curve element APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer, positions},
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
    let vertices = settings.vertices.max(2);
    let length = settings.f64("length_m", 50_000.0);
    let bearing = settings.f64("bearing_deg", 30.0).to_radians();
    let kind = match settings
        .values
        .get("kind")
        .map(String::as_str)
        .unwrap_or("cardinal")
    {
        "bezier" => CurveKind::Bezier,
        "closed" => CurveKind::Closed,
        _ => CurveKind::Cardinal,
    };
    let arrow = match settings
        .values
        .get("arrow")
        .map(String::as_str)
        .unwrap_or("none")
    {
        "start" => LineArrow::Start,
        "end" => LineArrow::End,
        "both" => LineArrow::Both,
        _ => LineArrow::None,
    };
    for [lon, lat] in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    ) {
        let points: Vec<[f64; 2]> = (0..vertices)
            .map(|index| {
                let distance = length * index as f64 / (vertices - 1) as f64;
                [
                    lon + bearing.sin() * distance / 111_320.0,
                    lat + bearing.cos() * distance / 111_320.0,
                ]
            })
            .collect();
        let id = document.add_curve(layer, points, kind);
        if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
            curve.set_arrows(arrow, settings.f64("arrow_size_m", 8_000.0));
            curve.set_arrow_head_width_m(settings.f64("arrow_width_m", 0.0));
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("曲线线几何非空", !built.lines.is_empty());
    if let Some(PlotElement::Curve(curve)) = document.elements().first() {
        result.eq("控制点数", curve.points().len(), vertices);
        result.check("曲线类型", curve.is_closed() == (kind == CurveKind::Closed));
        result.check("路径非空", !curve.path().is_empty());
        if kind == CurveKind::Closed {
            result.check("闭合环非空", !curve.ring().is_empty());
        }
    }
    result.finish()
}
