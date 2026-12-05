//! Tile URL and procedural tile APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::{
    math::geo::TileId,
    tiles::{
        procedural::{generate_tile, generate_world_map},
        provider::{DEFAULT_XYZ_URL, arcgis_url, tms_url, tms_y, wms_bbox, wms_url, xyz_url},
    },
};

/// Tile cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "tiles.urls",
            category: Category::Tiles,
            name: "XYZ/TMS/ArcGIS/WMS URL",
            apis: &[
                "xyz_url",
                "tms_y",
                "tms_url",
                "arcgis_url",
                "wms_bbox",
                "wms_url",
                "DEFAULT_XYZ_URL",
            ],
            run: urls,
        },
        Case {
            id: "tiles.procedural",
            category: Category::Tiles,
            name: "程序化世界与单瓦片",
            apis: &["generate_world_map", "generate_tile"],
            run: procedural,
        },
    ]
}

fn urls(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let id = TileId::new(4, 8, 6);
    let xyz = xyz_url(DEFAULT_XYZ_URL, id);
    result.check("XYZ 替换 z", xyz.contains("/4/"));
    result.eq("TMS y 翻转", tms_y(4, 6), 15 - 6);
    result.check("TMS URL", tms_url(DEFAULT_XYZ_URL, id).contains("/4/"));
    result.check(
        "ArcGIS URL",
        arcgis_url("https://example.test/arcgis", id).contains("/tile/"),
    );
    let bbox = wms_bbox(id);
    result.check("WMS bbox 有效", bbox[0] < bbox[2] && bbox[1] < bbox[3]);
    let wms = wms_url(
        "https://example.test/wms",
        "layer",
        "style",
        "image/png",
        "1.3.0",
        "EPSG:3857",
        id,
    );
    result.check("WMS URL", wms.contains("SERVICE=WMS"));
    result.finish()
}

fn procedural(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let world = generate_world_map(64);
    result.eq("世界图字节数", world.len(), 64 * 64 * 4);
    let tile = generate_tile(TileId::new(2, 1, 1), 64);
    result.eq("瓦片字节数", tile.len(), 64 * 64 * 4);
    result.check("世界图像素非全零", world.iter().any(|value| *value != 0));
    result.finish()
}
