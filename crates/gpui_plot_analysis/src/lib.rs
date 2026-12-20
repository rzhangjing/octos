#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! Origin 风格的分析基础：统计、曲线拟合、信号处理。
//!
//! 不依赖 GPUI；后续图表可以把这些结果作为 DataPlot 数据源。

pub mod fit;
pub mod image;
pub mod signal;
pub mod stats;
