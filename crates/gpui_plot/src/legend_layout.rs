//! 图例排版：外侧位置会占用绘图区布局空间，条目自动换行/换列。

pub(crate) const FONT_SIZE: f32 = 11.0;
pub(crate) const ROW_HEIGHT: f32 = 17.0;
pub(crate) const PADDING: f32 = 7.0;
pub(crate) const SWATCH: f32 = 10.0;
pub(crate) const GAP: f32 = 6.0;
pub(crate) const ENTRY_GAP: f32 = 12.0;
pub(crate) const TITLE_GAP: f32 = 2.0;
pub(crate) const SCROLLBAR_WIDTH: f32 = 8.0;
pub(crate) const CONTROL_FONT_SIZE: f32 = 10.0;
pub(crate) const BUTTON_PADDING: f32 = 6.0;
pub(crate) const BUTTON_GAP: f32 = 6.0;
pub(crate) const BUTTON_HEIGHT: f32 = 17.0;
pub(crate) const HEADER_GAP: f32 = 8.0;
pub(crate) const SHOW_ALL_LABEL: &str = "全部显示";
pub(crate) const HIDE_ALL_LABEL: &str = "全部隐藏";

#[derive(Clone, Debug)]
pub(crate) struct LegendLayout {
    pub width: f32,
    pub height: f32,
    pub title_height: f32,
    pub entry_width: f32,
    pub horizontal: bool,
    /// 水平排列时每一项是行；垂直排列时每一项是列。
    pub cells: Vec<Vec<usize>>,
}

/// 功能：布局（`layout`）。
/// 输入：`header_width`、`text_width`、`entry_count`、`horizontal`、`max_width`、`max_height`。
/// 返回：返回 `LegendLayout`。
/// 行为：根据当前尺寸和配置计算布局。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`layout` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `layout` 的实现时请同步检查调用方与回归测试。
pub(crate) fn layout(
    header_width: Option<f32>,
    text_width: f32,
    entry_count: usize,
    horizontal: bool,
    max_width: f32,
    max_height: f32,
) -> LegendLayout {
    let entry_width = SWATCH + GAP + text_width;
    let header_width = header_width.unwrap_or(0.0);
    let title_height = if header_width > 0.0 {
        ROW_HEIGHT + TITLE_GAP
    } else {
        0.0
    };
    let max_width = max_width.max(PADDING * 2.0 + entry_width);
    let max_height = max_height.max(PADDING * 2.0 + title_height + ROW_HEIGHT);
    let available_width = (max_width - PADDING * 2.0).max(entry_width);
    let available_height = (max_height - PADDING * 2.0 - title_height).max(ROW_HEIGHT);

    let mut cells = Vec::new();
    if horizontal {
        let per_row =
            (((available_width + ENTRY_GAP) / (entry_width + ENTRY_GAP)).floor() as usize).max(1);
        let mut row = Vec::new();
        for index in 0..entry_count {
            row.push(index);
            if row.len() >= per_row {
                cells.push(std::mem::take(&mut row));
            }
        }
        if !row.is_empty() {
            cells.push(row);
        }
    } else {
        let per_column = ((available_height / ROW_HEIGHT).floor() as usize).max(1);
        let mut column = Vec::new();
        for index in 0..entry_count {
            column.push(index);
            if column.len() >= per_column {
                cells.push(std::mem::take(&mut column));
            }
        }
        if !column.is_empty() {
            cells.push(column);
        }
    }

    let span = if horizontal {
        cells.len() as f32
    } else {
        cells.iter().map(Vec::len).max().unwrap_or(0) as f32
    };
    let columns = if horizontal {
        cells.iter().map(Vec::len).max().unwrap_or(0)
    } else {
        cells.len()
    };
    let width = (PADDING * 2.0
        + columns as f32 * entry_width
        + columns.saturating_sub(1) as f32 * ENTRY_GAP)
        .max(PADDING * 2.0 + header_width);
    let height = PADDING * 2.0 + title_height + span * ROW_HEIGHT;
    LegendLayout {
        width,
        height,
        title_height,
        entry_width,
        horizontal,
        cells,
    }
}

