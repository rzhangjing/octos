//! Application configuration and scene-mode defaults.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::app::Config;

/// App/config cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "app.config_defaults",
        category: Category::App,
        name: "Config 默认值",
        apis: &["Config::default", "Config::width", "Config::height"],
        run: config,
    }]
}

fn config(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let config = Config::default();
    result.check("默认宽度至少 320", config.width >= 320);
    result.check("默认高度至少 240", config.height >= 240);
    result.eq("默认无截图", config.screenshot, None);
    result.finish()
}
