//! Search-area APIs.

use crate::{
    fixtures::{apply_common, apply_fill_style, dash_style, document, geometry, layer, positions},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, PlotElement, SearchAreaKind};

/// Search-area cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "search_area.kinds",
        category: Category::SearchArea,
        name: "Polygon/Parallel/Sector/Cluster、平行宽度",
        apis: &[
            "PlotDocument::add_search_area",
            "SearchAreaKind::polygon",
            "SearchAreaKind::parallel",
            "SearchAreaKind::sector",
            "SearchAreaKind::cluster",
            "SearchAreaElement::set_parallel_width",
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
    let width = settings.f64("width_m", 20_000.0);
    let start = settings.f64("start_deg", 30.0);
    let end = settings.f64("end_deg", 150.0);
    let selected = settings
        .values
        .get("kind")
        .map(String::as_str)
        .unwrap_or("sector");
    for [lon, lat] in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    ) {
        let kind = match selected {
            "polygon" => SearchAreaKind::polygon(
                (0..vertices)
                    .map(|index| {
                        let angle = std::f64::consts::TAU * index as f64 / vertices as f64;
                        [lon + angle.cos() * radius, lat + angle.sin() * radius]
                    })
                    .collect(),
            ),
            "parallel" => SearchAreaKind::parallel(
                vec![[lon, lat], [lon + radius * 2.0, lat + radius]],
                width,
            ),
            "cluster" => SearchAreaKind::cluster(lon, lat, radius),
            _ => SearchAreaKind::sector(lon, lat, radius, start, end),
        };
        let id = document.add_search_area(layer, kind);
        if let Some(PlotElement::SearchArea(area)) = document.element_mut(id) {
            area.set_dash(dash_style(settings, DashStyle::Solid));
        }
        apply_fill_style(&mut document, id, crate::fixtures::fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("搜索区填充非空", !built.fill.is_empty());
    result.eq(
        "搜索区数量",
        document.elements().len(),
        settings.count.max(1),
    );
    result.finish()
}
