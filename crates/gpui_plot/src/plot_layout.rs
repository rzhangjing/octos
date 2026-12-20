//! 绘图区、图例和页边距的共享布局计算。
//!
//! 屏幕绘制和 SVG 导出共用这里的几何规则，避免两端各自维护一套边距和图例位置。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    legend::{LegendOrientation, LegendPosition},
    legend_layout::{self, LegendLayout},
    plot::Plot,
};

pub(crate) const LEFT_GUTTER: f32 = 48.0;
pub(crate) const BOTTOM_GUTTER: f32 = 64.0;
pub(crate) const TOP_MARGIN: f32 = 28.0;
pub(crate) const TITLE_MARGIN: f32 = 18.0;
pub(crate) const SUBTITLE_MARGIN: f32 = 16.0;
pub(crate) const RIGHT_MARGIN: f32 = 12.0;
pub(crate) const LEGEND_GAP: f32 = 8.0;
pub(crate) const LEGEND_EDGE: f32 = 8.0;
pub(crate) const INSIDE_LEGEND_EDGE: f32 = 8.0;
pub(crate) const LEGEND_BOUNDS_MARGIN: f32 = 4.0;
pub(crate) const LEGEND_OUTSIDE_INSET: f32 = 16.0;

pub(crate) struct LegendPlan {
    pub entries: Vec<(usize, String, Color32)>,
    pub title: Option<String>,
    pub layout: LegendLayout,
    pub controls: bool,
    pub show_all_width: f32,
    pub hide_all_width: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

/// 功能：计算标题与副标题占用的额外上边距（`heading_extra_top`）。
/// 输入：`plot`。
/// 返回：返回 `f32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`heading_extra_top` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `heading_extra_top` 的实现时请同步检查调用方与回归测试。
pub(crate) fn heading_extra_top(plot: &Plot) -> f32 {
    let title = if plot.title.is_some() {
        TITLE_MARGIN
    } else {
        0.0
    };
    let subtitle = if plot.subtitle.is_some() {
        SUBTITLE_MARGIN
    } else {
        0.0
    };
    title + subtitle
}

/// 功能：计算绘图区矩形（`plot_area_rect`）。
/// 输入：`bounds`、`extra_top`、`margin_top`、`margin_bottom`、`margin_left`、`margin_right`。
/// 返回：返回 `Rect`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`plot_area_rect` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `plot_area_rect` 的实现时请同步检查调用方与回归测试。
pub(crate) fn plot_area_rect(
    bounds: Rect,
    extra_top: f32,
    margin_top: f32,
    margin_bottom: f32,
    margin_left: f32,
    margin_right: f32,
) -> Rect {
    let left = bounds.min.x + LEFT_GUTTER + margin_left;
    let right = bounds.max.x - RIGHT_MARGIN - margin_right;
    let top = bounds.min.y + TOP_MARGIN + extra_top + margin_top;
    let bottom = bounds.max.y - BOTTOM_GUTTER - margin_bottom;
    Rect::from_min_max(
        pos2(left, top),
        pos2(right.max(left + 1.0), bottom.max(top + 1.0)),
    )
}

/// 功能：收集图例条目（`legend_entries`）。
/// 输入：`plot`。
/// 返回：返回 `Vec<(usize, String, Color32)>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_entries` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_entries` 的实现时请同步检查调用方与回归测试。
pub(crate) fn legend_entries(plot: &Plot) -> Vec<(usize, String, Color32)> {
    plot.items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let name = item.name()?.to_owned();
            let color = item.color()?;
            Some((index, name, color))
        })
        .collect()
}

/// 功能：header宽度（`header_width`）。
/// 输入：`title_width`、`controls`、`show_all_width`、`hide_all_width`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`header_width` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `header_width` 的实现时请同步检查调用方与回归测试。
fn header_width(
    title_width: Option<f32>,
    controls: bool,
    show_all_width: f32,
    hide_all_width: f32,
) -> Option<f32> {
    match (title_width, controls) {
        (Some(title), true) => Some(
            title
                + legend_layout::HEADER_GAP
                + show_all_width
                + legend_layout::BUTTON_GAP
                + hide_all_width,
        ),
        (Some(title), false) => Some(title),
        (None, true) => Some(show_all_width + legend_layout::BUTTON_GAP + hide_all_width),
        (None, false) => None,
    }
}

