//! ECharts option 构造。
//!
//! 这里只生成 ECharts 官方 option JSON，不包装或替代 ECharts API。
//! 页面收到 option 后会直接调用 `setOption`。

pub mod presets;

pub use presets::{bar_chart, base_option, line_chart, pie_chart, scatter_chart};
