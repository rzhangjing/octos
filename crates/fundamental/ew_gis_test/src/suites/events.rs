//! Event value and queue-shape APIs.

use crate::harness::{Case, CaseResult, Category, Run, Settings};
use ew_gis::{
    events::ViewerEvent,
    scene::SceneMode,
    viewer::{PointerButton, ViewState},
};

/// Event cases.
pub fn cases() -> Vec<Case> {
    vec![Case {
        id: "events.construct",
        category: Category::Events,
        name: "ViewerEvent 构造与 payload",
        apis: &[
            "ViewerEvent::HoverChanged",
            "ViewerEvent::SelectionChanged",
            "ViewerEvent::Clicked",
            "ViewerEvent::CameraChanged",
            "ViewerEvent::TilesChanged",
            "ViewerEvent::MvtChanged",
            "ViewerEvent::Error",
        ],
        run,
    }]
}

fn run(settings: &Settings) -> CaseResult {
    let mut result = Run::default();
    let events = [
        ViewerEvent::HoverChanged(None),
        ViewerEvent::SelectionChanged(Vec::new()),
        ViewerEvent::Clicked {
            id: None,
            lonlat: Some([settings.f64("lon", 116.0), settings.f64("lat", 39.0)]),
            button: PointerButton::Left,
        },
        ViewerEvent::CameraChanged(ViewState {
            mode: SceneMode::Plane,
            center: [116.0, 39.0],
            altitude_m: 1_000_000.0,
        }),
        ViewerEvent::TilesChanged {
            pending: 3,
            resident: 10,
        },
        ViewerEvent::MvtChanged {
            version: 2,
            settled: false,
        },
        ViewerEvent::Error("tile failed".to_owned()),
    ];
    result.eq("事件数量", events.len(), 7);
    result.check(
        "事件可 Debug",
        format!("{:?}", events[0]).contains("HoverChanged"),
    );
    result.finish()
}
