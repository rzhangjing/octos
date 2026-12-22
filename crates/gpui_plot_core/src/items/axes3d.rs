use ecolor::Color32;
use emath::{Rect, pos2, vec2};

use crate::{
    item::Axes3DStyle,
    matrix::Matrix,
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

use super::scatter3d::project_xyz_with_ranges;

/// 按 3D 图元标准相机参数追加矩阵坐标轴。
pub(crate) fn push_matrix_axes_for_item(
    matrix: &Matrix,
    item_yaw: f32,
    item_pitch: f32,
    transform: &PlotTransform,
    style: Axes3DStyle,
    shapes: &mut Vec<PlotShape>,
) {
    let rect = transform.rect();
    let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
    let (camera_yaw, camera_pitch) = transform.camera();
    push_matrix_axes(
        matrix,
        rect,
        scale,
        item_yaw + camera_yaw,
        item_pitch + camera_pitch,
        style,
        shapes,
    );
}

/// 按 3D 图元标准相机参数追加范围坐标轴。
pub(crate) fn push_ranges_axes_for_item(
    ranges: (f64, f64, f64, f64, f64, f64),
    item_yaw: f32,
    item_pitch: f32,
    transform: &PlotTransform,
    style: Axes3DStyle,
    shapes: &mut Vec<PlotShape>,
) {
    let rect = transform.rect();
    let scale = rect.width().min(rect.height()) * 0.34 * transform.camera_zoom();
    let (camera_yaw, camera_pitch) = transform.camera();
    push_axes(
        ranges,
        rect,
        scale,
        item_yaw + camera_yaw,
        item_pitch + camera_pitch,
        style,
        shapes,
    );
}

/// 为矩阵型 3D 图元追加 X/Y/Z 三维坐标轴。
pub(crate) fn push_matrix_axes(
    matrix: &Matrix,
    rect: Rect,
    scale: f32,
    yaw: f32,
    pitch: f32,
    style: Axes3DStyle,
    shapes: &mut Vec<PlotShape>,
) {
    if let Some(ranges) = matrix.ranges_3d() {
        push_axes(ranges, rect, scale, yaw, pitch, style, shapes);
    }
}

/// 根据 XYZ 范围和当前相机角度追加三维坐标轴。
pub(crate) fn push_axes(
    ranges: (f64, f64, f64, f64, f64, f64),
    rect: Rect,
    scale: f32,
    yaw: f32,
    pitch: f32,
    style: Axes3DStyle,
    shapes: &mut Vec<PlotShape>,
) {
    let (min_x, max_x, min_y, max_y, min_z, max_z) = ranges;
    if ![min_x, max_x, min_y, max_y, min_z, max_z]
        .into_iter()
        .all(f64::is_finite)
    {
        return;
    }

    let project = |x: f64, y: f64, z: f64| {
        let (screen_x, screen_y, _) =
            project_xyz_with_ranges(ranges, x, y, z, rect, scale, yaw, pitch);
        pos2(screen_x, screen_y)
    };

    let origin = project(min_x, min_y, min_z);
    let x_end = project(max_x, min_y, min_z);
    let y_end = project(min_x, max_y, min_z);
    let z_end = project(min_x, min_y, max_z);

    let axis_stroke = PlotStroke::new(1.0, style.axis_color);
    for (start, end) in [(origin, x_end), (origin, y_end), (origin, z_end)] {
        shapes.push(PlotShape::Line {
            points: vec![start, end],
            stroke: axis_stroke,
        });
    }

    let x_span = max_x - min_x;
    let y_span = max_y - min_y;
    let z_span = max_z - min_z;
    let intervals = style.tick_count.clamp(2, 5);
    let tick_stroke = PlotStroke::new(0.8, style.axis_color);

    // 每个轴末端的位置留给 X/Y/Z 轴名，末端刻度数字不再重复绘制。
    for index in 0..=intervals {
        let t = index as f64 / intervals as f64;

        let x = min_x + x_span * t;
        let x_tick = project(x, min_y, min_z);
        let x_tick_end = project(x, min_y + y_span * 0.03, min_z);
        push_tick(
            shapes,
            x_tick,
            x_tick_end,
            tick_stroke,
            (index < intervals).then(|| format_tick(x)),
            clamp_label(pos2(x_tick.x, x_tick.y + 13.0), rect),
            TextAlign::Center,
            style.label_color,
        );

        let y = min_y + y_span * t;
        let y_tick = project(min_x, y, min_z);
        let y_tick_end = project(min_x + x_span * 0.03, y, min_z);
        push_tick(
            shapes,
            y_tick,
            y_tick_end,
            tick_stroke,
            (index < intervals).then(|| format_tick(y)),
            clamp_label(pos2(y_tick.x - 10.0, y_tick.y + 8.0), rect),
            TextAlign::Right,
            style.label_color,
        );

        let z = min_z + z_span * t;
        let z_tick = project(min_x, min_y, z);
        let z_tick_end = project(min_x + x_span * 0.03, min_y, z);
        push_tick(
            shapes,
            z_tick,
            z_tick_end,
            tick_stroke,
            (index < intervals).then(|| format_tick(z)),
            clamp_label(pos2(z_tick.x - 10.0, z_tick.y - 8.0), rect),
            TextAlign::Right,
            style.label_color,
        );
    }

    push_axis_name(
        shapes,
        "X",
        clamp_label(x_end + vec2(8.0, 11.0), rect),
        TextAlign::Left,
        style.label_color,
    );
    push_axis_name(
        shapes,
        "Y",
        clamp_label(y_end + vec2(-10.0, 6.0), rect),
        TextAlign::Right,
        style.label_color,
    );
    push_axis_name(
        shapes,
        "Z",
        clamp_label(z_end + vec2(-10.0, -9.0), rect),
        TextAlign::Right,
        style.label_color,
    );
}

fn push_tick(
    shapes: &mut Vec<PlotShape>,
    start: emath::Pos2,
    end: emath::Pos2,
    stroke: PlotStroke,
    text: Option<String>,
    label_position: emath::Pos2,
    align: TextAlign,
    color: Color32,
) {
    shapes.push(PlotShape::Line {
        points: vec![start, end],
        stroke,
    });
    if let Some(text) = text {
        shapes.push(PlotShape::Text {
            position: label_position,
            text,
            color,
            size: 9.0,
            align,
        });
    }
}

fn push_axis_name(
    shapes: &mut Vec<PlotShape>,
    name: &str,
    position: emath::Pos2,
    align: TextAlign,
    color: Color32,
) {
    shapes.push(PlotShape::Text {
        position,
        text: name.to_string(),
        color,
        size: 11.0,
        align,
    });
}

fn clamp_label(position: emath::Pos2, rect: Rect) -> emath::Pos2 {
    let min_x = rect.min.x + 2.0;
    let max_x = (rect.max.x - 2.0).max(min_x);
    let min_y = rect.min.y + 2.0;
    let max_y = (rect.max.y - 2.0).max(min_y);
    pos2(
        position.x.clamp(min_x, max_x),
        position.y.clamp(min_y, max_y),
    )
}

fn format_tick(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 10_000.0 || abs < 0.001 {
        format!("{value:.1e}")
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_include_ticks_and_names() {
        let mut shapes = Vec::new();
        let style = Axes3DStyle {
            axis_color: Color32::from_rgb(120, 120, 120),
            label_color: Color32::from_rgb(200, 200, 200),
            tick_count: 2,
        };

        push_axes(
            (0.0, 1.0, 0.0, 1.0, 0.0, 1.0),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)),
            100.0,
            0.4,
            0.3,
            style,
            &mut shapes,
        );

        let texts: Vec<&str> = shapes
            .iter()
            .filter_map(|shape| match shape {
                PlotShape::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();

        assert!(texts.contains(&"X"));
        assert!(texts.contains(&"Y"));
        assert!(texts.contains(&"Z"));
        assert_eq!(texts.len(), 3 * 2 + 3);
    }
}
