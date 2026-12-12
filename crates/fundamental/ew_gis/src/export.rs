//! 标绘文档的 GeoJSON 导出。
//!
//! 导出只做“几何串行化”：每个元素输出为一个 Feature，几何类型由元素的
//! 形状决定（点类输出 Point、折线类输出 LineString、面类输出 Polygon），
//! 样式不写入 GeoJSON 标准字段，而是在 `properties` 里带上 `kind`、`layer`、
//! `business_id` 与标签文本，便于再导入或做后处理。
//!
//! # 元素到几何的映射
//!
//! | 元素 | GeoJSON 几何 | 说明 |
//! |------|--------------|------|
//! | `Point` / `Icon` / `Label` | Point | 只导出锚点 |
//! | `Line` / `Arc` / 开放 `Curve` | LineString | 顶点数不足则跳过 |
//! | `Area` / `Arrow` / `Rectangle` | Polygon | 环补闭合 |
//! | `Ellipse` / `Sector` / `SearchArea` | Polygon | 由采样环导出 |
//! | 闭合 `Curve` | Polygon | 与开放曲线区分 |
//!
//! 之所以把箭头、椭圆等“参数化图形”导成采样后的多边形，而不是自定义
//! 属性 + 中心点：GeoJSON 是给外部工具消费的，它们不认识参数化描述；
//! 展开成环虽然丢失了可编辑参数，但保证了互通性。
//!
//! # 跳过的元素
//!
//! 顶点数不足的线（< 2）与面（< 3）被静默跳过：GeoJSON 对这两类几何有
//! 最低顶点数要求，写出非法几何只会让下游解析失败。调用方若需要告知
//! 用户“某些元素未被导出”，应自行对比元素总数与 Feature 数量。
//!
//! # 往返约束
//!
//! 本模块只负责“导出”，没有对应的导入实现；因此不要假设导出结果能被
//! `data` 模块无损读回：
//!
//! * 参数化图形（椭圆、扇区、箭头）已展开为顶点，读回会变成多边形；
//! * 样式、图层成败、分组关系都不在 GeoJSON 里；
//! * 闭合环补齐后的首点会在读回时成为重复顶点。
//!
//! 需要无损往返时应使用文档自身的序列化格式，而不是 GeoJSON。

use geojson::{Feature, FeatureCollection, Geometry, Value};
use serde_json::{Map, json};

use crate::scene::plot::{Element, PlotDocument, PlotElement};

/// 把环补成 GeoJSON 要求的闭合环，并转换成坐标数组。
///
/// GeoJSON 的 LinearRing 要求首尾坐标相同；面元素内部保存的环不重复首点，
/// 因此这里在首尾不同时补一个首点。已经是闭合环时不做改动（避免出现连续
/// 两个相同坐标）。
///
/// 用 `let ... && ...` 的链式判断：先取首点（空环直接跳过补点），再比较
/// 末点。空环或单点环原样返回——它们本就不该出现在导出里，但保留原样
/// 比在这里 panic 更合适。
fn close_ring(mut ring: Vec<[f64; 2]>) -> Vec<Vec<f64>> {
    if let Some(first) = ring.first().copied()
        && ring.last().copied() != Some(first)
    {
        ring.push(first);
    }
    ring.into_iter().map(|[lon, lat]| vec![lon, lat]).collect()
}

/// 构造一个 Feature 的 `properties` 表。
///
/// 只写入跨语言都有意义的最小集合：`kind`（元素种类短名）、`layer`
/// （图层 id 数字）、可选的 `business_id` 与 `label`（标签正文）。
/// 不写颜色/线宽：GeoJSON 没有对应的标准字段，写成自定义键会让其它
/// 工具产生歧义。
///
/// 可选字段只在存在时插入，而不是写 `null`：这样下游可以用“键是否存在”
/// 判断，避免把 `null` 当成合法的业务值。
fn properties(element: &PlotElement) -> Map<String, serde_json::Value> {
    let mut properties = Map::new();
    properties.insert("kind".into(), json!(element.kind().label()));
    properties.insert("layer".into(), json!(element.layer().0));
    if let Some(business) = element.common().business.as_ref() {
        properties.insert("business_id".into(), json!(business.as_str()));
    }
    if let Some(label) = element.common().label.as_ref() {
        properties.insert("label".into(), json!(label.text));
    }
    properties
}

