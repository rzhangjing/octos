//! 图表数据查询与适配。
//!
//! 当前阶段不处理百万点传输；数据以结构化 JSON 值提供给 ECharts。
//! 后续进入二进制通道时，查询接口和缓存边界仍保持不变。

use std::collections::BTreeMap;

use chart_core::ChartError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 图表数据查询请求。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartDataRequest {
    /// 数据集标识。
    pub dataset: String,
    /// 时间范围 `[start, end]`；为空表示全范围。
    #[serde(default)]
    pub time_range: Option<(f64, f64)>,
    /// 最大返回点数。
    pub max_points: usize,
}

/// 图表数据查询结果。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartDataResponse {
    /// 返回行；每行是 ECharts 可消费的 JSON 值。
    pub rows: Vec<Value>,
    /// 过滤前总行数。
    pub total: usize,
}

/// 数据源抽象。
pub trait ChartDataSource {
    /// 执行一次图表查询。
    fn query(&self, request: &ChartDataRequest) -> Result<ChartDataResponse, ChartError>;
}

/// 内存数据源，适合测试和中小规模图表。
#[derive(Clone, Debug, Default)]
pub struct MemoryChartDataSource {
    datasets: BTreeMap<String, Vec<Value>>,
}

impl MemoryChartDataSource {
    /// 创建空数据源。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册或替换一个数据集。
    pub fn insert(&mut self, dataset: impl Into<String>, rows: Vec<Value>) {
        self.datasets.insert(dataset.into(), rows);
    }

    /// 数据集数量。
    pub fn dataset_count(&self) -> usize {
        self.datasets.len()
    }
}

impl ChartDataSource for MemoryChartDataSource {
    fn query(&self, request: &ChartDataRequest) -> Result<ChartDataResponse, ChartError> {
        let rows = self
            .datasets
            .get(&request.dataset)
            .cloned()
            .ok_or_else(|| ChartError::NotFound(request.dataset.clone()))?;
        let total = rows.len();
        let rows = rows
            .into_iter()
            .filter(|row| {
                let Some((start, end)) = request.time_range else {
                    return true;
                };
                row.get("time")
                    .and_then(Value::as_f64)
                    .is_some_and(|time| time >= start && time <= end)
            })
            .take(request.max_points)
            .collect();
        Ok(ChartDataResponse { rows, total })
    }
}

/// 把查询结果编码成 JSON 文本。
pub fn encode_response(response: &ChartDataResponse) -> Result<String, ChartError> {
    Ok(serde_json::to_string(response)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn memory_source_filters_time_and_limit() {
        let mut source = MemoryChartDataSource::new();
        source.insert(
            "targets",
            vec![
                json!({"time": 0.0, "x": 1.0}),
                json!({"time": 1.0, "x": 2.0}),
                json!({"time": 2.0, "x": 3.0}),
            ],
        );
        let response = source
            .query(&ChartDataRequest {
                dataset: "targets".into(),
                time_range: Some((0.5, 2.0)),
                max_points: 1,
            })
            .unwrap();
        assert_eq!(response.total, 3);
        assert_eq!(response.rows.len(), 1);
        assert_eq!(response.rows[0]["time"], 1.0);
    }

    #[test]
    fn missing_dataset_is_an_error() {
        let source = MemoryChartDataSource::new();
        let error = source
            .query(&ChartDataRequest {
                dataset: "missing".into(),
                time_range: None,
                max_points: 10,
            })
            .unwrap_err();
        assert!(matches!(error, ChartError::NotFound(_)));
    }
}
