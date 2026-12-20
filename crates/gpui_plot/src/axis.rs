//! 坐标轴配置与刻度计算。

use std::sync::Arc;

/// 坐标值格式化函数。
pub type AxisFormatter = Arc<dyn Fn(f64) -> String + Send + Sync>;

/// 坐标轴配置。
pub struct Axis {
    label: Option<String>,
    ticks: usize,
    grid: bool,
    formatter: Option<AxisFormatter>,
}

impl Default for Axis {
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
    pub fn linear() -> Self {
        Self::default()
    }

    /// 轴标题。
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 刻度数量。
    pub fn ticks(mut self, ticks: usize) -> Self {
        self.ticks = ticks.max(2);
        self
    }

    /// 是否显示网格。
    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    /// 设置刻度格式化函数。
    pub fn formatter(mut self, formatter: impl Fn(f64) -> String + Send + Sync + 'static) -> Self {
        self.formatter = Some(Arc::new(formatter));
        self
    }

    /// 轴标题。
    pub fn title(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// 刻度数量。
    pub fn tick_count(&self) -> usize {
        self.ticks
    }

    /// 是否显示网格。
    pub fn show_grid(&self) -> bool {
        self.grid
    }

    pub(crate) fn format(&self, value: f64) -> String {
        self.formatter
            .as_ref()
            .map(|formatter| formatter(value))
            .unwrap_or_else(|| format!("{value:.1}"))
    }
}

/// 为线性范围产生均匀刻度。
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
