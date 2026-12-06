//! Point element APIs.

use crate::{
    fixtures::{apply_common, as_point, document, geometry, layer, point_shape, positions},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::scene::plot::{Element, PlotElement, SelectionMode};

/// Point cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "point.create",
            category: Category::Point,
            name: "创建、读取位置/尺寸/形状",
            apis: &[
                "PlotDocument::add_point",
                "PointElement::position",
                "PointElement::size_px",
                "PointElement::set_shape",
                "PointElement::to_geo",
            ],
            run: create,
        },
        Case {
            id: "point.transform",
            category: Category::Point,
            name: "移动、尺寸、bounds、label_anchor",
            apis: &[
                "PointElement::set_position",
                "PointElement::translate",
                "PointElement::bounds",
                "PointElement::label_anchor",
            ],
            run: transform,
        },
        Case {
            id: "point.style",
            category: Category::Point,
            name: "通用样式、启用/可见/层级",
            apis: &[
                "Element::set_style",
                "Element::style",
                "Element::set_enabled",
                "Element::set_visible",
                "Element::set_order",
            ],
            run: style,
        },
        Case {
            id: "point.lifecycle",
            category: Category::Point,
            name: "选择、复制、撤销、删除",
            apis: &[
                "PlotDocument::select_elements",
                "PlotDocument::selected_elements",
                "PlotDocument::duplicate_elements",
                "PlotDocument::undo_element_edit",
                "PlotDocument::remove_elements",
            ],
            run: lifecycle,
        },
    ]
}

fn create(settings: &Settings) -> CaseResult {
    let mut run = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let positions = positions(
        settings,
        settings.f64("lon", 116.0),
        settings.f64("lat", 39.0),
    );
    let first = positions[0];
    for (index, [lon, lat]) in positions.into_iter().enumerate() {
        let size = settings.f32("size_px", 8.0);
        let id = document.add_point(layer, lon, lat, size);
        if let Some(PlotElement::Point(point)) = document.element_mut(id) {
            point.set_shape(point_shape(settings.usize("shape", index % 3)));
        }
        apply_common(&mut document, id, settings);
    }
    run.eq("元素数量", document.elements().len(), settings.count.max(1));
    let id = document.elements()[0].id();
    let point = as_point(&document, id).expect("point");
    run.close("经度", point.position()[0], first[0], 1e-9);
    run.close("纬度", point.position()[1], first[1], 1e-9);
    run.close(
        "尺寸",
        point.size_px as f64,
        settings.f32("size_px", 8.0) as f64,
        1e-6,
    );
    run.check("GeoPoint 可转换", point.to_geo().lon.is_finite());
    run.check("几何有点实例", !geometry(&document).points.is_empty());
    run.finish()
}

fn transform(_settings: &Settings) -> CaseResult {
    let mut run = Run::default();
    let mut document = document();
    let id = document.add_point(layer(&document), 116.0, 39.0, 8.0);
    if let Some(PlotElement::Point(point)) = document.element_mut(id) {
        point.set_position(120.0, 31.0);
        point.translate(0.5, -0.5);
        run.close(
            "set_position+translate 经度",
            point.position()[0],
            120.5,
            1e-9,
        );
        run.close(
            "set_position+translate 纬度",
            point.position()[1],
            30.5,
            1e-9,
        );
        let bounds = point.bounds().expect("bounds");
        run.check(
            "bounds 有效",
            bounds[0] <= bounds[2] && bounds[1] <= bounds[3],
        );
        let anchor = point.label_anchor().expect("label anchor");
        run.close("标签锚点经度", anchor[0], 120.5, 1e-9);
    }
    run.finish()
}

fn style(settings: &Settings) -> CaseResult {
    let mut run = Run::default();
    let mut document = document();
    let id = document.add_point(layer(&document), 116.0, 39.0, 8.0);
    apply_common(&mut document, id, settings);
    let point = as_point(&document, id).expect("point");
    run.check(
        "启用状态",
        point.is_enabled() == settings.flag("enabled", true),
    );
    run.check(
        "可见状态",
        point.is_visible() == settings.flag("visible", true),
    );
    run.eq(
        "元素层级",
        point.order(),
        settings.f64("order", 100.0) as i32,
    );
    run.close(
        "描边宽度",
        point.style().stroke_px as f64,
        settings.f32("stroke_px", 2.0) as f64,
        1e-6,
    );
    run.finish()
}

fn lifecycle(_settings: &Settings) -> CaseResult {
    let mut run = Run::default();
    let mut document = document();
    let id = document.add_point(layer(&document), 116.0, 39.0, 8.0);
    document.select_elements([id], SelectionMode::Replace);
    run.eq("选择", document.selected_elements(), vec![id]);
    let duplicated = document.duplicate_elements(&[id], [0.01, 0.01]);
    run.eq("复制数量", duplicated.len(), 1);
    run.check("撤销复制", document.undo_element_edit());
    run.eq("删除数量", document.remove_elements([id]), 1);
    run.check("删除后不存在", document.element(id).is_none());
    run.finish()
}
