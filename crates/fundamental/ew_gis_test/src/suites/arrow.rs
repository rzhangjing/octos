//! Arrow APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer},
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
    for index in 0..settings.count.max(1) {
        let lon = settings.f64("lon", 116.0) + index as f64 * 0.02;
        let lat = settings.f64("lat", 39.0);
        let step_lon = settings.f64("step_lon", 0.01);
        let step_lat = settings.f64("step_lat", 0.01);
        let id = document.add_arrow_with_head(
            layer,
            vec![
                [lon, lat],
                [lon + step_lon, lat + step_lat],
                [lon + step_lon * 2.0, lat],
            ],
            settings.f64("width_m", 20_000.0),
            match settings.usize("head", 0) {
                1 => ArrowHead::Both,
                2 => ArrowHead::Dovetail,
                3 => ArrowHead::DovetailBoth,
                _ => ArrowHead::End,
            },
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element_mut(id) {
            arrow.set_points(vec![[lon, lat], [lon + step_lon, lat + step_lat]]);
            arrow.set_width_m(settings.f64("width_m", 15_000.0));
            arrow.set_tail_width_m(settings.f64("tail_width_m", 5_000.0));
            arrow.set_head_size_m(
                settings.f64("head_width_m", 60_000.0),
                settings.f64("head_length_m", 50_000.0),
            );
            arrow.set_vertex_heads(settings.flag("vertex_heads", true));
            arrow.set_head(ArrowHead::Both);
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("箭头填充非空", !built.fill.is_empty());
    if let Some(PlotElement::Arrow(arrow)) = document.elements().first() {
        result.eq("箭头控制点数", arrow.points.len(), 2);
        result.check("顶点箭头开关", arrow.vertex_heads);
        result.check("头部枚举", matches!(arrow.head, ArrowHead::Both));
    }
    result.finish()
}
