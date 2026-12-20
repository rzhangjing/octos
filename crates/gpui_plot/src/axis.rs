//! 坐标轴配置与刻度计算。

use std::sync::Arc;

/// 坐标值格式化函数。
pub type AxisFormatter = Arc<dyn Fn(f64) -> String>;

/// 坐标轴配置。
pub struct Axis {
    label: Option<String>,
    ticks: usize,
    grid: bool,
    formatter: Option<AxisFormatter>,
}

impl Default for Axis {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`default` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `default` 的实现时请同步检查调用方与回归测试。
    fn default() -> Self {
        Self {
            label: None,
            ticks: 5,
            grid: true,
            formatter: None,
        }
    }
}

impl Axis {
    /// 线性坐标轴。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`linear` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `linear` 的实现时请同步检查调用方与回归测试。
    pub fn linear() -> Self {
        Self::default()
    }

    /// 轴标题。
    /// 输入：`self`、`label`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`label` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `label` 的实现时请同步检查调用方与回归测试。
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 刻度数量。
    /// 输入：`self`、`ticks`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`ticks` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `ticks` 的实现时请同步检查调用方与回归测试。
    pub fn ticks(mut self, ticks: usize) -> Self {
        self.ticks = ticks.max(2);
        self
    }

    /// 是否显示网格。
    /// 输入：`self`、`grid`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`grid` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `grid` 的实现时请同步检查调用方与回归测试。
    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    /// 设置刻度格式化函数。
    /// 输入：`self`、`formatter`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`formatter` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `formatter` 的实现时请同步检查调用方与回归测试。
    pub fn formatter(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.formatter = Some(Arc::new(formatter));
        self
    }

    /// 轴标题。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`title` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `title` 的实现时请同步检查调用方与回归测试。
    pub fn title(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// 刻度数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`tick_count` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `tick_count` 的实现时请同步检查调用方与回归测试。
    pub fn tick_count(&self) -> usize {
        self.ticks
    }

    /// 是否显示网格。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`show_grid` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `show_grid` 的实现时请同步检查调用方与回归测试。
    pub fn show_grid(&self) -> bool {
        self.grid
    }

    /// 功能：处理 format 相关逻辑（`format`）。
    /// 输入：`self`、`value`。
    /// 返回：返回 `String`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`format` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `format` 的实现时请同步检查调用方与回归测试。
    pub(crate) fn format(&self, value: f64) -> String {
        self.formatter
            .as_ref()
            .map(|formatter| formatter(value))
            .unwrap_or_else(|| format!("{value:.1}"))
    }
}

/// 为线性范围产生均匀刻度。
/// 输入：`min`、`max`、`count`。
/// 返回：返回 `Vec<f64>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`ticks` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `ticks` 的实现时请同步检查调用方与回归测试。
pub(crate) fn ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !min.is_finite() || !max.is_finite() || max <= min || count == 0 {
        return vec![min];
    }
    let count = count.max(1);
    (0..=count)
        .map(|index| min + (max - min) * index as f64 / count as f64)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `axis_getters_reflect_builders` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `axis_getters_reflect_builders` 对应的行为路径。
    /// 备注：调整 `axis_getters_reflect_builders` 的断言时请保持测试意图一致。
    #[test]
    fn axis_getters_reflect_builders() {
        let axis = Axis::linear().label("X").ticks(4).grid(false);
        assert_eq!(axis.title(), Some("X"));
        assert_eq!(axis.tick_count(), 4);
        assert!(!axis.show_grid());
        let default = Axis::default();
        assert_eq!(default.title(), None);
        assert_eq!(default.tick_count(), 5);
        assert!(default.show_grid());
    }
}
