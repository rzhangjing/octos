//! 选中数据点高亮图层。

use std::sync::Arc;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds, data_table::DataTable, item::PlotItem, selection::Selection,
    shape::PlotShape, transform::PlotTransform,
};

/// 在已有坐标系中高亮选中的 X/Y 数据点。
pub struct SelectionHighlight {
    table: Arc<DataTable>,
    x: String,
    y: String,
    selection: Selection,
    color: Color32,
    radius: f32,
}

impl SelectionHighlight {
    /// 创建选择高亮图层。
    /// 输入：`table`、`x`、`y`、`selection`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(
        table: impl Into<Arc<DataTable>>,
        x: impl Into<String>,
        y: impl Into<String>,
        selection: Selection,
    ) -> Self {
        Self {
            table: table.into(),
            x: x.into(),
            y: y.into(),
            selection,
            color: Color32::from_rgb(244, 135, 113),
            radius: 4.0,
        }
    }

    /// 设置高亮颜色。
    /// 输入：`self`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 设置高亮半径。
    /// 输入：`self`、`radius`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl PlotItem for SelectionHighlight {
    /// 功能：返回颜色（`color`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    /// 功能：范围（`bounds`）。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    /// 功能：形状集合（`shapes`）。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let Some(x) = self.table.f64(&self.x) else {
            return;
        };
        let Some(y) = self.table.f64(&self.y) else {
            return;
        };
        for index in self.selection.indices() {
            let (Some(x), Some(y)) = (x.get(*index).copied(), y.get(*index).copied()) else {
                continue;
            };
            if !(x.is_finite() && y.is_finite()) {
                continue;
            }
            shapes.push(PlotShape::Circle {
                center: transform.position_from_point(crate::PlotPoint::new(x, y)),
                radius: self.radius,
                fill: self.color,
                stroke: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnRole, PlotBounds};
    use emath::{Rect, pos2, vec2};

    /// 功能：验证 `highlight_draws_selected_points` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn highlight_draws_selected_points() {
        let table = Arc::new(
            DataTable::new("Data")
                .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
                .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y),
        );
        let selection = Selection::from_indices([0, 2]);
        let item = SelectionHighlight::new(table, "X", "Y", selection);
        let transform = PlotTransform::new(
            PlotBounds::new(0.0, 2.0, 0.0, 3.0),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)),
        );
        let mut shapes = Vec::new();
        item.shapes(&transform, &mut shapes);
        assert_eq!(shapes.len(), 2);
    }
}
