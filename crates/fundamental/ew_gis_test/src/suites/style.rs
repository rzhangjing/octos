//! Style API matrix.

use crate::{
    fixtures::{apply_common, apply_fill_style, document, geometry, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{DashStyle, Element, FillStyle};

/// Style cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "style.fill",
            category: Category::Style,
            name: "FillStyle 全矩阵",
            apis: &[
                "FillStyle::{Solid,Hatch,CrossHatch,Dots,LinearGradient,Checker}",
                "RectangleElement::set_fill_style",
                "PlotGeometry::from_document",
            ],
            run: fill,
        },
        Case {
            id: "style.dash",
            category: Category::Style,
            name: "DashStyle 与 CommonStyle",
            apis: &[
                "DashStyle::{Solid,Dashed,Dotted}",
                "LineElement::set_dash",
                "Element::set_style",
                "Element::set_fill",
                "Element::set_stroke",
                "Element::set_stroke_px",
            ],
            run: dash,
        },
    ]
}

fn fill(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let styles = [
        FillStyle::Solid,
        FillStyle::Hatch {
            spacing_px: 8.0,
            thickness_px: 2.0,
            angle_deg: 45.0,
        },
        FillStyle::CrossHatch {
            spacing_px: 10.0,
            thickness_px: 1.5,
            angle_deg: 30.0,
        },
        FillStyle::Dots {
            spacing_px: 12.0,
            radius_px: 2.0,
        },
        FillStyle::LinearGradient {
            start: [1.0, 0.0, 0.0, 1.0],
            end: [0.0, 0.6, 1.0, 1.0],
            angle_deg: settings.f32("gradient_angle", 20.0),
        },
        FillStyle::Checker { cell_px: 10.0 },
    ];
    for (index, style) in styles.into_iter().enumerate() {
        let id = document.add_rectangle(
            layer,
            116.0 + index as f64 * 0.01,
            39.0,
            settings.f64("width_m", 30_000.0),
            settings.f64("height_m", 20_000.0),
        );
        apply_fill_style(&mut document, id, style);
        apply_common(&mut document, id, settings);
    }
    result.eq("样式元素数量", document.elements().len(), styles.len());
    result.check("填充几何非空", !geometry(&document).fill.is_empty());
    result.finish()
}

fn dash(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let line = document.add_line(layer, vec![[116.0, 39.0], [116.1, 39.1]]);
    if let Some(ew_gis::scene::plot::PlotElement::Line(line)) = document.element_mut(line) {
        line.set_dash(DashStyle::Dashed {
            dash_m: settings.f32("dash_m", 400.0),
            gap_m: settings.f32("gap_m", 200.0),
        });
        line.set_dash(DashStyle::Dotted {
            dash_m: 300.0,
            gap_m: 100.0,
        });
        line.set_dash(DashStyle::Solid);
    }
    apply_common(&mut document, line, settings);
    if let Some(element) = document.element_mut(line) {
        element.set_fill(settings.rgba("fill_rgba", [1.0, 0.2, 0.1, 1.0]));
        element.set_stroke(settings.rgba("stroke_rgba", [1.0, 1.0, 1.0, 1.0]));
        element.set_stroke_px(settings.f32("stroke_px", 2.0));
    }
    result.check("虚线元素存在", document.element(line).is_some());
    result.check("线几何非空", !geometry(&document).lines.is_empty());
    result.finish()
}
