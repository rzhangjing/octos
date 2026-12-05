//! Search-area APIs.

use crate::{
    fixtures::{apply_common, document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{PlotElement, SearchAreaKind};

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
    let lon = settings.f64("lon", 116.0);
    let lat = settings.f64("lat", 39.0);
    let radius = settings.f64("radius_m", 100_000.0);
    let width = settings.f64("width_m", 20_000.0);
    let kinds = [
        SearchAreaKind::polygon(vec![[lon, lat], [lon + 0.1, lat], [lon + 0.1, lat + 0.1]]),
        SearchAreaKind::parallel(vec![[lon, lat], [lon + 0.2, lat + 0.2]], width),
        SearchAreaKind::sector(lon, lat, radius, 0.0, 90.0),
        SearchAreaKind::cluster(lon, lat, radius * 0.3),
    ];
    let selected = settings.usize("kind", 0).min(3);
    let all = settings.flag("all_kinds", false);
    for (index, kind) in kinds.into_iter().enumerate() {
        if !all && index != selected {
            continue;
        }
        let id = document.add_search_area(layer, kind);
        if let Some(PlotElement::SearchArea(area)) = document.element_mut(id) {
            area.set_parallel_width(width);
        }
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    result.check("搜索区填充非空", !built.fill.is_empty());
    result.check("搜索区非空", !document.elements().is_empty());
    result.finish()
}
