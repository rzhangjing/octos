//! 图表层的可配置参数。
//!
//! 算法参数仍由 `AfLamConfig` 管理；本配置只覆盖图表宿主、页面实例池、
//! 虚拟化和数据查询的运行时参数。

use chart_core::{ChartError, ChartTheme};
use serde::{Deserialize, Serialize};

fn default_chart_pool_size() -> usize {
    16
}

fn default_max_visible_charts() -> usize {
    16
}

fn default_max_points_per_chart() -> usize {
    50_000
}

fn default_chart_height() -> f32 {
    320.0
}

fn default_timeout_ms() -> u64 {
    10_000
}

fn default_cache_entries() -> usize {
    128
}

/// 图表运行时配置。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartConfig {
    /// 可复用的 ECharts 实例池大小。
    #[serde(default = "default_chart_pool_size")]
    pub chart_pool_size: usize,
    /// 同时可见的图表数量上限。
    #[serde(default = "default_max_visible_charts")]
    pub max_visible_charts: usize,
    /// 单图最大数据点数。
    #[serde(default = "default_max_points_per_chart")]
    pub max_points_per_chart: usize,
    /// 默认图表高度，逻辑像素。
    #[serde(default = "default_chart_height")]
    pub chart_height: f32,
    /// WebView 初始化超时，毫秒。
    #[serde(default = "default_timeout_ms")]
    pub webview_init_timeout_ms: u64,
    /// 数据查询超时，毫秒。
    #[serde(default = "default_timeout_ms")]
    pub data_query_timeout_ms: u64,
    /// 数据缓存条目数。
    #[serde(default = "default_cache_entries")]
    pub cache_entries: usize,
    /// 默认主题。
    #[serde(default)]
    pub default_theme: ChartTheme,
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            chart_pool_size: default_chart_pool_size(),
            max_visible_charts: default_max_visible_charts(),
            max_points_per_chart: default_max_points_per_chart(),
            chart_height: default_chart_height(),
            webview_init_timeout_ms: default_timeout_ms(),
            data_query_timeout_ms: default_timeout_ms(),
            cache_entries: default_cache_entries(),
            default_theme: ChartTheme::Auto,
        }
    }
}

impl ChartConfig {
    /// 校验配置。
    pub fn validate(&self) -> Result<(), ChartError> {
        if self.chart_pool_size == 0 {
            return Err(ChartError::InvalidId(
                "chart_pool_size must be positive".into(),
            ));
        }
        if self.max_visible_charts == 0 {
            return Err(ChartError::InvalidId(
                "max_visible_charts must be positive".into(),
            ));
        }
        if self.max_visible_charts > self.chart_pool_size {
            return Err(ChartError::InvalidId(
                "max_visible_charts must not exceed chart_pool_size".into(),
            ));
        }
        if self.max_points_per_chart == 0 {
            return Err(ChartError::InvalidId(
                "max_points_per_chart must be positive".into(),
            ));
        }
        if !self.chart_height.is_finite() || self.chart_height <= 0.0 {
            return Err(ChartError::InvalidId(
                "chart_height must be positive".into(),
            ));
        }
        if self.webview_init_timeout_ms == 0 || self.data_query_timeout_ms == 0 {
            return Err(ChartError::InvalidId("timeouts must be positive".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        assert!(ChartConfig::default().validate().is_ok());
    }

    #[test]
    fn visible_charts_cannot_exceed_pool() {
        let config = ChartConfig {
            chart_pool_size: 4,
            max_visible_charts: 8,
            ..ChartConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_roundtrips_through_json() {
        let config = ChartConfig::default();
        let encoded = serde_json::to_string(&config).unwrap();
        let decoded: ChartConfig = serde_json::from_str(&encoded).unwrap();
        assert_eq!(config, decoded);
    }
}
