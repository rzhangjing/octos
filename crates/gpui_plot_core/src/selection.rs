//! 数据选择模型。

use crate::{bounds::PlotBounds, data_table::DataTable};

/// 行索引选择。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    indices: Vec<usize>,
}

impl Selection {
    /// 创建空选择。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self::default()
    }

    /// 使用行索引创建选择。
    /// 输入：`indices`。
    /// 返回：返回当前类型实例。
    /// 行为：从输入来源构造当前类型。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn from_indices(indices: impl IntoIterator<Item = usize>) -> Self {
        let mut selection = Self::new();
        for index in indices {
            selection.add(index);
        }
        selection
    }

    /// 添加一个行索引。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add(&mut self, index: usize) -> bool {
        if self.indices.contains(&index) {
            return false;
        }
        self.indices.push(index);
        true
    }

    /// 移除一个行索引。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove(&mut self, index: usize) -> bool {
        let Some(position) = self.indices.iter().position(|value| *value == index) else {
            return false;
        };
        self.indices.remove(position);
        true
    }

    /// 清空选择。
    /// 输入：`self`。
    /// 返回：无返回值。
    /// 行为：清空对应状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn clear(&mut self) {
        self.indices.clear();
    }

    /// 是否包含某个行索引。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn contains(&self, index: usize) -> bool {
        self.indices.contains(&index)
    }

    /// 是否为空。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// 选择数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn len(&self) -> usize {
        self.indices.len()
    }

    /// 选择的行索引。
    /// 输入：`self`。
    /// 返回：返回 `&[usize]`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn indices(&self) -> &[usize] {
        &self.indices
    }
}

impl DataTable {
    /// 按选择遮罩提取数据表。
    /// 输入：`self`、`selection`。
    /// 返回：返回 `DataTable`。
    /// 行为：选择匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn select(&self, selection: &Selection) -> DataTable {
        let mask = (0..self.len())
            .map(|index| selection.contains(index))
            .collect::<Vec<_>>();
        self.clone().mask(mask).filtered_by_mask()
    }

    /// 按 X/Y 数据范围生成行选择。
    /// 输入：`self`、`x_column`、`y_column`、`bounds`。
    /// 返回：返回 `Selection`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn selection_in_bounds(
        &self,
        x_column: &str,
        y_column: &str,
        bounds: PlotBounds,
    ) -> Selection {
        let Some(x) = self.f64(x_column) else {
            return Selection::new();
        };
        let Some(y) = self.f64(y_column) else {
            return Selection::new();
        };
        let count = x.len().min(y.len());
        let mut selection = Selection::new();
        for index in 0..count {
            if !(x[index].is_finite() && y[index].is_finite()) {
                continue;
            }
            if bounds.contains(crate::PlotPoint::new(x[index], y[index])) {
                selection.add(index);
            }
        }
        selection
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_table::ColumnRole;

    /// 功能：验证 `selection_keeps_unique_indices` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn selection_keeps_unique_indices() {
        let mut selection = Selection::new();
        assert!(selection.add(2));
        assert!(!selection.add(2));
        assert!(selection.add(0));
        assert_eq!(selection.len(), 2);
        assert!(selection.contains(0));
        assert!(!selection.contains(1));
    }

    /// 功能：验证 `table_select_masks_rows` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn table_select_masks_rows() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 4.0, 6.0], ColumnRole::Y);
        let selection = Selection::from_indices([0, 2]);
        let selected = table.select(&selection);
        assert_eq!(selected.len(), 2);
        assert_eq!(selected.f64("X"), Some(&[0.0, 2.0][..]));
        assert_eq!(selected.f64("Y"), Some(&[2.0, 6.0][..]));
    }

    /// 功能：验证 `selection_in_bounds_picks_points` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn selection_in_bounds_picks_points() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::Y);
        let selection =
            table.selection_in_bounds("X", "Y", crate::PlotBounds::new(0.5, 2.5, 0.5, 2.5));
        assert_eq!(selection.indices(), &[1, 2]);
    }
}
