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
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 设置高亮半径。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl PlotItem for SelectionHighlight {
    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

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
