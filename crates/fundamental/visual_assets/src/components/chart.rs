use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Data-chart variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChartVariant {
    /// Filled area trend.
    Area,
    /// Vertical bars.
    Bars,
    /// Ring gauge.
    Gauge,
    /// KPI metric matrix.
    KpiGrid,
    /// Waveform / spectrum line.
    Waveform,
}

impl ChartVariant {
    /// Every implemented chart variant.
    pub const ALL: [Self; 5] = [
        Self::Area,
        Self::Bars,
        Self::Gauge,
        Self::KpiGrid,
        Self::Waveform,
    ];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Area => "chart-area",
            Self::Bars => "chart-bars",
            Self::Gauge => "chart-gauge",
            Self::KpiGrid => "chart-kpi-grid",
            Self::Waveform => "chart-waveform",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Area => "趋势面积图",
            Self::Bars => "柱状图",
            Self::Gauge => "环形仪表",
            Self::KpiGrid => "指标组",
            Self::Waveform => "频谱波形",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Area => "折线与面积填充，显示趋势",
            Self::Bars => "分组或排行柱形",
            Self::Gauge => "环形百分比仪表",
            Self::KpiGrid => "高密度 KPI 指标矩阵",
            Self::Waveform => "实时频谱或波形",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::Area => "dv-chart--area",
            Self::Bars => "dv-chart--bars",
            Self::Gauge => "dv-chart--gauge",
            Self::KpiGrid => "dv-chart--kpi-grid",
            Self::Waveform => "dv-chart--waveform",
        }
    }
}

/// A single KPI cell used by [`ChartVariant::KpiGrid`].
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Metric {
    /// Metric label.
    pub label: String,
    /// Formatted metric value.
    pub value: String,
    /// Unit text.
    pub unit: String,
    /// Trend or status text.
    pub trend: String,
}

impl Metric {
    /// Create a metric cell.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            unit: String::new(),
            trend: String::new(),
        }
    }

    /// Set the metric unit.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Set the trend text.
    pub fn trend(mut self, trend: impl Into<String>) -> Self {
        self.trend = trend.into();
        self
    }
}

/// A data chart or KPI matrix.
#[derive(Clone, Debug)]
pub struct Chart {
    /// Visual variant.
    pub variant: ChartVariant,
    /// Optional chart title.
    pub title: String,
    /// Optional chart subtitle.
    pub subtitle: String,
    /// Numeric series for line, bar and waveform charts.
    pub series: Vec<f64>,
    /// Optional labels for the series.
    pub labels: Vec<String>,
    /// Percent value for the gauge chart.
    pub value: f64,
    /// Gauge unit text.
    pub unit: String,
    /// Cells for the KPI matrix.
    pub metrics: Vec<Metric>,
}

impl Chart {
    /// Create a chart with deterministic sample data for its variant.
    pub fn new(variant: ChartVariant) -> Self {
        let series = match variant {
            ChartVariant::Area => vec![28.0, 42.0, 36.0, 58.0, 50.0, 72.0, 64.0, 83.0],
            ChartVariant::Bars => vec![42.0, 68.0, 55.0, 80.0, 62.0, 74.0],
            ChartVariant::Gauge | ChartVariant::KpiGrid => Vec::new(),
            ChartVariant::Waveform => vec![
                0.34, 0.62, 0.48, 0.82, 0.39, 0.71, 0.31, 0.58, 0.76, 0.43, 0.66, 0.37,
            ],
        };
        let metrics = vec![
            Metric::new("今日接入", "12,840").unit("台").trend("+4.2%"),
            Metric::new("平均响应", "142").unit("ms").trend("-18ms"),
            Metric::new("在线率", "99.96").unit("%").trend("稳定"),
            Metric::new("告警", "3").unit("条").trend("已处理 2"),
        ];
        Self {
            variant,
            title: String::new(),
            subtitle: String::new(),
            series,
            labels: Vec::new(),
            value: 72.5,
            unit: "%".to_owned(),
            metrics,
        }
    }

