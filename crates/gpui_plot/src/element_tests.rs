use emath::{Rect, pos2, vec2};

use super::*;

fn plot_rect() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))
}

#[test]
fn data_bounds_box_zoom_normalizes_reversed_drag() {
    let bounds = PlotBounds::new(0.0, 10.0, 0.0, 10.0);
    let zoomed = box_zoom_bounds(pos2(300.0, 300.0), pos2(100.0, 100.0), bounds, plot_rect());

    assert!((zoomed.min_x - 2.5).abs() < 1e-4);
    assert!((zoomed.max_x - 7.5).abs() < 1e-4);
    assert!((zoomed.min_y - 2.5).abs() < 1e-4);
    assert!((zoomed.max_y - 7.5).abs() < 1e-4);
}

#[test]
fn non_data_bounds_box_zoom_enlarges_canvas_for_centered_selection() {
    let plot = plot_rect();
    let zoomed = box_zoom_view_rect(pos2(100.0, 100.0), pos2(300.0, 300.0), plot, None);

    assert_eq!(zoomed.center(), plot.center());
    assert!((zoomed.width() - 800.0).abs() < 1e-3);
    assert!((zoomed.height() - 800.0).abs() < 1e-3);
}

#[test]
fn non_data_bounds_box_zoom_maps_off_center_selection_to_plot_center() {
    let plot = plot_rect();
    let zoomed = box_zoom_view_rect(pos2(100.0, 100.0), pos2(200.0, 200.0), plot, None);

    assert!((zoomed.width() - 1600.0).abs() < 1e-3);
    assert!((zoomed.height() - 1600.0).abs() < 1e-3);
    assert_eq!(zoomed.min, pos2(-400.0, -400.0));
    assert_eq!(zoomed.max, pos2(1200.0, 1200.0));
}

#[test]
fn non_data_bounds_scroll_zoom_in_enlarges_canvas_around_cursor() {
    let plot = plot_rect();
    let zoomed = scroll_zoom_view_rect(pos2(100.0, 100.0), plot, None, 2.0);

    assert!((zoomed.width() - 800.0).abs() < 1e-3);
    assert!((zoomed.height() - 800.0).abs() < 1e-3);
    assert_eq!(zoomed.min, pos2(-100.0, -100.0));
    assert_eq!(zoomed.max, pos2(700.0, 700.0));
}
