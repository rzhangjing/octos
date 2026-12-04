//! 生成 README 截图使用的小型验收数据。
//!
//! 运行方式：
//!
//! ```powershell
//! cargo run -p ew_gis --example vector_fixtures
//! ```
//!
//! 输出：
//!
//! * `target/ew_gis_east_asia.geojson`：3 个点、1 条线、1 个面；
//! * `target/ew_gis_east_asia_points.shp`（含 `.shx`/`.prj`）：与 GeoJSON 相同的 3 个点；
//! * `target/ew_gis_east_asia_lines.shp`（含 `.shx`/`.prj`）：1 条折线；
//! * `target/ew_gis_east_asia_polygons.shp`（含 `.shx`/`.prj`）：1 个面。
//!
//! 这样 GeoJSON 与 Shapefile 两条导入链路可以针对同一批坐标做对照测试。

use std::error::Error;
use std::path::Path;

/// 三个城市点：(经度, 纬度)，顺序为北京、上海、广州。
const POINTS: [(f64, f64); 3] = [
    (116.4074, 39.9042),
    (121.4737, 31.2304),
    (113.2644, 23.1291),
];

/// 一条用于验证折线导入的示例线：(经度, 纬度)。
const LINE: [(f64, f64); 4] = [
    (110.0, 30.0),
    (114.0, 32.0),
    (118.0, 33.5),
    (121.0, 31.0),
];

/// 一个用于验证面导入的示例多边形外环：(经度, 纬度)。
///
/// 首尾不重复；写入 Shapefile 时由 `PolygonRing::Outer` 负责闭合。
const POLYGON: [(f64, f64); 5] = [
    (117.0, 22.0),
    (120.5, 22.0),
    (121.5, 25.0),
    (119.0, 26.5),
    (117.0, 24.0),
];

/// 验收用 GeoJSON 文本。
///
/// 这里直接内嵌文本而不是由上面的常量序列化，目的是让 fixture 文件内容
/// 完全稳定，便于 README 截图和导入测试做字节级对照。
const GEOJSON: &str = r#"{
  "type": "FeatureCollection",
  "features": [
    {"type":"Feature","properties":{"name":"Beijing"},"geometry":{"type":"Point","coordinates":[116.4074,39.9042]}},
    {"type":"Feature","properties":{"name":"Shanghai"},"geometry":{"type":"Point","coordinates":[121.4737,31.2304]}},
    {"type":"Feature","properties":{"name":"Guangzhou"},"geometry":{"type":"Point","coordinates":[113.2644,23.1291]}},
    {"type":"Feature","properties":{"name":"coast line"},"geometry":{"type":"LineString","coordinates":[[110.0,30.0],[114.0,32.0],[118.0,33.5],[121.0,31.0]]}},
    {"type":"Feature","properties":{"name":"strait area"},"geometry":{"type":"Polygon","coordinates":[[[117.0,22.0],[120.5,22.0],[121.5,25.0],[119.0,26.5],[117.0,24.0],[117.0,22.0]]]}}
  ]
}
"#;

/// 最小 WGS84 `.prj` 文本，避免导入 Shapefile 时触发“缺少 .prj”警告。
const PRJ: &str = "GEOGCS[\"GCS_WGS_1984\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]";

/// 生成全部 fixture 文件；返回 I/O 或 Shapefile 写入错误。
fn main() -> Result<(), Box<dyn Error>> {
    // 所有输出都落在 workspace 的 target 目录，避免污染源码树。
    // 目录已存在时 create_dir_all 不会失败，可重复运行。
    let target = Path::new("target");
    std::fs::create_dir_all(target)?;

    // GeoJSON：一次写入完整文本。
    // 文本常量保持稳定，导入测试可据此做字节级快照。
    let geojson = target.join("ew_gis_east_asia.geojson");
    std::fs::write(&geojson, GEOJSON)?;
    println!("wrote {}", geojson.display());

    // 点 Shapefile：writer 离开作用域时会刷新 .shp/.shx 头部。
    // .prj 必须在 writer 关闭后写入，否则部分平台会观察到半成品文件。
    let shp = target.join("ew_gis_east_asia_points.shp");
    {
        // 显式作用域保证 writer 在写 .prj 之前完成 flush。
        let mut writer = shapefile::ShapeWriter::from_path(&shp)?;
        for (lon, lat) in POINTS {
            writer.write_shape(&shapefile::Point::new(lon, lat))?;
        }
    }
    std::fs::write(shp.with_extension("prj"), PRJ)?;
    println!("wrote {}", shp.display());

    // 线 Shapefile：把坐标序列转成一个 Polyline part。
    let lines_path = target.join("ew_gis_east_asia_lines.shp");
    {
        let mut writer = shapefile::ShapeWriter::from_path(&lines_path)?;
        let part = LINE
            .iter()
            .map(|(lon, lat)| shapefile::Point::new(*lon, *lat))
            .collect();
        writer.write_shape(&shapefile::Polyline::with_parts(vec![part]))?;
    }
    std::fs::write(lines_path.with_extension("prj"), PRJ)?;
    println!("wrote {}", lines_path.display());

    // 面 Shapefile：POLYGON 只表示外环，由 PolygonRing::Outer 包裹。
    let polygon_path = target.join("ew_gis_east_asia_polygons.shp");
    {
        let mut writer = shapefile::ShapeWriter::from_path(&polygon_path)?;
        let ring = POLYGON
            .iter()
            .map(|(lon, lat)| shapefile::Point::new(*lon, *lat))
            .collect();
        writer.write_shape(&shapefile::Polygon::new(shapefile::PolygonRing::Outer(
            ring,
        )))?;
    }
    std::fs::write(polygon_path.with_extension("prj"), PRJ)?;
    println!("wrote {}", polygon_path.display());
    Ok(())
}
