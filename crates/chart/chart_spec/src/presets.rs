//! 常见图表的标准 ECharts option 预设。

use chart_core::EChartsOption;
use serde_json::{Value, json};

/// 创建一个通用的 ECharts option 基础结构。
pub fn base_option(title: &str) -> EChartsOption {
    json!({
        "animation": false,
        "title": { "text": title },
        "tooltip": { "trigger": "axis" },
        "legend": { "type": "scroll" },
        "grid": {
            "left": 48,
            "right": 24,
            "top": 56,
            "bottom": 40,
            "containLabel": true
        },
        "xAxis": { "type": "category", "data": [] },
        "yAxis": { "type": "value" },
        "series": []
    })
}

/// 折线图 option。
pub fn line_chart(title: &str, categories: &[String], series: Vec<Value>) -> EChartsOption {
    let mut option = base_option(title);
    option["xAxis"]["data"] = json!(categories);
    option["series"] = Value::Array(
        series
            .into_iter()
            .map(|series| {
                let mut value = series;
                value["type"] = json!("line");
                value
            })
            .collect(),
    );
    option
}

/// 柱状图 option。
pub fn bar_chart(title: &str, categories: &[String], series: Vec<Value>) -> EChartsOption {
    let mut option = base_option(title);
    option["xAxis"]["data"] = json!(categories);
    option["series"] = Value::Array(
        series
            .into_iter()
            .map(|series| {
                let mut value = series;
                value["type"] = json!("bar");
                value
            })
            .collect(),
    );
    option
}

/// 散点图 option。
pub fn scatter_chart(title: &str, series: Vec<Value>) -> EChartsOption {
    let mut option = base_option(title);
    option["xAxis"] = json!({ "type": "value" });
    option["yAxis"] = json!({ "type": "value" });
    option["tooltip"] = json!({ "trigger": "item" });
    option["series"] = Value::Array(
        series
            .into_iter()
            .map(|series| {
                let mut value = series;
                value["type"] = json!("scatter");
                value
            })
            .collect(),
    );
    option
}

/// 饼图 option。
pub fn pie_chart(title: &str, data: Value) -> EChartsOption {
    json!({
        "animation": false,
        "title": { "text": title },
        "tooltip": { "trigger": "item" },
        "legend": { "type": "scroll" },
        "series": [{
            "type": "pie",
            "radius": ["35%", "68%"],
            "data": data
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_option_uses_standard_echarts_fields() {
        let option = line_chart(
            "速度",
            &["0".into(), "1".into()],
            vec![json!({"name": "目标1", "data": [10, 20]})],
        );
        assert_eq!(option["series"][0]["type"], "line");
        assert_eq!(option["xAxis"]["data"][1], "1");
        assert_eq!(option["animation"], false);
    }

    #[test]
    fn scatter_option_uses_value_axes() {
        let option = scatter_chart(
            "散点",
            vec![json!({"name": "目标1", "data": [[1, 2], [3, 4]]})],
        );
        assert_eq!(option["series"][0]["type"], "scatter");
        assert_eq!(option["xAxis"]["type"], "value");
    }
}
