//! Line element APIs.

use crate::{
    fixtures::{apply_common, dash_style, document, geometry, layer, positions},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, Element, LineArrow, PlotElement};

/// Line cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "line.geometry",
            category: Category::Line,
            name: "折线、宽度、箭头、虚线",
            apis: &[
                "PlotDocument::add_line",
                "LineElement::set_points",
                "LineElement::set_arrows",
                "LineElement::set_arrow_head_width_m",
                "LineElement::set_dash",
            ],
            run: geometry_case,
        },
        Case {
            id: "line.style",
            category: Category::Line,
            name: "线样式与通用属性",
            apis: &[
                "LineElement::set_fill_style",
                "Element::set_style",
                "Element::set_visible",
            ],
            run: style_case,
        },
    ]
}

fn geometry_case(settings: &Settings) -> CaseResult {
    let mut run = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let vertices = settings.vertices.max(2);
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
    let length = settings.f64("length_m", 50_000.0);
    let bearing = settings.f64("bearing_deg", 30.0).to_radians();
    for [lon, lat] in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    ) {
        let points: Vec<[f64; 2]> = (0..vertices)
            .map(|index| {
                let distance = length * index as f64 / (vertices - 1) as f64;
                [
                    lon + (bearing.sin() * distance / 111_320.0),
                    lat + (bearing.cos() * distance / 111_320.0),
                ]
            })
            .collect();
        let id = document.add_line(layer, points);
        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(arrow, settings.f64("arrow_size_m", 8_000.0));
            line.set_arrow_head_width_m(settings.f64("arrow_width_m", 0.0));
            line.set_dash(dash_style(
                settings,
                DashStyle::Dashed {
                    dash_m: 400.0,
                    gap_m: 200.0,
                },
            ));
        }
        apply_common(&mut document, id, settings);
    }
    let built = geometry(&document);
    run.check("线几何非空", !built.lines.is_empty());
    if arrow != LineArrow::None {
        run.check("箭头/填充几何非空", !built.fill.is_empty());
    }
    if let Some(PlotElement::Line(line)) = document.elements().first() {
        run.eq("顶点数", line.points.len(), vertices);
        run.check("箭头枚举", line.arrows == arrow);
    }
    run.finish()
}

fn style_case(settings: &Settings) -> CaseResult {
    let mut run = Run::default();
    let mut document = document();
    let id = document.add_line(layer(&document), vec![[116.0, 39.0], [116.1, 39.1]]);
    if let Some(PlotElement::Line(line)) = document.element_mut(id) {
        line.set_dash(DashStyle::Dotted {
            dash_m: 300.0,
            gap_m: 150.0,
        });
    }
    apply_common(&mut document, id, settings);
    let line = document.element(id).expect("line");
    run.check("可见", line.is_visible());
    run.check("启用", line.is_enabled());
    run.finish()
}