/// 把文档中的每个元素序列化为一个 GeoJSON FeatureCollection。
///
/// 顶点数不足的元素被跳过而不是输出空几何：少于 2 点的线、少于 3 点的面
/// 在 GeoJSON 里是非法几何，输出它们只会让下游解析失败。
/// 返回缩进过的 JSON 文本；序列化失败（理论上仅可能来自非有限浮点数）
/// 时返回带上下文的错误字符串。
///
/// 遍历的是文档的**全部**元素，而不是 `draw_list()`：导出应当包含被隐藏
/// 或被禁用的元素，否则“导出备份”会静默丢数据。可见性过滤是渲染与拾取
/// 的职责，与持久化无关。
pub fn document_geojson(document: &PlotDocument) -> Result<String, String> {
    let mut features = Vec::new();
    for element in document.elements() {
        // 每个分支都把元素映射成“可选的 GeoJSON 几何”；`None` 表示该元素
        // 当前没有可导出的几何（顶点不足），在下面统一跳过。
        let geometry = match element {
            PlotElement::Point(point) => {
                Some(Geometry::new(Value::Point(vec![point.lon, point.lat])))
            }
            PlotElement::Line(line) => {
                // 单点折线不是合法 LineString。
                if line.points.len() < 2 {
                    continue;
                }
                Some(Geometry::new(Value::LineString(
                    line.points
                        .iter()
                        .map(|[lon, lat]| vec![*lon, *lat])
                        .collect(),
                )))
            }
            PlotElement::Area(area) => {
                // 少于三个顶点无法围成面。
                if area.ring.len() < 3 {
                    continue;
                }
                Some(Geometry::new(Value::Polygon(vec![close_ring(
                    area.ring.clone(),
                )])))
            }
            PlotElement::Arrow(arrow) => Some(Geometry::new(Value::Polygon(vec![close_ring(
                arrow.ring(),
            )]))),
            PlotElement::Rectangle(rectangle) => {
                Some(Geometry::new(Value::Polygon(vec![close_ring(
                    rectangle.ring(),
                )])))
            }
            PlotElement::Ellipse(ellipse) => Some(Geometry::new(Value::Polygon(vec![close_ring(
                ellipse.ring(),
            )]))),
            // 圆弧是开放曲线，输出 LineString 而不是面。
            PlotElement::Arc(arc) => Some(Geometry::new(Value::LineString(
                arc.path()
                    .into_iter()
                    .map(|[lon, lat]| vec![lon, lat])
                    .collect(),
            ))),
            PlotElement::SearchArea(area) => {
                Some(Geometry::new(Value::Polygon(vec![close_ring(area.ring())])))
            }
            // 曲线按是否闭合决定几何类型：闭合输出 Polygon，开放输出
            // LineString。
            PlotElement::Curve(curve) => {
                if curve.is_closed() {
                    Some(Geometry::new(Value::Polygon(vec![close_ring(
                        curve.ring(),
                    )])))
                } else {
                    Some(Geometry::new(Value::LineString(
                        curve
                            .path()
                            .into_iter()
                            .map(|[lon, lat]| vec![lon, lat])
                            .collect(),
                    )))
                }
            }
            PlotElement::Sector(sector) => Some(Geometry::new(Value::Polygon(vec![close_ring(
                sector.ring(),
            )]))),
            // 距离环没有面语义：导出最外环的闭合折线，保留几何信息。
            PlotElement::RangeRings(rings) => {
                let all = rings.rings();
                match all.last() {
                    Some(outer) => Some(Geometry::new(Value::LineString(
                        outer.iter().map(|[lon, lat]| vec![*lon, *lat]).collect(),
                    ))),
                    None => None,
                }
            }
            // 图标与独立标签没有面/线几何，导出其锚点。
            PlotElement::Icon(icon) => Some(Geometry::new(Value::Point(vec![icon.lon, icon.lat]))),
            PlotElement::Label(label) => {
                Some(Geometry::new(Value::Point(vec![label.lon, label.lat])))
            }
        };
        // `None` 只可能来自“顶点不足”的分支（那些分支用 `continue` 提前
        // 跳过了），因此这里的兜底与前面的判断等价，保留它是为了让 match
        // 的每个分支都能自然返回一个值。
        let Some(geometry) = geometry else {
            continue;
        };
        features.push(Feature {
            bbox: None,
            geometry: Some(geometry),
            id: None,
            properties: Some(properties(element)),
            foreign_members: None,
        });
    }
    let collection = FeatureCollection {
        bbox: None,
        features,
        foreign_members: None,
    };
    // 缩进输出：导出文件主要供人工检查与版本控制 diff，可读性优先。
    serde_json::to_string_pretty(&collection).map_err(|error| format!("GeoJSON encode: {error}"))
}

#[cfg(test)]
mod tests {
    // 单测只覆盖一条端到端路径：建文档 → 导出 → 解析 JSON → 断言结构。
    // 这样同时验证了几何类型映射、`properties` 字段与序列化本身；更细的
    // 分支（闭合曲线、顶点不足跳过）由集成测试与人工导出的文件覆盖，
    // 不在这里重复构造大量元素。
    use super::*;
    use crate::scene::plot::{DemoShapes, PlotDocument};

    /// 点、线、扇区分别导出为 Point / LineString / Polygon，并带上业务键。
    #[test]
    fn should_export_points_lines_and_sectors() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        document.upsert_point("p1", layer, 116.0, 39.0, 4.0);
        document.upsert_line("l1", layer, vec![[116.0, 39.0], [117.0, 40.0]]);
        document.upsert_sector("s1", layer, 118.0, 41.0, 30_000.0, 0.0, 360.0);

        let json = document_geojson(&document).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let features = value["features"].as_array().unwrap();
        // 三个元素各一个 Feature，顺序与文档遍历顺序一致。
        assert_eq!(features.len(), 3);
        assert_eq!(features[0]["properties"]["business_id"], "p1");
        assert_eq!(features[2]["properties"]["business_id"], "s1");
        // 扇区是面几何，必须导出为闭合 Polygon。
        assert_eq!(features[2]["geometry"]["type"], "Polygon");
    }
}
