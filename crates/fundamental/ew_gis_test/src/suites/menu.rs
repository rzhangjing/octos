//! Right-click menu core APIs.

use crate::{
    fixtures::{document, layer},
    harness::{Case, CaseResult, Category, Run, Settings},
};
use ew_gis::menu::{
    CommandId, CommandTarget, MenuBuilder, MenuContext, MenuIcon, MenuModifiers, MenuNode,
    MenuNodeKind, MenuPath, MenuPointer, MenuProvider, MenuRegistry, MenuTarget,
    PlotCommandRegistry, ProviderId,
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
            id: "menu.advanced",
            category: Category::Menu,
            name: "多级/禁用/懒加载子菜单",
            apis: &[
                "MenuBuilder::submenu",
                "MenuBuilder::submenu_lazy",
                "MenuEntry::enabled",
                "MenuEntry::shortcut",
                "MenuEntry::icon",
                "MenuNodeKind::Submenu",
                "MenuNodeKind::LazySubmenu",
            ],
            run: advanced,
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

struct AdvancedProvider;

impl MenuProvider for AdvancedProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("test.advanced")
    }

    fn contribute(&self, _: &MenuContext<'_>, menu: &mut MenuBuilder) {
        menu.submenu(MenuPath::root(), "nested", "多级")
            .icon("settings")
            .shortcut("Ctrl+M");
        menu.submenu("nested", "level2", "二级");
        menu.action(
            "nested/level2",
            "deep",
            CommandTarget::Host(CommandId::new("deep")),
            "深层",
        );
        menu.submenu(MenuPath::root(), "disabled", "禁用")
            .enabled(ew_gis::menu::Condition::Never);
        menu.action(
            "disabled",
            "disabled.child",
            CommandTarget::Host(CommandId::new("disabled")),
            "禁用子项",
        );
        menu.submenu_lazy(MenuPath::root(), "lazy", "懒加载", || {
            vec![MenuNode {
                id: "lazy.action".into(),
                label: "懒动作".into(),
                icon: None,
                shortcut: None,
                enabled: true,
                kind: MenuNodeKind::ActionWithOptions {
                    command: CommandTarget::Host(CommandId::new("lazy")),
                    keep_open: false,
                },
            }]
        });
    }
}

fn advanced(_settings: &Settings) -> CaseResult {
    let document = document();
    let mut registry = MenuRegistry::default();
    registry.register(std::sync::Arc::new(AdvancedProvider));
    let ctx = MenuContext {
        document: &document,
        target: MenuTarget::Map,
        selection: Vec::new(),
        pointer: MenuPointer::default(),
        modifiers: MenuModifiers::default(),
        mode: SceneMode::Plane,
        capabilities: Default::default(),
        viewport: [800.0, 600.0],
    };
    let menu = registry.resolve(&ctx);
    let mut result = Run::default();
    let nested = menu.root.iter().find(|node| node.label == "多级");
    result.check("多级子菜单存在", nested.is_some());
    let Some(nested) = nested else {
        return result.finish();
    };
    result.eq(
        "子菜单图标",
        nested.icon.as_ref().map(|icon| match icon {
            MenuIcon::Named(name) => name.as_str(),
        }),
        Some("settings"),
    );
    result.eq(
        "子菜单快捷键",
        nested.shortcut.as_ref().map(|shortcut| shortcut.0.as_str()),
        Some("Ctrl+M"),
    );
    let MenuNodeKind::Submenu(children) = &nested.kind else {
        result.check("多级是 Submenu", false);
        return result.finish();
    };
    result.check(
        "二级子菜单存在",
        children.iter().any(|node| node.label == "二级"),
    );
    let disabled = menu.root.iter().find(|node| node.label == "禁用");
    result.check("禁用子菜单标记", disabled.is_some_and(|node| !node.enabled));
    let lazy = menu.root.iter().find(|node| node.label == "懒加载");
    let loaded = lazy.and_then(|node| match &node.kind {
        MenuNodeKind::LazySubmenu(lazy) => Some(lazy.load().len()),
        _ => None,
    });
    result.eq("懒加载返回一项", loaded, Some(1));
    result.finish()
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
