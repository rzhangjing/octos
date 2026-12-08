//! Preview scenes for the desktop "show on EW GIS" action.
//!
//! The test cases keep their own isolated documents. This module builds a
//! visual counterpart from the same page form so every test run can append a
//! scene to the integrated EW GIS viewer without deleting earlier runs.

use crate::{
    fixtures::{
        apply_common, apply_fill_style, dash_style, document, fill_style, layer, point_shape,
        positions,
    },
    harness::{Category, Settings},
};
use ew_gis::scene::plot::{
    ArrowHead, CurveKind, DashStyle, LabelSpec, LineArrow, PlotElement, SearchAreaKind,
};
use ew_gis_icons::DEFAULT_ICON_ASSET_ID;

/// Build one preview element set for a page/run.
pub fn preview_elements(category: Category, settings: &Settings) -> Vec<PlotElement> {
    let mut document = document();
    let layer = layer(&document);
    let lon = settings.f64("lon", 116.0);
    let lat = settings.f64("lat", 39.0);
    let vertices = settings.vertices.max(2);
    let length = settings.f64("length_m", 50_000.0);
    let bearing = settings.f64("bearing_deg", 30.0).to_radians();
    let positions = positions(settings, lon, lat);
    for [lon, lat] in &positions {
        let id = match category {
            Category::Point => {
                let id = document.add_point(layer, *lon, *lat, settings.f32("size_px", 8.0));
                if let Some(PlotElement::Point(point)) = document.element_mut(id) {
                    point.set_shape(point_shape(settings.usize("shape", 0)));
                }
                id
            }
            Category::Line => {
                let arrow = match settings
                    .values
                    .get("arrow")
                    .map(String::as_str)
                    .unwrap_or("end")
                {
                    "none" => LineArrow::None,
                    "start" => LineArrow::Start,
                    "both" => LineArrow::Both,
                    _ => LineArrow::End,
                };
                let points = (0..vertices)
                    .map(|index| {
                        let distance = length * index as f64 / (vertices - 1) as f64;
                        [
                            lon + bearing.sin() * distance / 111_320.0,
                            lat + bearing.cos() * distance / 111_320.0,
                        ]
                    })
                    .collect();
                let id = document.add_line(layer, points);
                if let Some(PlotElement::Line(line)) = document.element_mut(id) {
                    line.set_arrows(arrow, settings.f64("arrow_size_m", 8_000.0));
                    line.set_arrow_head_width_m(settings.f64("arrow_width_m", 0.0));
                    line.set_dash(dash_style(settings, DashStyle::Solid));
                }
                id
            }
            Category::Area => {
                let radius = settings.f64("radius_m", 30_000.0) / 111_320.0;
                let rotation = settings.f64("rotation_deg", 0.0).to_radians();
                let ring = (0..vertices.max(3))
                    .map(|vertex| {
                        let angle = rotation
                            + std::f64::consts::TAU * vertex as f64 / vertices.max(3) as f64;
                        [lon + angle.cos() * radius, lat + angle.sin() * radius]
                    })
                    .collect();
                let id = document.add_area(layer, ring);
                if let Some(PlotElement::Area(area)) = document.element_mut(id) {
                    area.set_dash(dash_style(settings, DashStyle::Solid));
                }
                id
            }
            Category::Rectangle => {
                let id = document.add_rectangle(
                    layer,
                    *lon,
                    *lat,
                    settings.f64("width_m", 50_000.0),
                    settings.f64("height_m", 30_000.0),
                );
                if let Some(PlotElement::Rectangle(rectangle)) = document.element_mut(id) {
                    rectangle.set_rotation_deg(settings.f64("rotation_deg", 15.0));
                    rectangle.set_dash(dash_style(settings, DashStyle::Solid));
                }
                id
            }
            Category::Ellipse => {
                let id = document.add_ellipse(
                    layer,
                    *lon,
                    *lat,
                    settings.f64("semi_major_m", 40_000.0),
                    settings.f64("semi_minor_m", 20_000.0),
                );
                if let Some(PlotElement::Ellipse(ellipse)) = document.element_mut(id) {
                    ellipse.set_rotation_deg(settings.f64("rotation_deg", 20.0));
                    ellipse.set_dash(dash_style(settings, DashStyle::Solid));
                }
                id
            }
            Category::Arrow => {
                let head = match settings
                    .values
                    .get("head")
                    .map(String::as_str)
                    .unwrap_or("end")
                {
                    "both" => ArrowHead::Both,
                    "dovetail" => ArrowHead::Dovetail,
                    "dovetail_both" => ArrowHead::DovetailBoth,
                    _ => ArrowHead::End,
                };
                let points: Vec<[f64; 2]> = (0..vertices)
                    .map(|index| {
                        let distance = length * index as f64 / (vertices - 1) as f64;
                        [
                            lon + bearing.sin() * distance / 111_320.0,
                            lat + bearing.cos() * distance / 111_320.0,
                        ]
                    })
                    .collect();
                let id = document.add_arrow_with_head(
                    layer,
                    points,
                    settings.f64("width_m", 20_000.0),
                    head,
                );
                if let Some(PlotElement::Arrow(arrow)) = document.element_mut(id) {
                    arrow.set_tail_width_m(settings.f64("tail_width_m", 0.0));
                    arrow.set_head_size_m(
                        settings.f64("head_width_m", 0.0),
                        settings.f64("head_length_m", 0.0),
                    );
                    arrow.set_vertex_heads(settings.flag("vertex_heads", false));
                }
                id
            }
            Category::Arc => document.add_arc(
                layer,
                *lon,
                *lat,
                settings.f64("radius_m", 80_000.0),
                settings.f64("start_deg", 0.0),
                settings.f64("end_deg", 180.0),
            ),
            Category::Curve => {
                let kind = match settings
                    .values
                    .get("kind")
                    .map(String::as_str)
                    .unwrap_or("cardinal")
                {
                    "bezier" => CurveKind::Bezier,
                    "closed" => CurveKind::Closed,
                    _ => CurveKind::Cardinal,
                };
                let arrow = match settings
                    .values
                    .get("arrow")
                    .map(String::as_str)
                    .unwrap_or("none")
                {
                    "start" => LineArrow::Start,
                    "end" => LineArrow::End,
                    "both" => LineArrow::Both,
                    _ => LineArrow::None,
                };
                let points: Vec<[f64; 2]> = (0..vertices)
                    .map(|index| {
                        let distance = length * index as f64 / (vertices - 1) as f64;
                        [
                            lon + bearing.sin() * distance / 111_320.0,
                            lat + bearing.cos() * distance / 111_320.0,
                        ]
                    })
                    .collect();
                let id = document.add_curve(layer, points, kind);
                if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
                    curve.set_arrows(arrow, settings.f64("arrow_size_m", 8_000.0));
                    curve.set_arrow_head_width_m(settings.f64("arrow_width_m", 0.0));
                }
                id
            }
            Category::Sector => document.add_sector(
                layer,
                *lon,
                *lat,
                settings.f64("radius_m", 100_000.0),
                settings.f64("start_deg", 0.0),
                settings.f64("end_deg", 90.0),
            ),
            Category::SearchArea => {
                let r = settings.f64("radius_m", 30_000.0) / 111_320.0;
                let kind = match settings
                    .values
                    .get("kind")
                    .map(String::as_str)
                    .unwrap_or("sector")
                {
                    "polygon" => SearchAreaKind::polygon(
                        (0..vertices.max(3))
                            .map(|index| {
                                let angle =
                                    std::f64::consts::TAU * index as f64 / vertices.max(3) as f64;
                                [lon + angle.cos() * r, lat + angle.sin() * r]
                            })
                            .collect(),
                    ),
                    "parallel" => SearchAreaKind::parallel(
                        vec![[*lon, *lat], [lon + r * 2.0, lat + r]],
                        settings.f64("width_m", 20_000.0),
                    ),
                    "cluster" => SearchAreaKind::cluster(*lon, *lat, r),
                    _ => SearchAreaKind::sector(
                        *lon,
                        *lat,
                        r,
                        settings.f64("start_deg", 30.0),
                        settings.f64("end_deg", 150.0),
                    ),
                };
                document.add_search_area(layer, kind)
            }
            Category::Label => {
                let mut spec = LabelSpec::simple(
                    settings
                        .values
                        .get("text")
                        .cloned()
                        .unwrap_or_else(|| "EW GIS Test".to_owned()),
                );
                spec.font_px = Some(settings.f32("font_px", 14.0));
                spec.max_width_px = Some(settings.f32("max_width_px", 160.0));
                spec.rotation_deg = settings.f32("rotation_deg", 0.0);
                spec.inline = settings.flag("inline", false);
                let id = document.add_label(layer, *lon, *lat, spec);
                if let Some(PlotElement::Label(label)) = document.element_mut(id) {
                    label.set_max_lines(settings.usize("max_lines", 2));
                    if settings.flag("outline_enabled", true) {
                        label.set_text_outline(
                            settings.rgba("outline_rgba", [0.0, 0.0, 0.0, 1.0]),
                            settings.f32("outline_px", 2.0),
                        );
                    }
                }
                id
            }
            Category::Icon => {
                let id = document.add_icon(
                    layer,
                    *lon,
                    *lat,
                    settings.f32("size_px", 64.0),
                    DEFAULT_ICON_ASSET_ID,
                );
                if let Some(PlotElement::Icon(icon)) = document.element_mut(id) {
                    icon.set_rotation_deg(settings.f32("rotation_deg", 0.0));
                    if settings.flag("use_tint", false) {
                        icon.set_tint(Some(settings.rgba("tint_rgba", [1.0, 1.0, 1.0, 1.0])));
                    }
                }
                id
            }
            _ => continue,
        };
        apply_fill_style(&mut document, id, fill_style(settings));
        apply_common(&mut document, id, settings);
    }
    document.elements().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_gis::scene::plot::Element;

    #[test]
    fn icon_preview_uses_the_bundled_default_icon() {
        let settings = Settings {
            count: 1,
            ..Settings::default()
        };
        let elements = preview_elements(Category::Icon, &settings);
        assert_eq!(elements.len(), 1);
        match &elements[0] {
            ew_gis::scene::plot::PlotElement::Icon(icon) => {
                assert_eq!(icon.asset, Some(DEFAULT_ICON_ASSET_ID));
                assert_eq!(icon.size_px, 64.0);
            }
            _ => panic!("expected icon element"),
        }
    }
    #[test]
    #[ignore = "requires a GPU; verifies the test-lab preview path"]
    fn icon_preview_renders_the_default_sphere_in_a_viewer() {
        let settings = Settings {
            count: 1,
            ..Settings::default()
        };
        let mut elements = preview_elements(Category::Icon, &settings);
        let Ok(mut viewer) = ew_gis::viewer::Viewer::new(ew_gis::viewer::ViewerOptions {
            width: 320,
            height: 200,
            demo: false,
            ..ew_gis::viewer::ViewerOptions::default()
        }) else {
            return;
        };
        let layer = viewer.document().layers().default_layer();
        for element in &mut elements {
            element.set_layer(layer);
        }
        viewer.document_mut().add_elements(elements);
        viewer.document_mut().touch();
        let frame = viewer.render_rgba().expect("icon preview frame");
        assert!(!frame.bytes.is_empty());
        assert_eq!(viewer.plot_icon_instance_count(), 1);
    }
}
