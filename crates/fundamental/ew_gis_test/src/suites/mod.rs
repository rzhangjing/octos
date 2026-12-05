//! Public-API suites, grouped by category.

pub mod arc;
pub mod app;
pub mod area;
pub mod arrow;
pub mod curve;
pub mod data;
pub mod document;
pub mod ellipse;
pub mod events;
pub mod geometry;
pub mod gpu;
pub mod icon;
pub mod label;
pub mod line;
pub mod math;
pub mod menu;
pub mod performance;
pub mod point;
pub mod rectangle;
pub mod screenshot;
pub mod search_area;
pub mod sector;
pub mod style;
pub mod tiles;
pub mod viewer;

use crate::harness::Case;

/// Concatenate every suite in UI/CLI order.
pub fn all() -> Vec<Case> {
    let mut cases = Vec::new();
    cases.extend(point::cases());
    cases.extend(line::cases());
    cases.extend(area::cases());
    cases.extend(rectangle::cases());
    cases.extend(ellipse::cases());
    cases.extend(arrow::cases());
    cases.extend(arc::cases());
    cases.extend(curve::cases());
    cases.extend(sector::cases());
    cases.extend(search_area::cases());
    cases.extend(label::cases());
    cases.extend(icon::cases());
    cases.extend(document::cases());
    cases.extend(style::cases());
    cases.extend(geometry::cases());
    cases.extend(menu::cases());
    cases.extend(math::cases());
    cases.extend(tiles::cases());
    cases.extend(data::cases());
    cases.extend(events::cases());
    cases.extend(performance::cases());
    cases.extend(viewer::cases());
    cases.extend(screenshot::cases());
    cases.extend(app::cases());
    cases.extend(gpu::cases());
    cases
}
