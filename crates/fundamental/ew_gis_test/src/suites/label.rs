//! Label APIs.

use crate::{
    fixtures::{document, layer, positions},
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
    let text = settings
        .values
        .get("text")
        .cloned()
        .unwrap_or_else(|| "目标 A".to_owned());
    let font_px = settings.f32("font_px", 14.0);
    let max_width_px = settings.f32("max_width_px", 160.0);
    for (index, [lon, lat]) in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    )
    .into_iter()
    .enumerate()
    {
        let mut spec = LabelSpec::simple(format!("{text} {}", index + 1));
        spec.font_px = Some(font_px);
        spec.max_width_px = Some(max_width_px);
        spec.rotation_deg = settings.f32("rotation_deg", 0.0);
        spec.inline = settings.flag("inline", false);
        let id = document.add_label(layer, lon, lat, spec);
        if let Some(PlotElement::Label(label)) = document.element_mut(id) {
            if settings.flag("outline_enabled", true) {
                label.set_text_outline(
                    settings.rgba("outline_rgba", [0.0, 0.0, 0.0, 1.0]),
                    settings.f32("outline_px", 2.0),
                );
            }
            label.set_max_lines(settings.usize("max_lines", 2));
            label.set_rotation(settings.f32("rotation_deg", 0.0));
            label.set_offset_px(settings.f32("offset_x", 0.0), settings.f32("offset_y", 0.0));
            label.set_priority(settings.f64("priority", 0.0) as i32);
            label.set_follow_path(settings.flag("follow_path", false));
            label.set_path_text(settings.flag("path_text", false));
            label.set_clip_to_shape(settings.flag("clip_to_shape", false));
        }
    }
    result.eq("标签数量", document.elements().len(), settings.count.max(1));
    if let Some(PlotElement::Label(label)) = document.elements().first() {
        if let Some(spec) = label.label() {
            result.close(
                "字号",
                spec.font_px.unwrap_or(0.0) as f64,
                font_px as f64,
                1e-6,
            );
            result.eq("最大宽度", spec.max_width_px, Some(max_width_px));
            result.check("文本存在", !spec.text.is_empty());
        } else {
            result.check("标签 spec 存在", false);
        }
    }
    result.finish()
}
