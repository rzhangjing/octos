//! Icon APIs.

use crate::{
    fixtures::{apply_common, document, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{Element, ElementKind, PlotElement};

/// Icon cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "icon.create",
        category: Category::Icon,
        name: "图标索引、尺寸、类型、通用样式",
        apis: &[
            "PlotDocument::add_icon",
            "IconElement::set_size_px",
            "IconElement::set_icon",
            "ElementKind::Icon",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_icon(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            settings.f32("size_px", 32.0),
            settings.usize("icon", 0) as u32,
        );
        if let Some(PlotElement::Icon(icon)) = document.element_mut(id) {
            icon.set_size_px(settings.f32("size_px", 32.0));
        }
        apply_common(&mut document, id, settings);
    }
    result.eq("图标数量", document.elements().len(), settings.count.max(1));
    result.check(
        "图标类型",
        document
            .elements()
            .iter()
            .all(|element| element.kind() == ElementKind::Icon),
    );
    if let Some(PlotElement::Icon(icon)) = document.elements().first() {
        result.close(
            "图标尺寸",
            icon.size_px as f64,
            settings.f32("size_px", 32.0) as f64,
            1e-6,
        );
    }
    result.finish()
}
