//! Arrow APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer, positions},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{ArrowHead, PlotElement};

/// Arrow cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "arrow.shape",
        category: Category::Arrow,
        name: "头部、尾宽、头尺寸、顶点箭头",
        apis: &[
            "PlotDocument::add_arrow",
            "PlotDocument::add_arrow_with_head",
            "ArrowElement::set_points",
            "ArrowElement::set_width_m",
            "ArrowElement::set_tail_width_m",
            "ArrowElement::set_head_size_m",
            "ArrowElement::set_vertex_heads",
            "ArrowElement::set_head",
            "ArrowElement::set_fill_style",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let vertices = settings.vertices.max(2);
    let length = settings.f64("length_m", 60_000.0);
    let bearing = settings.f64("bearing_deg", 45.0).to_radians();
    let selected_head = match settings
        .values
        .get("head")
        .map(String::as_str)
        .unwrap_or("end")
    {
        "none" => ArrowHead::End,
        "both" => ArrowHead::Both,
        "dovetail" => ArrowHead::Dovetail,
        "dovetail_both" => ArrowHead::DovetailBoth,
        _ => ArrowHead::End,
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
        let id = document.add_arrow_with_head(
            layer,
            points.clone(),
            settings.f64("width_m", 20_000.0),
            selected_head,
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element_mut(id) {
            arrow.set_points(points);
            arrow.set_width_m(settings.f64("width_m", 15_000.0));
            arrow.set_tail_width_m(settings.f64("tail_width_m", 0.0));
            arrow.set_head_size_m(
                settings.f64("head_width_m", 0.0),
                settings.f64("head_length_m", 0.0),
            );
            arrow.set_vertex_heads(settings.flag("vertex_heads", false));
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("箭头填充非空", !built.fill.is_empty());
    if let Some(PlotElement::Arrow(arrow)) = document.elements().first() {
        result.eq("箭头控制点数", arrow.points.len(), vertices);
        result.check(
            "顶点箭头开关",
            arrow.vertex_heads == settings.flag("vertex_heads", false),
        );
        result.check("头部枚举", arrow.head == selected_head);
    }
    result.finish()
}
