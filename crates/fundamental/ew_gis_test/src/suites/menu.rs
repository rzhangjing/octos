//! Right-click menu core APIs.

use crate::{
    fixtures::{document, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::menu::{
    CommandId, MenuContext, MenuModifiers, MenuPointer, MenuRegistry, MenuTarget,
    PlotCommandRegistry,
};
use ew_gis::scene::SceneMode;

/// Menu cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "menu.defaults",
            category: Category::Menu,
            name: "默认 provider 解析地图/元素菜单",
            apis: &[
                "MenuRegistry::with_defaults",
                "MenuRegistry::resolve",
                "MenuContext",
                "ResolvedMenu::root",
            ],
            run: defaults,
        },
        Case {
            id: "menu.commands",
            category: Category::Menu,
            name: "标绘命令注册与执行",
            apis: &[
                "PlotCommandRegistry::with_defaults",
                "PlotCommandRegistry::execute",
                "CommandId",
            ],
            run: commands,
        },
    ]
}

fn defaults(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let id = document.add_point(layer, 116.0, 39.0, 8.0);
    let registry = MenuRegistry::with_defaults();
    let ctx = MenuContext {
        document: &document,
        target: MenuTarget::Element(id),
        selection: vec![id],
        pointer: MenuPointer {
            screen_px: [160.0, 120.0],
            lonlat: Some([116.0, 39.0]),
            plane_m: None,
        },
        modifiers: MenuModifiers::default(),
        mode: SceneMode::Plane,
        capabilities: ["clipboard".to_owned()].into_iter().collect(),
        viewport: [
            settings.f32("viewport_w", 800.0),
            settings.f32("viewport_h", 600.0),
        ],
    };
    let menu = registry.resolve(&ctx);
    result.check("元素菜单非空", !menu.root.is_empty());
    result.check(
        "菜单包含删除命令",
        menu.root.iter().any(|node| node.label.contains("删除")),
    );
    result.finish()
}

fn commands(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let mut document = document();
    let layer = layer(&document);
    let id = document.add_point(layer, 116.0, 39.0, 8.0);
    let registry = PlotCommandRegistry::with_defaults();
    let executed = registry.execute(
        &CommandId::new("plot.selection.delete"),
        &MenuTarget::Element(id),
        &[id],
        MenuPointer::default(),
        &mut document,
    );
    result.check("删除命令成功", executed.is_ok());
    result.check("删除后不存在", document.element(id).is_none());
    let _ = settings;
    result.finish()
}
