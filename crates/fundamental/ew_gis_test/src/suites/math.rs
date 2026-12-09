//! Pure math, coordinate and tile-address APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::math::geo::{TileId, lonlat_to_tile, tile_bounds};

/// Math cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "math.tiles",
        category: Category::Math,
        name: "瓦片地址、边界、相机缩放",
        apis: &[
            "lonlat_to_tile",
            "TileId::new",
            "TileId::parent",
            "tile_bounds",
        ],
        run: tiles,
    }]
}

fn tiles(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let (x, y) = lonlat_to_tile(116.0, 39.0, 6);
    let id = TileId::new(6, x, y);
    result.eq("瓦片 z", id.z, 6);
    let parent = id.parent().expect("parent");
    result.eq("父瓦片 z", parent.z, 5);
    let bounds = tile_bounds(id);
    result.check("经度范围", bounds.lon_min < bounds.lon_max);
    result.check("纬度范围", bounds.lat_min < bounds.lat_max);
    result.finish()
}
