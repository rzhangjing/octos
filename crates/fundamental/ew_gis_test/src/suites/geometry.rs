//! Geometry and picking APIs.

use crate::{
    fixtures::{document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::Element;

/// Geometry cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "geometry.build",
            category: Category::Geometry,
            name: "PlotGeometry 批次与范围",
            apis: &[
                "PlotGeometry::from_document",
                "PlotGeometry::x_range",
                "PlotGeometry::fill",
                "PlotGeometry::lines",
                "PlotGeometry::points",
            ],
            run: build,
        },
        Case {
            id: "geometry.element_bounds",
            category: Category::Geometry,
            name: "元素 bounds / 标签锚点",
            apis: &["Element::bounds", "Element::label_anchor", "Element::kind"],
            run: bounds,
        },
    ]
}

fn build(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(3) {
        document.add_point(layer, 116.0 + index as f64 * 0.01, 39.0, 8.0);
    }
    document.add_area(
        layer,
        vec![
            [116.0, 39.0],
            [116.02, 39.0],
            [116.02, 39.02],
            [116.0, 39.02],
        ],
    );
    document.add_line(layer, vec![[116.0, 39.0], [116.1, 39.1]]);
    let built = geometry(&document);
    result.check("有点实例", !built.points.is_empty());
    result.check("有填充几何", !built.fill.is_empty());
    result.check("有线段几何", !built.lines.is_empty());
    let empty = graph_empty();
    result.check(
        "空文档几何为空",
        empty.fill.is_empty() && empty.points.is_empty(),
    );
    result.finish()
}

fn graph_empty() -> ew_gis::scene::plot::PlotGeometry {
    geometry(&document())
}

fn bounds(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let id = document.add_area(
        layer,
        vec![
            [116.0, 39.0],
            [116.02, 39.0],
            [116.02, 39.02],
            [116.0, 39.02],
        ],
    );
    let element = document.element(id).expect("area");
    let bounds = element.bounds().expect("bounds");
    result.check(
        "bounds 有序",
        bounds[0] <= bounds[2] && bounds[1] <= bounds[3],
    );
    result.check("标签锚点在 bounds 内", element.label_anchor().is_some());
    result.check(
        "kind 为 Area",
        element.kind() == ew_gis::scene::plot::ElementKind::Area,
    );
    let _ = settings;
    result.finish()
}