/// 功能：计算图例布局（`legend_plan`）。
/// 输入：`plot`、`bounds`、`base_area`、`entries`、`text_width`、`title_width`、`show_all_width`、`hide_all_width`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_plan` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_plan` 的实现时请同步检查调用方与回归测试。
pub(crate) fn legend_plan(
    plot: &Plot,
    bounds: Rect,
    base_area: Rect,
    entries: Vec<(usize, String, Color32)>,
    text_width: f32,
    title_width: Option<f32>,
    show_all_width: f32,
    hide_all_width: f32,
) -> Option<LegendPlan> {
    if !plot.legend.visible || entries.is_empty() {
        return None;
    }
    let title = plot.legend.title.clone();
    let controls = plot.legend.show_controls;
    let header_width = header_width(title_width, controls, show_all_width, hide_all_width);
    if matches!(
        plot.legend.position,
        LegendPosition::Left | LegendPosition::Right
    ) {
        let title_height = if header_width.is_some() {
            legend_layout::ROW_HEIGHT + legend_layout::TITLE_GAP
        } else {
            0.0
        };
        let content_height = legend_layout::PADDING * 2.0
            + title_height
            + entries.len() as f32 * legend_layout::ROW_HEIGHT;
        let scrollable = content_height > base_area.height();
        let auto_width = legend_layout::PADDING * 2.0
            + legend_layout::SWATCH
            + legend_layout::GAP
            + text_width.max(header_width.unwrap_or(0.0))
            + if scrollable {
                legend_layout::SCROLLBAR_WIDTH
            } else {
                0.0
            };
        let panel_width = plot.legend.width.unwrap_or(auto_width);
        let layout = legend_layout::dock(header_width, entries.len(), panel_width);
        let (margin_left, margin_right) = if plot.legend.position == LegendPosition::Left {
            (layout.width + LEGEND_GAP + LEGEND_EDGE, 0.0)
        } else {
            (0.0, layout.width + LEGEND_GAP + LEGEND_EDGE)
        };
        return Some(LegendPlan {
            entries,
            title,
            layout,
            controls,
            show_all_width,
            hide_all_width,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left,
            margin_right,
        });
    }
    let (max_width, max_height) = match plot.legend.position {
        position if position.is_outside() => (
            (bounds.width() - LEGEND_OUTSIDE_INSET).max(120.0),
            (base_area.height() * 0.35).max(60.0),
        ),
        _ => (
            (base_area.width() * 0.5).max(120.0),
            (base_area.height() * 0.5).max(60.0),
        ),
    };
    let layout = legend_layout::layout(
        header_width,
        text_width,
        entries.len(),
        plot.legend.orientation == LegendOrientation::Horizontal,
        max_width,
        max_height,
    );
    let (margin_top, margin_bottom, margin_left, margin_right) =
        if plot.legend.position.is_outside() {
            match plot.legend.position {
                LegendPosition::TopLeft | LegendPosition::Top | LegendPosition::TopRight => {
                    (layout.height + LEGEND_GAP + LEGEND_EDGE, 0.0, 0.0, 0.0)
                }
                LegendPosition::BottomLeft
                | LegendPosition::Bottom
                | LegendPosition::BottomRight => {
                    (0.0, layout.height + LEGEND_GAP + LEGEND_EDGE, 0.0, 0.0)
                }
                _ => (0.0, 0.0, 0.0, 0.0),
            }
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
    Some(LegendPlan {
        entries,
        title,
        layout,
        controls,
        show_all_width,
        hide_all_width,
        margin_top,
        margin_bottom,
        margin_left,
        margin_right,
    })
}

/// 功能：计算指定区域内的图例布局（`legend_plan_in_area`）。
/// 输入：`plot`、`area`、`entries`、`text_width`、`title_width`。
/// 返回：返回可选值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_plan_in_area` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_plan_in_area` 的实现时请同步检查调用方与回归测试。
pub(crate) fn legend_plan_in_area(
    plot: &Plot,
    area: Rect,
    entries: Vec<(usize, String, Color32)>,
    text_width: f32,
    title_width: Option<f32>,
) -> Option<LegendPlan> {
    if !plot.legend.visible || entries.is_empty() {
        return None;
    }
    let title = plot.legend.title.clone();
    let layout = legend_layout::layout(
        title_width,
        text_width,
        entries.len(),
        plot.legend.orientation == LegendOrientation::Horizontal,
        (area.width() * 0.5).max(120.0),
        (area.height() * 0.5).max(60.0),
    );
    Some(LegendPlan {
        entries,
        title,
        layout,
        controls: false,
        show_all_width: 0.0,
        hide_all_width: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        margin_left: 0.0,
        margin_right: 0.0,
    })
}

/// 功能：计算图例位置（`legend_position`）。
/// 输入：`position`、`bounds`、`area`、`width`、`height`。
/// 返回：返回 `(f32, f32)`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`legend_position` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `legend_position` 的实现时请同步检查调用方与回归测试。
pub(crate) fn legend_position(
    position: LegendPosition,
    bounds: Rect,
    area: Rect,
    width: f32,
    height: f32,
) -> (f32, f32) {
    let (mut x, mut y) = match position {
        LegendPosition::TopLeft => (bounds.min.x + LEGEND_EDGE, area.min.y - LEGEND_GAP - height),
        LegendPosition::Top => (
            bounds.center().x - width * 0.5,
            area.min.y - LEGEND_GAP - height,
        ),
        LegendPosition::TopRight => (
            bounds.max.x - width - LEGEND_EDGE,
            area.min.y - LEGEND_GAP - height,
        ),
        LegendPosition::BottomLeft => (
            bounds.min.x + LEGEND_EDGE,
            area.max.y + BOTTOM_GUTTER + LEGEND_GAP,
        ),
        LegendPosition::Bottom => (
            bounds.center().x - width * 0.5,
            area.max.y + BOTTOM_GUTTER + LEGEND_GAP,
        ),
        LegendPosition::BottomRight => (
            bounds.max.x - width - LEGEND_EDGE,
            area.max.y + BOTTOM_GUTTER + LEGEND_GAP,
        ),
        LegendPosition::Left => (
            area.min.x - LEFT_GUTTER - LEGEND_GAP - width,
            area.center().y - height * 0.5,
        ),
        LegendPosition::Right => (area.max.x + LEGEND_GAP, area.center().y - height * 0.5),
        LegendPosition::InsideTopLeft => (
            area.min.x + INSIDE_LEGEND_EDGE,
            area.min.y + INSIDE_LEGEND_EDGE,
        ),
        LegendPosition::InsideTopRight => (
            area.max.x - width - INSIDE_LEGEND_EDGE,
            area.min.y + INSIDE_LEGEND_EDGE,
        ),
        LegendPosition::InsideBottomLeft => (
            area.min.x + INSIDE_LEGEND_EDGE,
            area.max.y - height - INSIDE_LEGEND_EDGE,
        ),
        LegendPosition::InsideBottomRight => (
            area.max.x - width - INSIDE_LEGEND_EDGE,
            area.max.y - height - INSIDE_LEGEND_EDGE,
        ),
    };
    let min_x = bounds.min.x + LEGEND_BOUNDS_MARGIN;
    let max_x = (bounds.max.x - width - LEGEND_BOUNDS_MARGIN).max(min_x);
    let min_y = bounds.min.y + LEGEND_BOUNDS_MARGIN;
    let max_y = (bounds.max.y - height - LEGEND_BOUNDS_MARGIN).max(min_y);
    x = x.clamp(min_x, max_x);
    y = y.clamp(min_y, max_y);
    (x, y)
}

/// 功能：计算停靠图例的横坐标（`dock_legend_x`）。
/// 输入：`position`、`area`、`width`。
/// 返回：返回 `f32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`dock_legend_x` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `dock_legend_x` 的实现时请同步检查调用方与回归测试。
pub(crate) fn dock_legend_x(position: LegendPosition, area: Rect, width: f32) -> f32 {
    match position {
        LegendPosition::Left => area.min.x - LEFT_GUTTER - LEGEND_GAP - width,
        _ => area.max.x + LEGEND_GAP,
    }
}
