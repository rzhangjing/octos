//! Test harness for the `ew_gis` public API.
//!
//! A case is a small, independently runnable function plus a list of the public
//! APIs it exercises. Cases never abort the whole suite: panics are caught and
//! reported as a failed case, and every check is retained for the UI/CI report.

use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    time::{Duration, Instant},
};

/// High-level test category. Each category is a tab in the desktop test bench.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Point,
    Line,
    Area,
    Rectangle,
    Ellipse,
    Arrow,
    Arc,
    Curve,
    Sector,
    SearchArea,
    Label,
    Icon,
    Document,
    Style,
    Geometry,
    Menu,
    Math,
    Tiles,
    Data,
    Events,
    Performance,
    Viewer,
    Screenshot,
    App,
    Scene,
    Gpu,
}

impl Category {
    /// Every category in display order.
    pub const ALL: [Self; 26] = [
        Self::Point,
        Self::Line,
        Self::Area,
        Self::Rectangle,
        Self::Ellipse,
        Self::Arrow,
        Self::Arc,
        Self::Curve,
        Self::Sector,
        Self::SearchArea,
        Self::Label,
        Self::Icon,
        Self::Document,
        Self::Style,
        Self::Geometry,
        Self::Menu,
        Self::Math,
        Self::Tiles,
        Self::Data,
        Self::Events,
        Self::Performance,
        Self::Viewer,
        Self::Screenshot,
        Self::App,
        Self::Scene,
        Self::Gpu,
    ];

    /// Short label used by the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Point => "点",
            Self::Line => "线",
            Self::Area => "面",
            Self::Rectangle => "矩形",
            Self::Ellipse => "椭圆",
            Self::Arrow => "箭头",
            Self::Arc => "圆弧",
            Self::Curve => "曲线",
            Self::Sector => "扇区",
            Self::SearchArea => "搜索区",
            Self::Label => "标签",
            Self::Icon => "图标",
            Self::Document => "文档",
            Self::Style => "样式",
            Self::Geometry => "几何",
            Self::Menu => "菜单",
            Self::Math => "数学",
            Self::Tiles => "瓦片",
            Self::Data => "数据",
            Self::Events => "事件",
            Self::Performance => "性能",
            Self::Viewer => "查看器",
            Self::Screenshot => "截图",
            Self::App => "配置",
            Self::Scene => "场景",
            Self::Gpu => "GPU",
        }
    }

    /// Longer description for the selected tab.
    pub fn description(self) -> &'static str {
        match self {
            Self::Point => "点元素：位置、尺寸、形状、样式、几何",
            Self::Line => "线元素：折线、宽度、箭头、虚线、顶点",
            Self::Area => "面元素：环、顶点、填充样式、几何",
            Self::Rectangle => "矩形：中心、尺寸、旋转、填充、虚线",
            Self::Ellipse => "椭圆：半轴、旋转、填充、虚线",
            Self::Arrow => "箭头：头部、尾宽、控制点、顶点箭头",
            Self::Arc => "圆弧：圆心、半径、扫角、虚线",
            Self::Curve => "曲线：Bezier/Cardinal/闭合、箭头、路径",
            Self::Sector => "扇区：半径、扫角、填充、环",
            Self::SearchArea => "搜索区：Polygon/Parallel/Sector/Cluster",
            Self::Label => "标签：文本、字体、描边、宽度、行数",
            Self::Icon => "图标：资源索引、尺寸、样式",
            Self::Document => "文档：选择、图层、分组、顺序、复制粘贴、撤销",
            Self::Style => "FillStyle / DashStyle / CommonStyle 全矩阵",
            Self::Geometry => "PlotGeometry、bounds、拾取与几何统计",
            Self::Menu => "MenuContext / Provider / Resolver / Command",
            Self::Math => "经纬度、平面、瓦片、相机与 LOD",
            Self::Tiles => "XYZ/TMS/ArcGIS/WMS URL、程序化瓦片",
            Self::Data => "GeoJSON 导入、GeoJSON 导出与错误路径",
            Self::Events => "ViewerEvent 队列与排空",
            Self::Performance => "批量创建、改样式、平移、几何构建耗时",
            Self::Viewer => "GPU Viewer 创建、视图、渲染、缩放、输入",
            Self::Screenshot => "FrameRgba 校验、PNG 编码",
            Self::App => "Config 默认值与命令行配置",
            Self::Scene => "SceneMode 与场景默认值",
            Self::Gpu => "无头 GPU 上下文、尺寸与 aspect",
        }
    }
}

