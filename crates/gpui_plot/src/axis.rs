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

    pub(crate) fn title(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub(crate) fn tick_count(&self) -> usize {
        self.ticks
    }

    pub(crate) fn show_grid(&self) -> bool {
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
