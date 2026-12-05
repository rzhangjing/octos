//! Batch and performance cases.

use std::time::Instant;

use crate::{
    fixtures::{document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{CommonStyle, ElementId, PlotElement, PointElement};

/// Performance cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "performance.batch",
        category: Category::Performance,
        name: "批量插入、改样式、平移、几何构建",
        apis: &[
            "PlotDocument::add_elements",
            "PlotDocument::set_elements_style",
            "PlotDocument::translate_elements",
            "PlotGeometry::from_document",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let count = settings.usize("batch_count", 10_000).clamp(1, 200_000);
    let points = (0..count).map(|index| {
        PlotElement::Point(PointElement::new(
            ElementId(0),
            layer,
            (index % 360) as f64 - 180.0,
            (index / 360) as f64 * 0.1 - 80.0,
            4.0,
        ))
    });
    let started = Instant::now();
    let ids = document.add_elements(points);
    let insert_ms = started.elapsed().as_secs_f64() * 1000.0;
    result.eq("批量插入数量", ids.len(), count);
    result.check_with(
        "插入耗时",
        insert_ms < settings.f64("max_ms", 5_000.0),
        format!("{insert_ms:.1} ms"),
    );
    let started = Instant::now();
    let styled = document.set_elements_style(
        ids.iter().copied(),
        CommonStyle {
            fill: [1.0, 0.2, 0.1, 1.0],
            stroke: [1.0, 1.0, 1.0, 1.0],
            stroke_px: if settings.stroke { 2.0 } else { 0.0 },
        },
    );
    let style_ms = started.elapsed().as_secs_f64() * 1000.0;
    result.eq("批量样式数量", styled, count);
    result.check_with(
        "样式耗时",
        style_ms < settings.f64("max_ms", 5_000.0),
        format!("{style_ms:.1} ms"),
    );
    let started = Instant::now();
    let built = geometry(&document);
    let build_ms = started.elapsed().as_secs_f64() * 1000.0;
    result.check("几何非空", !built.points.is_empty());
    result.check_with(
        "几何耗时",
        build_ms < settings.f64("max_ms", 5_000.0),
        format!("{build_ms:.1} ms"),
    );
    let moved = document.translate_elements(
        ids.iter().copied(),
        settings.f64("translate_lon", 0.01),
        settings.f64("translate_lat", 0.01),
    );
    result.eq("批量平移数量", moved, count);
    result.note(format!(
        "count={count}, insert={insert_ms:.1}ms, style={style_ms:.1}ms, geometry={build_ms:.1}ms"
    ));
    result.finish()
}
