//! Icon APIs.

use crate::{
    fixtures::{apply_common, document, layer, positions},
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
            "IconElement::set_rotation_deg",
            "IconElement::set_glyph",
            "IconElement::set_asset",
            "IconElement::set_tint",
            "ElementKind::Icon",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let size = settings.f32("size_px", 32.0);
    let rotation = settings.f32("rotation_deg", 0.0);
    let glyph = settings.usize("icon", 0) as u32;
    let tint = settings.rgba("tint_rgba", [1.0, 1.0, 1.0, 1.0]);
    for [lon, lat] in positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    ) {
        let id = document.add_icon(layer, lon, lat, size, glyph);
        if let Some(PlotElement::Icon(icon)) = document.element_mut(id) {
            icon.set_size_px(size);
            icon.set_rotation_deg(rotation);
            icon.set_glyph(glyph);
            if settings.flag("use_asset", false) {
                icon.set_asset(settings.usize("asset", 0).min(u16::MAX as usize) as u16);
            }
            if settings.flag("use_tint", false) {
                icon.set_tint(Some(tint));
            } else {
                icon.set_tint(None);
            }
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
        result.close("图标尺寸", icon.size_px as f64, size as f64, 1e-6);
        result.close("图标旋转", icon.rotation_deg as f64, rotation as f64, 1e-6);
        result.eq("图标字形", icon.icon, glyph);
    }
    result.finish()
}