    /// Set the chart title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the chart subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Replace the numeric series.
    pub fn series(mut self, series: impl IntoIterator<Item = f64>) -> Self {
        self.series = series.into_iter().collect();
        self
    }

    /// Replace the x-axis labels.
    pub fn labels(mut self, labels: Vec<String>) -> Self {
        self.labels = labels;
        self
    }

    /// Set the gauge value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Set the gauge unit.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Replace the KPI cells.
    pub fn metrics(mut self, metrics: Vec<Metric>) -> Self {
        self.metrics = metrics;
        self
    }

    /// Render the chart as an HTML fragment.
    pub fn render(&self) -> String {
        let title = escape_html(&self.title);
        let subtitle = escape_html(&self.subtitle);
        let caption = if title.is_empty() && subtitle.is_empty() {
            String::new()
        } else {
            let title_html = if title.is_empty() {
                String::new()
            } else {
                format!("<span class=\"dv-chart__title\">{title}</span>")
            };
            let subtitle_html = if subtitle.is_empty() {
                String::new()
            } else {
                format!("<span class=\"dv-chart__subtitle\">{subtitle}</span>")
            };
            format!(
                "<figcaption class=\"dv-chart__caption\">{title_html}{subtitle_html}</figcaption>"
            )
        };
        let aria = if title.is_empty() {
            self.variant.label().to_owned()
        } else {
            title
        };
        let role = if self.variant == ChartVariant::KpiGrid {
            "group"
        } else {
            "img"
        };
        let content = match self.variant {
            ChartVariant::Area => self.render_area(),
            ChartVariant::Bars => self.render_bars(),
            ChartVariant::Gauge => self.render_gauge(),
            ChartVariant::KpiGrid => self.render_kpi_grid(),
            ChartVariant::Waveform => self.render_waveform(),
        };
        format!(
            "<figure class=\"dv-chart {}\" data-variant=\"{}\" role=\"{role}\" aria-label=\"{aria}\">{caption}<div class=\"dv-chart__canvas\">{content}</div></figure>",
            self.variant.css_class(),
            self.variant.id(),
        )
    }

    fn render_area(&self) -> String {
        let points = plot_points(&self.series);
        let line = line_path(&points);
        let area = area_path(&points);
        format!(
            "<svg viewBox=\"0 0 100 40\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{}<path class=\"dv-chart__area\" d=\"{area}\"/><path class=\"dv-chart__line\" d=\"{line}\"/>{}</svg>",
            grid_lines(),
            point_dots(&points),
        )
    }

    fn render_bars(&self) -> String {
        let values = finite_series(&self.series);
        let max = values.iter().copied().fold(0.0_f64, f64::max);
        let max = if max > 0.0 { max } else { 1.0 };
        let count = values.len().max(1) as f64;
        let gap = 2.0;
        let width = (100.0 - gap * (count + 1.0)) / count;
        let mut bars = String::new();
        for (index, value) in values.iter().enumerate() {
            let ratio = (value / max).clamp(0.0, 1.0);
            let height = ratio * 34.0;
            let x = gap + index as f64 * (width + gap);
            let y = 38.0 - height;
            let _ = write!(
                bars,
                "<rect class=\"dv-chart__bar\" x=\"{x:.2}\" y=\"{y:.2}\" width=\"{width:.2}\" height=\"{height:.2}\" rx=\"0.8\"/>"
            );
        }
        format!(
            "<svg viewBox=\"0 0 100 40\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{}{bars}</svg>",
            grid_lines()
        )
    }