/// 功能：停靠（`dock`）。
/// 输入：`header_width`、`entry_count`、`panel_width`。
/// 返回：返回 `LegendLayout`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`dock` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `dock` 的实现时请同步检查调用方与回归测试。
pub(crate) fn dock(
    header_width: Option<f32>,
    entry_count: usize,
    panel_width: f32,
) -> LegendLayout {
    let header_width = header_width.unwrap_or(0.0);
    let title_height = if header_width > 0.0 {
        ROW_HEIGHT + TITLE_GAP
    } else {
        0.0
    };
    let width = panel_width
        .max(PADDING * 2.0 + SWATCH + GAP + 1.0)
        .max(PADDING * 2.0 + header_width);
    let entry_width = (width - PADDING * 2.0).max(0.0);
    let height = PADDING * 2.0 + title_height + entry_count as f32 * ROW_HEIGHT;
    let cells = if entry_count == 0 {
        Vec::new()
    } else {
        vec![(0..entry_count).collect()]
    };
    LegendLayout {
        width,
        height,
        title_height,
        entry_width,
        horizontal: false,
        cells,
    }
}

/// 功能：计算滚动条滑块高度（`scrollbar_thumb_height`）。
/// 输入：`viewport_height`、`content_height`。
/// 返回：返回 `f32`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`scrollbar_thumb_height` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `scrollbar_thumb_height` 的实现时请同步检查调用方与回归测试。
pub(crate) fn scrollbar_thumb_height(viewport_height: f32, content_height: f32) -> f32 {
    if viewport_height <= 0.0 {
        return 0.0;
    }
    let min_thumb = 16.0_f32.min(viewport_height);
    (viewport_height * viewport_height / content_height.max(1.0)).clamp(min_thumb, viewport_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `horizontal_legend_wraps_into_rows` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `horizontal_legend_wraps_into_rows` 对应的行为路径。
    /// 备注：调整 `horizontal_legend_wraps_into_rows` 的断言时请保持测试意图一致。
    #[test]
    fn horizontal_legend_wraps_into_rows() {
        let layout = layout(None, 40.0, 5, true, 160.0, 200.0);
        assert_eq!(
            layout.cells.iter().map(Vec::len).collect::<Vec<_>>(),
            vec![2, 2, 1]
        );
        assert!(layout.width <= 160.0);
        assert!(layout.height > PADDING * 2.0 + ROW_HEIGHT);
    }

    /// 功能：验证 `vertical_legend_wraps_into_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `vertical_legend_wraps_into_columns` 对应的行为路径。
    /// 备注：调整 `vertical_legend_wraps_into_columns` 的断言时请保持测试意图一致。
    #[test]
    fn vertical_legend_wraps_into_columns() {
        let layout = layout(Some(20.0), 40.0, 5, false, 240.0, 90.0);
        assert_eq!(layout.cells.len(), 2);
        assert!(layout.width > layout.entry_width);
        assert!(layout.height <= 90.0);
        assert!(layout.title_height > 0.0);
    }

    /// 功能：验证 `dock_legend_uses_single_scrollable_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `dock_legend_uses_single_scrollable_column` 对应的行为路径。
    /// 备注：调整 `dock_legend_uses_single_scrollable_column` 的断言时请保持测试意图一致。
    #[test]
    fn dock_legend_uses_single_scrollable_column() {
        let layout = dock(Some(100.0), 40, 140.0);
        assert_eq!(layout.cells.len(), 1);
        assert_eq!(layout.cells[0].len(), 40);
        assert_eq!(layout.width, 140.0);
        assert!(layout.height > 40.0 * ROW_HEIGHT);
    }

    /// 功能：验证 `scrollbar_thumb_is_safe_for_tiny_viewports` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `scrollbar_thumb_is_safe_for_tiny_viewports` 对应的行为路径。
    /// 备注：调整 `scrollbar_thumb_is_safe_for_tiny_viewports` 的断言时请保持测试意图一致。
    #[test]
    fn scrollbar_thumb_is_safe_for_tiny_viewports() {
        assert_eq!(scrollbar_thumb_height(1.0, 100.0), 1.0);
        assert_eq!(scrollbar_thumb_height(8.0, 100.0), 8.0);
        assert_eq!(scrollbar_thumb_height(0.0, 100.0), 0.0);
        let height = scrollbar_thumb_height(100.0, 1000.0);
        assert!((16.0..=100.0).contains(&height));
    }
}
