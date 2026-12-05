//! GeoJSON import/export APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use crate::{fixtures::document, fixtures::layer};
use ew_gis::{data::load_geojson_str, export::document_geojson};

/// Data cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "data.geojson_import",
            category: Category::Data,
            name: "GeoJSON 字符串导入",
            apis: &[
                "load_geojson_str",
                "LoadedShapes::feature_count",
                "LoadedShapes::shapes",
            ],
            run: import,
        },
        Case {
            id: "data.geojson_export",
            category: Category::Data,
            name: "文档导出 GeoJSON",
            apis: &[
                "document_geojson",
                "PlotDocument::add_point",
                "PlotDocument::add_line",
                "PlotDocument::add_area",
            ],
            run: export,
        },
    ]
}

fn import(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let text = r#"{
      "type": "FeatureCollection",
      "features": [
        {"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[116.0,39.0]}},
        {"type":"Feature","properties":{},"geometry":{"type":"LineString","coordinates":[[116.0,39.0],[116.1,39.1]]}},
        {"type":"Feature","properties":{},"geometry":{"type":"Polygon","coordinates":[[[116.0,39.0],[116.1,39.0],[116.1,39.1],[116.0,39.0]]]}}
      ]
    }"#;
    let loaded = load_geojson_str(text, "inline").expect("valid geojson");
    result.check("导入要素数 >= 3", loaded.feature_count() >= 3);
    result.eq("来源", loaded.source, "inline".to_owned());
    result.check("无上限丢弃", loaded.capped == 0);
    result.finish()
}

fn export(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    document.add_point(layer, 116.0, 39.0, 8.0);
    document.add_line(layer, vec![[116.0, 39.0], [116.1, 39.1]]);
    document.add_area(
        layer,
        vec![[116.0, 39.0], [116.1, 39.0], [116.1, 39.1], [116.0, 39.0]],
    );
    let json = document_geojson(&document).expect("export");
    result.check(
        "GeoJSON FeatureCollection",
        json.contains("FeatureCollection"),
    );
    result.check("包含 Point", json.contains("\"Point\""));
    result.check("包含 LineString", json.contains("LineString"));
    result.check("包含 Polygon", json.contains("Polygon"));
    result.finish()
}