/// Parameters shared by every case.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Number of elements created by a case.
    pub count: usize,
    /// Number of vertices for line/area/curve-like cases.
    pub vertices: usize,
    /// Seed reserved for future randomized cases.
    pub seed: u64,
    /// Whether fill/style checks are enabled.
    pub fill: bool,
    /// Whether stroke/style checks are enabled.
    pub stroke: bool,
    /// Whether label checks are enabled.
    pub label: bool,
    /// Run the larger (but still bounded) geometry paths.
    pub high_detail: bool,
    /// Per-case textual overrides, e.g. `lon=120.5`.
    pub values: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            count: 4,
            vertices: 6,
            seed: 0x5eed,
            fill: true,
            stroke: true,
            label: true,
            high_detail: false,
            values: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Read an `f64` override, falling back if absent or malformed.
    pub fn f64(&self, key: &str, fallback: f64) -> f64 {
        self.values
            .get(key)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(fallback)
    }

    /// Read an `f32` override.
    pub fn f32(&self, key: &str, fallback: f32) -> f32 {
        self.f64(key, fallback as f64) as f32
    }

    /// Read a `usize` override.
    pub fn usize(&self, key: &str, fallback: usize) -> usize {
        self.values
            .get(key)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(fallback)
    }

    /// Read an RGBA override encoded as `r,g,b,a`.
    pub fn rgba(&self, key: &str, fallback: [f32; 4]) -> [f32; 4] {
        let Some(value) = self.values.get(key) else {
            return fallback;
        };
        let parts: Vec<f32> = value
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        if parts.len() == 4 {
            [parts[0], parts[1], parts[2], parts[3]]
        } else {
            fallback
        }
    }

    /// Read a boolean override (`1/0`, `true/false`, `yes/no`).
    pub fn flag(&self, key: &str, fallback: bool) -> bool {
        match self
            .values
            .get(key)
            .map(|value| value.trim().to_ascii_lowercase())
        {
            Some(value) if value == "1" || value == "true" || value == "yes" => true,
            Some(value) if value == "0" || value == "false" || value == "no" => false,
            _ => fallback,
        }
    }
}

/// One check inside a case.
#[derive(Clone, Debug)]
pub struct Check {
    /// Human-readable assertion name.
    pub name: String,
    /// Whether the assertion passed.
    pub passed: bool,
    /// Extra detail for a failure (or a useful value on success).
    pub detail: Option<String>,
}

/// Accumulates checks for one case.
#[derive(Default, Debug)]
pub struct Run {
    checks: Vec<Check>,
}

impl Run {
    /// Record a boolean check.
    pub fn check(&mut self, name: impl Into<String>, condition: bool) {
        self.checks.push(Check {
            name: name.into(),
            passed: condition,
            detail: None,
        });
    }

    /// Record a boolean check with failure detail.
    pub fn check_with(
        &mut self,
        name: impl Into<String>,
        condition: bool,
        detail: impl Into<String>,
    ) {
        self.checks.push(Check {
            name: name.into(),
            passed: condition,
            detail: Some(detail.into()),
        });
    }

    /// Compare two values.
    pub fn eq<T: PartialEq + std::fmt::Debug>(
        &mut self,
        name: impl Into<String>,
        actual: T,
        expected: T,
    ) {
        let passed = actual == expected;
        self.checks.push(Check {
            name: name.into(),
            passed,
            detail: Some(format!("actual={actual:?}, expected={expected:?}")),
        });
    }

    /// Compare floating point values with an explicit epsilon.
    pub fn close(&mut self, name: impl Into<String>, actual: f64, expected: f64, epsilon: f64) {
        let passed = (actual - expected).abs() <= epsilon;
        self.checks.push(Check {
            name: name.into(),
            passed,
            detail: Some(format!(
                "actual={actual:.9}, expected={expected:.9}, epsilon={epsilon:.9}"
            )),
        });
    }

    /// Append an informational line. Informational lines count as passed checks.
    pub fn note(&mut self, message: impl Into<String>) {
        self.checks.push(Check {
            name: message.into(),
            passed: true,
            detail: None,
        });
    }

    /// Finish the run into an owned result.
    pub fn finish(self) -> CaseResult {
        CaseResult {
            checks: self.checks,
        }
    }
}

/// Result of one case.
#[derive(Clone, Debug)]
pub struct CaseResult {
    /// All checks recorded by the case.
    pub checks: Vec<Check>,
}

