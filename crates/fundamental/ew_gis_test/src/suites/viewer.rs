//! GPU viewer APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::{
    scene::SceneMode,
    viewer::{ViewState, Viewer, ViewerOptions},
};

/// Viewer cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "viewer.render",
        category: Category::Viewer,
        name: "Viewer 创建、视图、渲染、缩放、输入",
        apis: &[
            "Viewer::new",
            "Viewer::set_view",
            "Viewer::view_state",
            "Viewer::render_rgba",
            "Viewer::resize",
            "Viewer::wheel",
            "Viewer::mouse_move",
            "Viewer::drain_events",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let width = settings.usize("width", 320).clamp(64, 1920) as u32;
    let height = settings.usize("height", 200).clamp(64, 1080) as u32;
    let Ok(mut viewer) = Viewer::new(ViewerOptions {
        width,
        height,
        ..ViewerOptions::default()
    }) else {
        result.note("SKIP: no GPU adapter");
        return result.finish();
    };
    result.eq("视口宽", viewer.gpu.width, width);
    result.eq("视口高", viewer.gpu.height, height);
    let target = ViewState {
        mode: SceneMode::Plane,
        center: [
            settings.f64("center_lon", 116.0),
            settings.f64("center_lat", 39.0),
        ],
        altitude_m: settings.f64("altitude_m", 2_000_000.0),
    };
    result.check("设置视图", viewer.set_view(target).is_ok());
    result.close("读取中心经度", viewer.view_state().center[0], 116.0, 1e-6);
    for index in 0..settings.usize("frames", 2).clamp(1, 8) {
        match viewer.render_rgba() {
            Ok(frame) => {
                result.check_with(
                    format!("渲染帧 {}", index + 1),
                    frame.width == width && frame.height == height,
                    format!("{}x{}", frame.width, frame.height),
                );
            }
            Err(error) => result.check_with("渲染帧", false, error),
        }
    }
    viewer.resize(width / 2, height / 2);
    if let Ok(frame) = viewer.render_rgba() {
        result.eq("缩放后宽", frame.width, width / 2);
        result.eq("缩放后高", frame.height, height / 2);
    }
    viewer.wheel(settings.f32("wheel", 2.0));
    viewer.mouse_move(width as f32 * 0.5, height as f32 * 0.5);
    let _ = viewer.drain_events();
    result.note("Viewer GPU 路径完成");
    result.finish()
}
