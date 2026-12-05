//! Document, selection, layers, grouping and history APIs.

use crate::{
    fixtures::{document, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::SelectionMode;

/// Document cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "document.selection",
            category: Category::Document,
            name: "Replace/Add/Toggle/Clear 选择",
            apis: &[
                "PlotDocument::select_elements",
                "PlotDocument::selected_elements",
                "PlotDocument::clear_element_selection",
                "SelectionMode::{Replace,Add,Toggle}",
            ],
            run: selection,
        },
        Case {
            id: "document.layers",
            category: Category::Document,
            name: "图层增删、可见、启用、透明度、顺序",
            apis: &[
                "Layers::add_layer",
                "Layers::set_layer_visible",
                "Layers::set_layer_enabled",
                "Layers::set_layer_opacity",
                "Layers::set_layer_order",
                "Layers::ordered_layers",
            ],
            run: layers,
        },
        Case {
            id: "document.groups",
            category: Category::Document,
            name: "组合、解组、顺序、复制、粘贴、撤销、重做",
            apis: &[
                "PlotDocument::group_elements",
                "PlotDocument::ungroup_elements",
                "PlotDocument::set_element_order",
                "PlotDocument::copy_selected",
                "PlotDocument::paste_clipboard",
                "PlotDocument::undo_element_edit",
                "PlotDocument::redo_element_edit",
            ],
            run: groups,
        },
        Case {
            id: "document.clear",
            category: Category::Document,
            name: "图层清空、文档清空、统计",
            apis: &[
                "PlotDocument::clear_layer",
                "PlotDocument::clear_document",
                "PlotDocument::stats",
                "PlotDocument::elements",
            ],
            run: clear,
        },
    ]
}

fn selection(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let ids: Vec<_> = (0..settings.count.max(3))
        .map(|index| document.add_point(layer, 116.0 + index as f64 * 0.01, 39.0, 8.0))
        .collect();
    document.select_elements([ids[0]], SelectionMode::Replace);
    result.eq("替换选择", document.selected_elements(), vec![ids[0]]);
    document.select_elements([ids[1]], SelectionMode::Add);
    result.eq("追加选择", document.selected_elements().len(), 2);
    document.select_elements([ids[1]], SelectionMode::Toggle);
    result.eq("切换选择", document.selected_elements(), vec![ids[0]]);
    document.clear_element_selection();
    result.check("清空选择", document.selected_elements().is_empty());
    document.select_elements(ids.iter().copied(), SelectionMode::Replace);
    result.eq("全选", document.selected_elements().len(), ids.len());
    result.finish()
}

fn layers(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = document.layers_mut().add_layer("测试图层", 20);
    let id = document.add_point(layer, 116.0, 39.0, 8.0);
    result.check("图层存在", document.layers().layer(layer).is_some());
    result.check(
        "透明度",
        document
            .layers_mut()
            .set_layer_opacity(layer, settings.f32("opacity", 0.5)),
    );
    result.check(
        "可见性",
        document
            .layers_mut()
            .set_layer_visible(layer, settings.flag("layer_visible", false)),
    );
    result.check(
        "启用",
        document
            .layers_mut()
            .set_layer_enabled(layer, settings.flag("enabled", true)),
    );
    result.check(
        "顺序",
        document
            .layers_mut()
            .set_layer_order(layer, settings.f64("layer_order", 20.0) as i32),
    );
    result.check("有序图层", document.layers().ordered_layers().len() >= 2);
    result.eq("删除图层元素", document.remove_elements([id]), 1);
    result.finish()
}

fn groups(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let ids: Vec<_> = (0..settings.count.max(3))
        .map(|index| document.add_point(layer, 116.0 + index as f64 * 0.01, 39.0, 8.0))
        .collect();
    for id in &ids {
        document.select_elements([*id], SelectionMode::Add);
    }
    let group = document.group_elements(&ids);
    result.check("组合成功", group.is_some());
    if let Some(group) = group {
        result.check("解组成功", document.ungroup_elements(group) > 0);
    }
    result.check(
        "设置顺序",
        document.set_element_order(ids[0], settings.f64("element_order", 1000.0) as i32),
    );
    result.check("复制到剪贴板", document.copy_selected() > 0);
    let pasted = document.paste_clipboard([
        settings.f64("offset_lon", 0.01),
        settings.f64("offset_lat", 0.01),
    ]);
    result.check("粘贴非空", !pasted.is_empty());
    result.check("撤销粘贴", document.undo_element_edit());
    result.check("重做粘贴", document.redo_element_edit());
    result.finish()
}

fn clear(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    for index in 0..settings.count.max(3) {
        document.add_point(layer, 116.0 + index as f64 * 0.01, 39.0, 8.0);
    }
    let before = document.elements().len();
    let cleared = document.clear_layer(layer);
    result.eq("清空图层数量", cleared, before);
    result.check("清空后为空", document.elements().is_empty());
    document.add_point(layer, 116.0, 39.0, 8.0);
    document.clear_document();
    result.check("清空文档", document.elements().is_empty());
    result.finish()
}