impl CaseResult {
    /// Number of passed checks.
    pub fn passed(&self) -> usize {
        self.checks.iter().filter(|check| check.passed).count()
    }

    /// Number of failed checks.
    pub fn failed(&self) -> usize {
        self.checks.iter().filter(|check| !check.passed).count()
    }
}

/// A single public-API test case.
pub struct Case {
    /// Stable id, e.g. `point.position`.
    pub id: &'static str,
    /// Category/tab.
    pub category: Category,
    /// Display name.
    pub name: &'static str,
    /// Public API paths that this case exercises.
    pub apis: &'static [&'static str],
    /// Test body.
    pub run: fn(&Settings) -> CaseResult,
}

impl std::fmt::Debug for Case {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Case")
            .field("id", &self.id)
            .field("category", &self.category)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Execution record for one case.
#[derive(Clone, Debug)]
pub struct CaseOutcome {
    /// Stable case id.
    pub id: &'static str,
    /// Category.
    pub category: Category,
    /// Display name.
    pub name: &'static str,
    /// API paths exercised by the case.
    pub apis: &'static [&'static str],
    /// Checks; empty when the case panicked before recording anything.
    pub result: CaseResult,
    /// Wall-clock duration.
    pub duration: Duration,
    /// Panic payload if the case panicked.
    pub panic: Option<String>,
}

impl CaseOutcome {
    /// Whether every check passed and there was no panic.
    pub fn ok(&self) -> bool {
        self.panic.is_none() && self.result.failed() == 0 && !self.result.checks.is_empty()
    }

    /// Number of passed checks.
    pub fn passed(&self) -> usize {
        self.result.passed()
    }

    /// Number of failed checks.
    pub fn failed(&self) -> usize {
        self.result.failed() + usize::from(self.panic.is_some())
    }
}

/// Aggregate report.
#[derive(Clone, Debug, Default)]
pub struct SuiteReport {
    /// Outcomes in execution order.
    pub outcomes: Vec<CaseOutcome>,
}

impl SuiteReport {
    /// Total passed checks.
    pub fn passed(&self) -> usize {
        self.outcomes.iter().map(CaseOutcome::passed).sum()
    }

    /// Total failed checks.
    pub fn failed(&self) -> usize {
        self.outcomes.iter().map(CaseOutcome::failed).sum()
    }

    /// Cases that passed.
    pub fn passed_cases(&self) -> usize {
        self.outcomes.iter().filter(|outcome| outcome.ok()).count()
    }

    /// Cases that failed.
    pub fn failed_cases(&self) -> usize {
        self.outcomes.iter().filter(|outcome| !outcome.ok()).count()
    }

    /// All outcomes for one category.
    pub fn category(&self, category: Category) -> impl Iterator<Item = &CaseOutcome> {
        self.outcomes
            .iter()
            .filter(move |outcome| outcome.category == category)
    }
}

/// Run one case, converting a panic into a failed outcome.
pub fn run_case(case: &Case, settings: &Settings) -> CaseOutcome {
    let started = Instant::now();
    let result = catch_unwind(AssertUnwindSafe(|| (case.run)(settings)));
    let duration = started.elapsed();
    match result {
        Ok(result) => CaseOutcome {
            id: case.id,
            category: case.category,
            name: case.name,
            apis: case.apis,
            result,
            duration,
            panic: None,
        },
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_owned());
            CaseOutcome {
                id: case.id,
                category: case.category,
                name: case.name,
                apis: case.apis,
                result: CaseResult { checks: Vec::new() },
                duration,
                panic: Some(message),
            }
        }
    }
}

/// Run every registered case.
pub fn run_all(settings: &Settings) -> SuiteReport {
    let cases = crate::all_cases();
    SuiteReport {
        outcomes: cases.iter().map(|case| run_case(case, settings)).collect(),
    }
}

/// Run cases for one category.
pub fn run_category(category: Category, settings: &Settings) -> SuiteReport {
    let cases = crate::all_cases();
    SuiteReport {
        outcomes: cases
            .iter()
            .filter(|case| case.category == category)
            .map(|case| run_case(case, settings))
            .collect(),
    }
}

/// Convenience used by command-line/CI callers.
pub fn assert_all(settings: &Settings) -> Result<SuiteReport, SuiteReport> {
    let report = run_all(settings);
    if report.failed() == 0 && report.failed_cases() == 0 {
        Ok(report)
    } else {
        Err(report)
    }
}
