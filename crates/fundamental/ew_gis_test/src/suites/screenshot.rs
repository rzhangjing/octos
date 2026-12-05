//! Frame and PNG encoding APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::screenshot::FrameRgba;

/// Screenshot cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "screenshot.png",
        category: Category::Screenshot,
        name: "FrameRgba 校验与 PNG 编码",
        apis: &[
            "FrameRgba::to_png",
            "FrameRgba::width",
            "FrameRgba::height",
            "FrameRgba::bytes",
        ],
        run,
    }]
}

fn run(_settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let frame = FrameRgba {
        width: 2,
        height: 1,
        bytes: vec![255, 0, 0, 255, 0, 255, 0, 255],
    };
    result.eq("帧宽", frame.width, 2);
    result.eq("帧高", frame.height, 1);
    result.eq("帧字节数", frame.bytes.len(), 8);
    match frame.to_png() {
        Ok(png) => {
            result.check("PNG 魔数", png.starts_with(&[0x89, b'P', b'N', b'G']));
            result.check("PNG 非空", png.len() > 8);
        }
        Err(error) => result.check_with("PNG 编码", false, error),
    }
    let malformed = FrameRgba {
        width: 3,
        height: 3,
        bytes: vec![0; 4],
    };
    result.check("非法帧拒绝", malformed.to_png().is_err());
    result.finish()
}
