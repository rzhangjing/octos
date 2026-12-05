//! GPU context APIs (headless).

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::gpu::GpuContext;

/// GPU cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "gpu.headless",
        category: Category::Gpu,
        name: "GpuContext 无头创建、尺寸、aspect",
        apis: &[
            "GpuContext::new_headless",
            "GpuContext::width",
            "GpuContext::height",
            "GpuContext::aspect",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let width = settings.usize("width", 64).clamp(16, 512) as u32;
    let height = settings.usize("height", 64).clamp(16, 512) as u32;
    match GpuContext::new_headless(width, height) {
        Ok(context) => {
            result.eq("GPU 宽", context.width, width);
            result.eq("GPU 高", context.height, height);
            result.close(
                "GPU aspect",
                context.aspect(),
                width as f64 / height as f64,
                1e-6,
            );
        }
        Err(error) => result.note(format!("SKIP: no GPU adapter: {error}")),
    }
    result.finish()
}