    fn render_gauge(&self) -> String {
        let value = if self.value.is_finite() {
            self.value.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let unit = escape_html(&self.unit);
        format!(
            "<svg viewBox=\"0 0 100 100\" aria-hidden=\"true\"><circle class=\"dv-chart__gauge-track\" cx=\"50\" cy=\"50\" r=\"36\"/><circle class=\"dv-chart__gauge-value\" cx=\"50\" cy=\"50\" r=\"36\" pathLength=\"100\" stroke-dasharray=\"{value:.2} 100\" transform=\"rotate(-90 50 50)\"/><text class=\"dv-chart__gauge-number\" x=\"50\" y=\"55\">{value:.0}</text><text class=\"dv-chart__gauge-unit\" x=\"50\" y=\"67\">{unit}</text></svg>"
        )
    }

    fn render_waveform(&self) -> String {
        let values = finite_series(&self.series);
        let average = if values.is_empty() {
            0.5
        } else {
            values.iter().sum::<f64>() / values.len() as f64
        };
        let amplitude = average.clamp(0.1, 1.0);
        let mut points = Vec::with_capacity(49);
        for index in 0..=48 {
            let t = index as f64 / 48.0;
            let wave = (t * std::f64::consts::TAU * 2.5).sin() * 0.62
                + (t * std::f64::consts::TAU * 5.3).sin() * 0.24;
            let x = t * 100.0;
            let y = 20.0 - wave * amplitude * 14.0;
            points.push((x, y));
        }
        let path = line_path(&points);
        format!(
            "<svg viewBox=\"0 0 100 40\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{}<path class=\"dv-chart__line\" d=\"{path}\"/></svg>",
            grid_lines()
        )
    }

    fn render_kpi_grid(&self) -> String {
        let mut cells = String::new();
        for metric in &self.metrics {
            let label = escape_html(&metric.label);
            let value = escape_html(&metric.value);
            let unit = escape_html(&metric.unit);
            let trend = escape_html(&metric.trend);
            let _ = write!(
                cells,
                "<div class=\"dv-kpi\"><span class=\"dv-kpi__label\">{label}</span><div class=\"dv-kpi__reading\"><strong class=\"dv-kpi__value\">{value}</strong><span class=\"dv-kpi__unit\">{unit}</span></div><span class=\"dv-kpi__trend\">{trend}</span></div>"
            );
        }
        format!("<div class=\"dv-kpi-grid\" role=\"list\">{cells}</div>")
    }
}

fn finite_series(series: &[f64]) -> Vec<f64> {
    if series.is_empty() {
        return Vec::new();
    }
    series
        .iter()
        .map(|value| if value.is_finite() { *value } else { 0.0 })
        .collect()
}

fn plot_points(series: &[f64]) -> Vec<(f64, f64)> {
    let values = finite_series(series);
    if values.is_empty() {
        return vec![(0.0, 38.0), (100.0, 38.0)];
    }
    let minimum = values.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let range = maximum - minimum;
    let count = values.len();
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let x = if count == 1 {
                50.0
            } else {
                index as f64 / (count - 1) as f64 * 100.0
            };
            let normalized = if range.abs() < f64::EPSILON {
                0.5
            } else {
                (value - minimum) / range
            };
            (x, 38.0 - normalized.clamp(0.0, 1.0) * 34.0)
        })
        .collect()
}

fn line_path(points: &[(f64, f64)]) -> String {
    let mut path = String::new();
    for (index, (x, y)) in points.iter().enumerate() {
        if index == 0 {
            let _ = write!(path, "M{x:.2} {y:.2}");
        } else {
            let _ = write!(path, "L{x:.2} {y:.2}");
        }
    }
    path
}

fn area_path(points: &[(f64, f64)]) -> String {
    if points.is_empty() {
        return String::new();
    }
    let mut path = line_path(points);
    let last_x = points.last().map(|point| point.0).unwrap_or(100.0);
    let _ = write!(path, "L{last_x:.2} 38.00L0.00 38.00Z");
    path
}

fn grid_lines() -> &'static str {
    "<g class=\"dv-chart__grid\"><line x1=\"0\" y1=\"4\" x2=\"100\" y2=\"4\"/><line x1=\"0\" y1=\"12\" x2=\"100\" y2=\"12\"/><line x1=\"0\" y1=\"20\" x2=\"100\" y2=\"20\"/><line x1=\"0\" y1=\"28\" x2=\"100\" y2=\"28\"/><line x1=\"0\" y1=\"38\" x2=\"100\" y2=\"38\"/></g>"
}

fn point_dots(points: &[(f64, f64)]) -> String {
    let Some((x, y)) = points.last() else {
        return String::new();
    };
    format!("<circle class=\"dv-chart__dot\" cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"1.1\"/>")
}
