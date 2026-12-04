//! GeoJSON export for the authored plot document.

use geojson::{Feature, FeatureCollection, Geometry, Value};
use serde_json::{Map, json};

use crate::scene::plot::{Element, PlotDocument, PlotElement};

fn close_ring(mut ring: Vec<[f64; 2]>) -> Vec<Vec<f64>> {
    if let Some(first) = ring.first().copied()
        && ring.last().copied() != Some(first)
    {
        ring.push(first);
    }
    ring.into_iter().map(|[lon, lat]| vec![lon, lat]).collect()
}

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

/// Serialize every authored element as a GeoJSON FeatureCollection.
pub fn document_geojson(document: &PlotDocument) -> Result<String, String> {
    let mut features = Vec::new();
    for element in document.elements() {
        let geometry = match element {
            PlotElement::Point(point) => {
                Some(Geometry::new(Value::Point(vec![point.lon, point.lat])))
            }
            PlotElement::Line(line) => {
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
            PlotElement::Arc(arc) => Some(Geometry::new(Value::LineString(
                arc.path()
                    .into_iter()
                    .map(|[lon, lat]| vec![lon, lat])
                    .collect(),
            ))),
            PlotElement::SearchArea(area) => {
                Some(Geometry::new(Value::Polygon(vec![close_ring(area.ring())])))
            }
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
            PlotElement::Icon(icon) => Some(Geometry::new(Value::Point(vec![icon.lon, icon.lat]))),
            PlotElement::Label(label) => {
                Some(Geometry::new(Value::Point(vec![label.lon, label.lat])))
            }
        };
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
    serde_json::to_string_pretty(&collection).map_err(|error| format!("GeoJSON encode: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::plot::{DemoShapes, PlotDocument};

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
        assert_eq!(features.len(), 3);
        assert_eq!(features[0]["properties"]["business_id"], "p1");
        assert_eq!(features[2]["properties"]["business_id"], "s1");
        assert_eq!(features[2]["geometry"]["type"], "Polygon");
    }
}
