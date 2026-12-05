//! Pure math, coordinate and tile-address APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::math::{
    camera::PlaneCamera,
    geo::{
        EARTH_RADIUS, Ellipsoid, TileId, area_m2, bearing_deg, distance_m, lonlat_to_plane,
        lonlat_to_tile, plane_to_lonlat, tile_bounds,
    },
};

/// Math cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "math.plane",
            category: Category::Math,
            name: "经纬度与平面互转",
            apis: &[
                "lonlat_to_plane",
                "plane_to_lonlat",
                "distance_m",
                "bearing_deg",
                "area_m2",
            ],
            run: plane,
        },
        Case {
            id: "math.tiles",
            category: Category::Math,
            name: "瓦片地址、边界、相机缩放",
            apis: &[
                "lonlat_to_tile",
                "TileId::new",
                "TileId::parent",
                "tile_bounds",
                "PlaneCamera::zoom_wheel",
                "PlaneCamera::meters_per_pixel",
            ],
            run: tiles,
        },
    ]
}

fn plane(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let lon = settings.f64("lon", 116.0);
    let lat = settings.f64("lat", 39.0);
    let xy = lonlat_to_plane(lon, lat);
    let (back_lon, back_lat) = plane_to_lonlat(xy[0], xy[1]);
    result.close("平面往返经度", back_lon, lon, 1e-6);
    result.close("平面往返纬度", back_lat, lat, 1e-6);
    let d = distance_m([lon, lat], [lon + 0.01, lat]);
    result.check("距离为正", d > 0.0);
    let b = bearing_deg([lon, lat], [lon + 0.01, lat]);
    result.check("方位角有限", b.is_finite());
    let area = area_m2(&[
        [lon, lat],
        [lon + 0.01, lat],
        [lon + 0.01, lat + 0.01],
        [lon, lat + 0.01],
    ]);
    result.check("面积为正", area > 0.0);
    let _ = Ellipsoid::WGS84;
    let _ = EARTH_RADIUS;
    result.finish()
}

fn tiles(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let (x, y) = lonlat_to_tile(116.0, 39.0, 6);
    let id = TileId::new(6, x, y);
    result.eq("瓦片 z", id.z, 6);
    let parent = id.parent().expect("parent");
    result.eq("父瓦片 z", parent.z, 5);
    let bounds = tile_bounds(id);
    result.check("经度范围", bounds.lon_min < bounds.lon_max);
    result.check("纬度范围", bounds.lat_min < bounds.lat_max);
    let mut camera = PlaneCamera::default();
    let before = camera.height;
    camera.zoom_wheel(settings.f32("wheel", 2.0));
    result.check("缩放改变高度", camera.height != before);
    result.check("米/像素为正", camera.meters_per_pixel(600.0) > 0.0);
    result.finish()
}
