//! Application configuration and scene-mode defaults.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::{app::Config, scene::SceneMode};

/// App/config cases.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "app.config_defaults",
            category: Category::App,
            name: "Config 默认值",
            apis: &[
                "Config::default",
                "Config::width",
                "Config::height",
                "Config::mode",
            ],
            run: config,
        },
        Case {
            id: "app.scene_mode",
            category: Category::Scene,
            name: "SceneMode 标签与默认模式",
            apis: &["SceneMode::Plane", "SceneMode::Globe", "SceneMode::label"],
            run: scene,
        },
    ]
}

fn config(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let config = Config::default();
    result.check("默认宽度至少 320", config.width >= 320);
    result.check("默认高度至少 240", config.height >= 240);
    result.check("默认模式为 Plane", config.mode == SceneMode::Plane);
    result.eq("默认无截图", config.screenshot, None);
    result.finish()
}

fn scene(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    result.eq("Plane 标签", SceneMode::Plane.label(), "2D Plane");
    result.eq("Globe 标签", SceneMode::Globe.label(), "3D Globe");
    result.check("两个模式不同", SceneMode::Plane != SceneMode::Globe);
    result.finish()
}
