//! Label APIs.

use crate::{
    fixtures::{document, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{Element, LabelSpec, PlotElement};

/// Label cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "label.spec",
        category: Category::Label,
        name: "文本、字号、宽度、旋转、描边、行数",
        apis: &[
            "PlotDocument::add_label",
            "LabelSpec::simple",
            "LabelElement::label",
            "LabelElement::set_text_outline",
            "LabelElement::set_max_lines",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let text = settings
            .values
            .get("text")
            .cloned()
            .unwrap_or_else(|| "目标 A".to_owned());
        let mut spec = LabelSpec::simple(format!("{text} {}", index + 1));
        spec.font_px = Some(settings.f32("font_px", 14.0));
        spec.max_width_px = Some(settings.f32("max_width_px", 120.0));
        spec.rotation_deg = settings.f32("rotation_deg", 15.0);
        spec.inline = settings.flag("inline", index % 2 == 0);
        let id = document.add_label(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            spec,
        );
        if let Some(PlotElement::Label(label)) = document.element_mut(id) {
            label.set_text_outline(settings.rgba("outline_rgba", [0.0, 0.0, 0.0, 1.0]), 2.0);
            label.set_max_lines(settings.usize("max_lines", 2));
        }
    }
    result.eq("标签数量", document.elements().len(), settings.count.max(1));
    if let Some(PlotElement::Label(label)) = document.elements().first() {
        if let Some(spec) = label.label() {
            result.close("字号", spec.font_px.unwrap_or(0.0) as f64, 14.0, 1e-6);
            result.eq("最大宽度", spec.max_width_px, Some(120.0));
            result.check("文本存在", !spec.text.is_empty());
        } else {
            result.check("标签 spec 存在", false);
        }
    }
    result.finish()
}
