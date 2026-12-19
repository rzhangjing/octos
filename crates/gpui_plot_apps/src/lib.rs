//! OriginPro App 框架。
//!
//! 提供 App 注册、上下文、运行结果以及内置的分析 App。

use gpui_plot_analysis::{fit, image as image_ops, signal, stats};
use gpui_plot_core::Project;

/// App 运行结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppResult {
    /// App 标识。
    pub app_id: String,
    /// 结果标题。
    pub title: String,
    /// 结果文本。
    pub text: String,
}

/// App 运行上下文。
pub struct AppContext {
    /// 当前项目。
    pub project: Project,
    /// 结果集合。
    pub results: Vec<AppResult>,
}

impl AppContext {
    /// 创建上下文。
    pub fn new(project: Project) -> Self {
        Self {
            project,
            results: Vec::new(),
        }
    }

    /// 添加一个结果。
    pub fn push_result(
        &mut self,
        app_id: impl Into<String>,
        title: impl Into<String>,
        text: String,
    ) {
        self.results.push(AppResult {
            app_id: app_id.into(),
            title: title.into(),
            text,
        });
    }
}

/// 可在项目上运行的 App。
pub trait App {
    /// 稳定标识。
    fn id(&self) -> &str;
    /// 显示名称。
    fn name(&self) -> &str;
    /// 说明。
    fn description(&self) -> &str {
        ""
    }
    /// 执行 App。
    fn run(&mut self, context: &mut AppContext) -> Result<(), String>;
}

/// App 注册表。
#[derive(Default)]
pub struct AppRegistry {
    apps: Vec<Box<dyn App>>,
}

impl AppRegistry {
    /// 创建空注册表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建带内置 App 的注册表。
    pub fn with_builtins() -> Self {
        let mut registry = Self::new();
        registry.register(DescriptiveStatisticsApp::new());
        registry.register(LinearFitApp::new());
        registry.register(PeakAnalysisApp::new());
        registry.register(GaussianFitApp::new());
        registry.register(LorentzianFitApp::new());
        registry.register(CorrelationApp::new());
        registry.register(CdfApp::new());
        registry.register(BoxStatsApp::new());
        registry.register(HistogramApp::new());
        registry.register(SkewnessKurtosisApp::new());
        registry.register(OneWayAnovaApp::new());
        registry.register(TwoSampleTTestApp::new());
        registry.register(PairedTTestApp::new());
        registry.register(MannWhitneyApp::new());
        registry.register(KruskalWallisApp::new());
        registry.register(WilcoxonSignedRankApp::new());
        registry.register(CpkApp::new());
        registry.register(PolynomialFitApp::new());
        registry.register(FftApp::new());
        registry.register(MovingAverageApp::new());
        registry.register(OutlierApp::new());
        registry.register(FftLowPassApp::new());
        registry.register(StandardizeApp::new());
        registry.register(NormalizeApp::new());
        registry.register(GrayscaleImageApp::new());
        registry.register(ThresholdImageApp::new());
        registry.register(SobelImageApp::new());
        registry.register(InvertImageApp::new());
        registry.register(BlurImageApp::new());
        registry.register(MedianImageApp::new());
        registry.register(EqualizeImageApp::new());
        registry
    }

    /// 注册 App。
    pub fn register(&mut self, app: impl App + 'static) {
        self.apps.push(Box::new(app));
    }

    /// 列出 App。
    pub fn apps(&self) -> &[Box<dyn App>] {
        &self.apps
    }

    /// 按 ID 执行 App。
    pub fn run(&mut self, id: &str, context: &mut AppContext) -> Result<(), String> {
        let app = self
            .apps
            .iter_mut()
            .find(|app| app.id() == id)
            .ok_or_else(|| format!("app not found: {id}"))?;
        app.run(context)
    }
}

/// 图像灰度化 App。
pub struct GrayscaleImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
}

impl GrayscaleImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for GrayscaleImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for GrayscaleImageApp {
    fn id(&self) -> &str {
        "builtin.image-grayscale"
    }

    fn name(&self) -> &str {
        "Image Grayscale"
    }

    fn description(&self) -> &str {
        "图像灰度化"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::grayscale(&image);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像阈值化 App。
pub struct ThresholdImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 阈值。
    pub level: u8,
}

impl ThresholdImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            level: 128,
        }
    }
}

impl Default for ThresholdImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ThresholdImageApp {
    fn id(&self) -> &str {
        "builtin.image-threshold"
    }

    fn name(&self) -> &str {
        "Image Threshold"
    }

    fn description(&self) -> &str {
        "图像二值化"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::threshold(&image, self.level);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像 Sobel 边缘检测 App。
pub struct SobelImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
}

impl SobelImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for SobelImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SobelImageApp {
    fn id(&self) -> &str {
        "builtin.image-sobel"
    }

    fn name(&self) -> &str {
        "Image Sobel"
    }

    fn description(&self) -> &str {
        "Sobel 边缘检测"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::sobel(&image);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像反色 App。
pub struct InvertImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
}

impl InvertImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for InvertImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for InvertImageApp {
    fn id(&self) -> &str {
        "builtin.image-invert"
    }

    fn name(&self) -> &str {
        "Image Invert"
    }

    fn description(&self) -> &str {
        "图像反色"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::invert(&image);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像 Box Blur App。
pub struct BlurImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 模糊半径。
    pub radius: usize,
}

impl BlurImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            radius: 1,
        }
    }
}

impl Default for BlurImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BlurImageApp {
    fn id(&self) -> &str {
        "builtin.image-blur"
    }

    fn name(&self) -> &str {
        "Image Blur"
    }

    fn description(&self) -> &str {
        "Box Blur"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::box_blur(&image, self.radius);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像中值滤波 App。
pub struct MedianImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 滤波半径。
    pub radius: usize,
}

impl MedianImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            radius: 1,
        }
    }
}

impl Default for MedianImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for MedianImageApp {
    fn id(&self) -> &str {
        "builtin.image-median"
    }

    fn name(&self) -> &str {
        "Image Median"
    }

    fn description(&self) -> &str {
        "中值滤波"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::median_filter(&image, self.radius);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像直方图均衡 App。
pub struct EqualizeImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
}

impl EqualizeImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for EqualizeImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for EqualizeImageApp {
    fn id(&self) -> &str {
        "builtin.image-equalize"
    }

    fn name(&self) -> &str {
        "Image Equalize"
    }

    fn description(&self) -> &str {
        "直方图均衡"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let result = image_ops::equalize_histogram(&image);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 峰值分析 App。
pub struct PeakAnalysisApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 最低峰值。
    pub min_height: f64,
    /// 峰值最小间距。
    pub min_distance: usize,
}

impl PeakAnalysisApp {
    /// 创建峰值分析 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            min_height: 0.0,
            min_distance: 3,
        }
    }
}

impl Default for PeakAnalysisApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PeakAnalysisApp {
    fn id(&self) -> &str {
        "builtin.peak-analysis"
    }

    fn name(&self) -> &str {
        "Peak Analysis"
    }

    fn description(&self) -> &str {
        "查找局部峰值"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let peaks = signal::find_peaks(values, self.min_height, self.min_distance);
        let mut text = format!("Peaks: {}\n", peaks.len());
        for index in peaks {
            text.push_str(&format!("  [{index}] = {:.6}\n", values[index]));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 高斯峰拟合 App。
pub struct GaussianFitApp {
    /// 工作簿。
    pub workbook: String,
    /// 工作表。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl GaussianFitApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
        }
    }
}

impl Default for GaussianFitApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for GaussianFitApp {
    fn id(&self) -> &str {
        "builtin.gaussian-fit"
    }

    fn name(&self) -> &str {
        "Gaussian Fit"
    }

    fn description(&self) -> &str {
        "高斯峰拟合"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        run_peak_fit(
            context,
            &self.workbook,
            &self.worksheet,
            &self.x,
            &self.y,
            true,
        )
    }
}

/// Lorentzian 峰拟合 App。
pub struct LorentzianFitApp {
    /// 工作簿。
    pub workbook: String,
    /// 工作表。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl LorentzianFitApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
        }
    }
}

impl Default for LorentzianFitApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LorentzianFitApp {
    fn id(&self) -> &str {
        "builtin.lorentzian-fit"
    }

    fn name(&self) -> &str {
        "Lorentzian Fit"
    }

    fn description(&self) -> &str {
        "Lorentzian 峰拟合"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        run_peak_fit(
            context,
            &self.workbook,
            &self.worksheet,
            &self.x,
            &self.y,
            false,
        )
    }
}

fn run_peak_fit(
    context: &mut AppContext,
    workbook: &str,
    worksheet: &str,
    x_column: &str,
    y_column: &str,
    gaussian: bool,
) -> Result<(), String> {
    let table = find_table(&context.project, workbook, worksheet)?;
    let x = table
        .f64(x_column)
        .ok_or_else(|| format!("column not found: {x_column}"))?;
    let y = table
        .f64(y_column)
        .ok_or_else(|| format!("column not found: {y_column}"))?;
    let fit = if gaussian {
        fit::gaussian(x, y)
    } else {
        fit::lorentzian(x, y)
    }
    .ok_or_else(|| "peak fit failed".to_string())?;
    let text = format!(
        "amplitude = {:.6}\ncenter = {:.6}\nwidth = {:.6}\nbaseline = {:.6}\nR² = {:.6}",
        fit.params[0], fit.params[1], fit.params[2], fit.params[3], fit.r_squared
    );
    context.push_result(
        context_app_id(gaussian),
        if gaussian {
            "Gaussian Fit"
        } else {
            "Lorentzian Fit"
        },
        text,
    );
    Ok(())
}

fn context_app_id(gaussian: bool) -> &'static str {
    if gaussian {
        "builtin.gaussian-fit"
    } else {
        "builtin.lorentzian-fit"
    }
}

/// 批处理任务。
pub struct BatchJob {
    /// 任务名称。
    pub name: String,
    /// 项目。
    pub project: Project,
    /// 要执行的 App ID。
    pub apps: Vec<String>,
}

impl BatchJob {
    /// 创建批处理任务。
    pub fn new(
        name: impl Into<String>,
        project: Project,
        apps: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            name: name.into(),
            project,
            apps: apps.into_iter().collect(),
        }
    }
}

/// 批处理结果。
#[derive(Clone, Debug)]
pub struct BatchResult {
    /// 任务名称。
    pub name: String,
    /// 各 App 结果。
    pub results: Vec<AppResult>,
    /// 失败信息。
    pub error: Option<String>,
}

impl BatchResult {
    /// 将批处理结果导出为 CSV 行（不含表头）。
    pub fn to_csv(&self) -> String {
        let mut output = String::new();
        for result in &self.results {
            output.push_str(&format!(
                "{},{},{},{}\n",
                escape_csv(&self.name),
                escape_csv(&result.app_id),
                escape_csv(&result.title),
                escape_csv(&result.text),
            ));
        }
        if let Some(error) = &self.error {
            output.push_str(&format!(
                "{},,,{}\n",
                escape_csv(&self.name),
                escape_csv(error)
            ));
        }
        output
    }
}

/// 批处理执行器。
#[derive(Default)]
pub struct BatchRunner {
    jobs: Vec<BatchJob>,
}

impl BatchRunner {
    /// 创建批处理执行器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加任务。
    pub fn add_job(mut self, job: BatchJob) -> Self {
        self.jobs.push(job);
        self
    }

    /// 执行所有任务。
    pub fn run(&mut self, registry: &mut AppRegistry) -> Vec<BatchResult> {
        self.jobs
            .iter()
            .map(|job| {
                let mut context = AppContext::new(job.project.clone());
                let mut error = None;
                for app in &job.apps {
                    if let Err(err) = registry.run(app, &mut context) {
                        error = Some(err);
                        break;
                    }
                }
                BatchResult {
                    name: job.name.clone(),
                    results: context.results,
                    error,
                }
            })
            .collect()
    }

    /// 执行所有任务并导出为 CSV。
    pub fn run_to_csv(&mut self, registry: &mut AppRegistry) -> String {
        let mut output = String::from("job,app_id,title,text\n");
        for result in self.run(registry) {
            output.push_str(&result.to_csv());
        }
        output
    }
}

fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// 描述性统计 App。
pub struct DescriptiveStatisticsApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 列名称。
    pub column: String,
}

impl DescriptiveStatisticsApp {
    /// 创建默认 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for DescriptiveStatisticsApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for DescriptiveStatisticsApp {
    fn id(&self) -> &str {
        "builtin.descriptive-statistics"
    }

    fn name(&self) -> &str {
        "Descriptive Statistics"
    }

    fn description(&self) -> &str {
        "计算均值、中位数、标准差和分位数"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let result = stats::describe(values).ok_or_else(|| "no finite data".to_string())?;
        let text = format!(
            "N = {}\nMean = {:.6}\nMedian = {:.6}\nStdDev = {:.6}\nQ1 = {:.6}\nQ3 = {:.6}",
            result.count,
            result.mean,
            result.median,
            result.std_dev,
            stats::quantile(values, 0.25).unwrap_or(f64::NAN),
            stats::quantile(values, 0.75).unwrap_or(f64::NAN),
        );
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 线性拟合 App。
pub struct LinearFitApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

/// Pearson 相关 App。
pub struct CorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl CorrelationApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
        }
    }
}

impl Default for CorrelationApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CorrelationApp {
    fn id(&self) -> &str {
        "builtin.correlation"
    }

    fn name(&self) -> &str {
        "Correlation"
    }

    fn description(&self) -> &str {
        "计算 Pearson 相关系数与协方差"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let r = stats::correlation(x, y).ok_or_else(|| "correlation failed".to_string())?;
        let covariance = stats::covariance(x, y).ok_or_else(|| "covariance failed".to_string())?;
        let text = format!("r = {:.6}\ncovariance = {:.6}", r, covariance);
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 经验 CDF 摘要 App。
pub struct CdfApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl CdfApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for CdfApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CdfApp {
    fn id(&self) -> &str {
        "builtin.cdf"
    }

    fn name(&self) -> &str {
        "CDF"
    }

    fn description(&self) -> &str {
        "经验累积分布摘要"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let count = values.iter().filter(|value| value.is_finite()).count();
        let median = stats::quantile(values, 0.5).ok_or("CDF failed")?;
        let p90 = stats::quantile(values, 0.9).ok_or("CDF failed")?;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {count}\nP50 = {median:.6}\nP90 = {p90:.6}"),
        );
        Ok(())
    }
}

/// 箱体统计 App。
pub struct BoxStatsApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl BoxStatsApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for BoxStatsApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BoxStatsApp {
    fn id(&self) -> &str {
        "builtin.box-stats"
    }

    fn name(&self) -> &str {
        "Box Statistics"
    }

    fn description(&self) -> &str {
        "计算 Q1 / Median / Q3 / IQR"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let q1 = stats::quantile(values, 0.25).ok_or("box statistics failed")?;
        let median = stats::quantile(values, 0.5).ok_or("box statistics failed")?;
        let q3 = stats::quantile(values, 0.75).ok_or("box statistics failed")?;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "Q1 = {q1:.6}\nMedian = {median:.6}\nQ3 = {q3:.6}\nIQR = {:.6}",
                q3 - q1
            ),
        );
        Ok(())
    }
}

/// 直方图摘要 App。
pub struct HistogramApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 分箱数。
    pub bins: usize,
}

impl HistogramApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            bins: 8,
        }
    }
}

impl Default for HistogramApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for HistogramApp {
    fn id(&self) -> &str {
        "builtin.histogram"
    }

    fn name(&self) -> &str {
        "Histogram"
    }

    fn description(&self) -> &str {
        "计算直方图分箱计数"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let bins = self.bins.max(1);
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let min = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let max = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !min.is_finite() || !max.is_finite() {
            return Err("histogram requires finite data".into());
        }
        let span = if max > min { max - min } else { 1.0 };
        let mut counts = vec![0usize; bins];
        for value in finite {
            let index = (((value - min) / span) * bins as f64)
                .floor()
                .clamp(0.0, (bins - 1) as f64) as usize;
            counts[index] += 1;
        }
        let mut text = format!("min = {min:.6}\nmax = {max:.6}\n");
        for (index, count) in counts.iter().enumerate() {
            let start = min + span * index as f64 / bins as f64;
            let end = min + span * (index + 1) as f64 / bins as f64;
            text.push_str(&format!("[{start:.3}, {end:.3}) = {count}\n"));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 偏度 / 峰度 App。
pub struct SkewnessKurtosisApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl SkewnessKurtosisApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for SkewnessKurtosisApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SkewnessKurtosisApp {
    fn id(&self) -> &str {
        "builtin.skewness-kurtosis"
    }

    fn name(&self) -> &str {
        "Skewness / Kurtosis"
    }

    fn description(&self) -> &str {
        "计算偏度与峰度"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = values.len();
        if n < 2 {
            return Err("skewness/kurtosis requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / n as f64;
        let std_dev = variance.sqrt();
        if std_dev <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let skewness = values
            .iter()
            .map(|value| ((value - mean) / std_dev).powi(3))
            .sum::<f64>()
            / n as f64;
        let kurtosis = values
            .iter()
            .map(|value| ((value - mean) / std_dev).powi(4))
            .sum::<f64>()
            / n as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nskewness = {skewness:.6}\nexcess kurtosis = {:.6}",
                kurtosis - 3.0
            ),
        );
        Ok(())
    }
}

/// 单因素方差分析 App。
pub struct OneWayAnovaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl OneWayAnovaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
        }
    }
}

impl Default for OneWayAnovaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for OneWayAnovaApp {
    fn id(&self) -> &str {
        "builtin.one-way-anova"
    }

    fn name(&self) -> &str {
        "One-Way ANOVA"
    }

    fn description(&self) -> &str {
        "单因素方差分析 F 值"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let groups = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let count = groups.len().min(values.len());
        let mut buckets: Vec<(String, Vec<f64>)> = Vec::new();
        for index in 0..count {
            let value = values[index];
            if !value.is_finite() {
                continue;
            }
            let group = groups[index].clone();
            if let Some((_, bucket)) = buckets.iter_mut().find(|(name, _)| *name == group) {
                bucket.push(value);
            } else {
                buckets.push((group, vec![value]));
            }
        }
        if buckets.len() < 2 {
            return Err("ANOVA requires at least two groups".into());
        }
        let total_count = buckets
            .iter()
            .map(|(_, values)| values.len())
            .sum::<usize>();
        let grand_mean = buckets
            .iter()
            .flat_map(|(_, values)| values.iter().copied())
            .sum::<f64>()
            / total_count as f64;
        let mut between = 0.0_f64;
        let mut within = 0.0_f64;
        for (_, values) in &buckets {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            between += values.len() as f64 * (mean - grand_mean).powi(2);
            within += values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>();
        }
        let df_between = (buckets.len() - 1) as f64;
        let df_within = (total_count - buckets.len()) as f64;
        if df_within <= 0.0 || within <= 0.0 {
            return Err("ANOVA within-group variance is zero".into());
        }
        let f = (between / df_between) / (within / df_within);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nn = {total_count}\nSS between = {between:.6}\nSS within = {within:.6}\nF = {f:.6}",
                buckets.len()
            ),
        );
        Ok(())
    }
}

/// 双样本 t 检验 App。
pub struct TwoSampleTTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl TwoSampleTTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
        }
    }
}

impl Default for TwoSampleTTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for TwoSampleTTestApp {
    fn id(&self) -> &str {
        "builtin.two-sample-t"
    }

    fn name(&self) -> &str {
        "Two-Sample t-Test"
    }

    fn description(&self) -> &str {
        "Welch 双样本 t 检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let groups = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let count = groups.len().min(values.len());
        let mut buckets: Vec<(String, Vec<f64>)> = Vec::new();
        for index in 0..count {
            let value = values[index];
            if !value.is_finite() {
                continue;
            }
            let group = groups[index].clone();
            if let Some((_, bucket)) = buckets.iter_mut().find(|(name, _)| *name == group) {
                bucket.push(value);
            } else {
                buckets.push((group, vec![value]));
            }
        }
        if buckets.len() != 2 {
            return Err("two-sample t-test requires exactly two groups".into());
        }
        let (_, a) = &buckets[0];
        let (_, b) = &buckets[1];
        if a.len() < 2 || b.len() < 2 {
            return Err("each group needs at least two values".into());
        }
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        let variance = |values: &[f64]| {
            let mean = mean(values);
            values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / (values.len() - 1) as f64
        };
        let mean_a = mean(a);
        let mean_b = mean(b);
        let var_a = variance(a);
        let var_b = variance(b);
        let n_a = a.len() as f64;
        let n_b = b.len() as f64;
        let se = (var_a / n_a + var_b / n_b).sqrt();
        if se <= 0.0 {
            return Err("standard error is zero".into());
        }
        let t = (mean_a - mean_b) / se;
        let numerator = (var_a / n_a + var_b / n_b).powi(2);
        let denominator = (var_a / n_a).powi(2) / (n_a - 1.0) + (var_b / n_b).powi(2) / (n_b - 1.0);
        let df = numerator / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n1 = {}, n2 = {}\nmean1 = {mean_a:.6}\nmean2 = {mean_b:.6}\nt = {t:.6}\ndf = {df:.6}",
                a.len(),
                b.len()
            ),
        );
        Ok(())
    }
}

/// 配对 t 检验 App。
pub struct PairedTTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl PairedTTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            first: "X".into(),
            second: "Y".into(),
        }
    }
}

impl Default for PairedTTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PairedTTestApp {
    fn id(&self) -> &str {
        "builtin.paired-t"
    }

    fn name(&self) -> &str {
        "Paired t-Test"
    }

    fn description(&self) -> &str {
        "配对样本 t 检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.first)
            .ok_or_else(|| format!("column not found: {}", self.first))?;
        let second = table
            .f64(&self.second)
            .ok_or_else(|| format!("column not found: {}", self.second))?;
        let differences = first
            .iter()
            .zip(second.iter())
            .map(|(a, b)| a - b)
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = differences.len();
        if n < 2 {
            return Err("paired t-test requires at least two pairs".into());
        }
        let mean = differences.iter().sum::<f64>() / n as f64;
        let variance = differences
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let t = mean / (sd / (n as f64).sqrt());
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean difference = {mean:.6}\nsd = {sd:.6}\nt = {t:.6}\ndf = {}",
                n - 1
            ),
        );
        Ok(())
    }
}

/// Mann-Whitney U 检验 App。
pub struct MannWhitneyApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl MannWhitneyApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
        }
    }
}

impl Default for MannWhitneyApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for MannWhitneyApp {
    fn id(&self) -> &str {
        "builtin.mann-whitney"
    }

    fn name(&self) -> &str {
        "Mann-Whitney U"
    }

    fn description(&self) -> &str {
        "Mann-Whitney U 秩和检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let labels = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut samples = labels
            .into_iter()
            .zip(values.iter().copied())
            .filter(|(_, value)| value.is_finite())
            .collect::<Vec<_>>();
        if samples.is_empty() {
            return Err("no data".into());
        }
        samples.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut groups = Vec::new();
        for (label, _) in &samples {
            if !groups.contains(label) {
                groups.push(label.clone());
                if groups.len() > 2 {
                    return Err("Mann-Whitney requires exactly two groups".into());
                }
            }
        }
        if groups.len() != 2 {
            return Err("Mann-Whitney requires exactly two groups".into());
        }
        let (first, second) = (groups[0].clone(), groups[1].clone());
        let n1 = samples.iter().filter(|(label, _)| *label == first).count() as f64;
        let n2 = samples.iter().filter(|(label, _)| *label == second).count() as f64;
        if n1 < 2.0 || n2 < 2.0 {
            return Err("each group needs at least two values".into());
        }
        let mut rank_sum_first = 0.0_f64;
        let mut index = 0usize;
        while index < samples.len() {
            let mut end = index + 1;
            while end < samples.len() && samples[end].1 == samples[index].1 {
                end += 1;
            }
            let average_rank = (index + 1 + end) as f64 / 2.0;
            for sample in &samples[index..end] {
                if sample.0 == first {
                    rank_sum_first += average_rank;
                }
            }
            index = end;
        }
        let u1 = rank_sum_first - n1 * (n1 + 1.0) / 2.0;
        let u2 = n1 * n2 - u1;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n1 = {n1}, n2 = {n2}\nU1 = {u1:.6}\nU2 = {u2:.6}\nU = {:.6}",
                u1.min(u2)
            ),
        );
        Ok(())
    }
}

/// Kruskal-Wallis 检验 App。
pub struct KruskalWallisApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl KruskalWallisApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
        }
    }
}

impl Default for KruskalWallisApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KruskalWallisApp {
    fn id(&self) -> &str {
        "builtin.kruskal-wallis"
    }

    fn name(&self) -> &str {
        "Kruskal-Wallis"
    }

    fn description(&self) -> &str {
        "Kruskal-Wallis 非参数检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let group_column = table
            .columns
            .iter()
            .find(|column| column.name == self.group)
            .ok_or_else(|| format!("column not found: {}", self.group))?;
        let labels = group_column
            .values
            .as_strings()
            .ok_or_else(|| format!("group column is not text: {}", self.group))?
            .to_vec();
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut samples = labels
            .into_iter()
            .zip(values.iter().copied())
            .filter(|(_, value)| value.is_finite())
            .collect::<Vec<_>>();
        if samples.is_empty() {
            return Err("no data".into());
        }
        samples.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut groups = Vec::new();
        for (label, _) in &samples {
            if !groups.contains(label) {
                groups.push(label.clone());
            }
        }
        if groups.len() < 2 {
            return Err("Kruskal-Wallis requires at least two groups".into());
        }
        let n = samples.len() as f64;
        let mut rank_sums = vec![0.0_f64; groups.len()];
        let mut counts = vec![0usize; groups.len()];
        let mut index = 0usize;
        while index < samples.len() {
            let mut end = index + 1;
            while end < samples.len() && samples[end].1 == samples[index].1 {
                end += 1;
            }
            let average_rank = (index + 1 + end) as f64 / 2.0;
            for (label, _) in &samples[index..end] {
                if let Some(group_index) = groups.iter().position(|group| group == label) {
                    rank_sums[group_index] += average_rank;
                    counts[group_index] += 1;
                }
            }
            index = end;
        }
        let sum = rank_sums
            .iter()
            .zip(counts.iter())
            .map(|(rank_sum, count)| rank_sum.powi(2) / *count as f64)
            .sum::<f64>();
        let h = 12.0 / (n * (n + 1.0)) * sum - 3.0 * (n + 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nn = {n}\nH = {h:.6}\ndf = {}",
                groups.len(),
                groups.len() - 1
            ),
        );
        Ok(())
    }
}

/// Wilcoxon 符号秩检验 App。
pub struct WilcoxonSignedRankApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl WilcoxonSignedRankApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            first: "X".into(),
            second: "Y".into(),
        }
    }
}

impl Default for WilcoxonSignedRankApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for WilcoxonSignedRankApp {
    fn id(&self) -> &str {
        "builtin.wilcoxon"
    }

    fn name(&self) -> &str {
        "Wilcoxon Signed-Rank"
    }

    fn description(&self) -> &str {
        "Wilcoxon 符号秩检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.first)
            .ok_or_else(|| format!("column not found: {}", self.first))?;
        let second = table
            .f64(&self.second)
            .ok_or_else(|| format!("column not found: {}", self.second))?;
        let mut differences = first
            .iter()
            .zip(second.iter())
            .map(|(a, b)| a - b)
            .filter(|value| value.is_finite() && *value != 0.0)
            .collect::<Vec<_>>();
        if differences.is_empty() {
            return Err("Wilcoxon requires non-zero differences".into());
        }
        differences.sort_by(|a, b| {
            a.abs()
                .partial_cmp(&b.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut positive = 0.0_f64;
        let mut negative = 0.0_f64;
        let mut index = 0usize;
        while index < differences.len() {
            let mut end = index + 1;
            while end < differences.len() && differences[end].abs() == differences[index].abs() {
                end += 1;
            }
            let average_rank = (index + 1 + end) as f64 / 2.0;
            for difference in &differences[index..end] {
                if *difference > 0.0 {
                    positive += average_rank;
                } else {
                    negative += average_rank;
                }
            }
            index = end;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nW+ = {positive:.6}\nW- = {negative:.6}\nW = {:.6}",
                differences.len(),
                positive.min(negative)
            ),
        );
        Ok(())
    }
}

/// 过程能力 Cpk App。
pub struct CpkApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 规格下限。
    pub lower: f64,
    /// 规格上限。
    pub upper: f64,
}

impl CpkApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            lower: 0.0,
            upper: 1.0,
        }
    }
}

impl Default for CpkApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CpkApp {
    fn id(&self) -> &str {
        "builtin.cpk"
    }

    fn name(&self) -> &str {
        "Process Capability"
    }

    fn description(&self) -> &str {
        "计算 Cp / Cpk"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if values.len() < 2 {
            return Err("Cpk requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (values.len() - 1) as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let cp = (self.upper - self.lower) / (6.0 * sd);
        let cpk = ((self.upper - mean) / (3.0 * sd)).min((mean - self.lower) / (3.0 * sd));
        context.push_result(
            self.id(),
            self.name(),
            format!("mean = {mean:.6}\nsd = {sd:.6}\nCp = {cp:.6}\nCpk = {cpk:.6}"),
        );
        Ok(())
    }
}

/// 多项式拟合 App。
pub struct PolynomialFitApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
    /// 阶数。
    pub degree: usize,
}

impl PolynomialFitApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
            degree: 2,
        }
    }
}

impl Default for PolynomialFitApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PolynomialFitApp {
    fn id(&self) -> &str {
        "builtin.polynomial-fit"
    }

    fn name(&self) -> &str {
        "Polynomial Fit"
    }

    fn description(&self) -> &str {
        "多项式最小二乘拟合"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let fit = fit::polynomial(x, y, self.degree).ok_or("polynomial fit failed")?;
        let coefficients = fit
            .coefficients
            .iter()
            .enumerate()
            .map(|(degree, coefficient)| format!("a{degree} = {coefficient:.6}"))
            .collect::<Vec<_>>()
            .join("\n");
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "degree = {}\n{coefficients}\nR² = {:.6}",
                self.degree, fit.r_squared
            ),
        );
        Ok(())
    }
}

/// FFT 频谱摘要 App。
pub struct FftApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl FftApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for FftApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for FftApp {
    fn id(&self) -> &str {
        "builtin.fft"
    }

    fn name(&self) -> &str {
        "FFT"
    }

    fn description(&self) -> &str {
        "FFT 频谱摘要"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let spectrum = signal::fft(values);
        let mut peaks = spectrum
            .iter()
            .enumerate()
            .map(|(index, (real, imaginary))| (index, real.hypot(*imaginary)))
            .collect::<Vec<_>>();
        peaks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut text = format!("bins = {}\n", spectrum.len());
        for (index, magnitude) in peaks.into_iter().take(5) {
            text.push_str(&format!("bin {index}: {magnitude:.6}\n"));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 移动平均 App。
pub struct MovingAverageApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 窗口大小。
    pub window: usize,
}

impl MovingAverageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            window: 5,
        }
    }
}

impl Default for MovingAverageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for MovingAverageApp {
    fn id(&self) -> &str {
        "builtin.moving-average"
    }

    fn name(&self) -> &str {
        "Moving Average"
    }

    fn description(&self) -> &str {
        "移动平均平滑"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let smoothed = signal::moving_average(values, self.window.max(1));
        let last = smoothed.last().copied().unwrap_or(f64::NAN);
        let first = smoothed.first().copied().unwrap_or(f64::NAN);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "window = {}\ncount = {}\nfirst = {first:.6}\nlast = {last:.6}",
                self.window.max(1),
                smoothed.len()
            ),
        );
        Ok(())
    }
}

/// Z-score 离群点检测 App。
pub struct OutlierApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// Z 阈值。
    pub threshold: f64,
}

impl OutlierApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            threshold: 3.0,
        }
    }
}

impl Default for OutlierApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for OutlierApp {
    fn id(&self) -> &str {
        "builtin.outliers"
    }

    fn name(&self) -> &str {
        "Outlier Detection"
    }

    fn description(&self) -> &str {
        "基于 Z-score 检测离群点"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let mean = finite.iter().sum::<f64>() / finite.len() as f64;
        let variance = finite
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / finite.len() as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let mut text = format!("n = {}\nthreshold = {:.3}\n", finite.len(), self.threshold);
        for (index, value) in values.iter().copied().enumerate() {
            if !value.is_finite() {
                continue;
            }
            let z = (value - mean) / sd;
            if z.abs() > self.threshold {
                text.push_str(&format!("index {index}: value = {value:.6}, z = {z:.6}\n"));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// FFT 低通滤波摘要 App。
pub struct FftLowPassApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 截止频率（bin）。
    pub cutoff: usize,
}

impl FftLowPassApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            cutoff: 4,
        }
    }
}

impl Default for FftLowPassApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for FftLowPassApp {
    fn id(&self) -> &str {
        "builtin.fft-low-pass"
    }

    fn name(&self) -> &str {
        "FFT Low Pass"
    }

    fn description(&self) -> &str {
        "FFT 低通滤波"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let spectrum = signal::fft_low_pass(values, self.cutoff.max(1));
        let energy = spectrum
            .iter()
            .map(|(real, imaginary)| real.hypot(*imaginary).powi(2))
            .sum::<f64>();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "cutoff = {}\nbins = {}\nenergy = {energy:.6}",
                self.cutoff.max(1),
                spectrum.len()
            ),
        );
        Ok(())
    }
}

/// Z-score 标准化 App。
pub struct StandardizeApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl StandardizeApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for StandardizeApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for StandardizeApp {
    fn id(&self) -> &str {
        "builtin.standardize"
    }

    fn name(&self) -> &str {
        "Standardize"
    }

    fn description(&self) -> &str {
        "Z-score 标准化"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let mean = finite.iter().sum::<f64>() / finite.len() as f64;
        let variance = finite
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / finite.len() as f64;
        let sd = variance.sqrt();
        if sd <= 0.0 {
            return Err("standard deviation is zero".into());
        }
        let min = finite
            .iter()
            .map(|value| (value - mean) / sd)
            .fold(f64::INFINITY, f64::min);
        let max = finite
            .iter()
            .map(|value| (value - mean) / sd)
            .fold(f64::NEG_INFINITY, f64::max);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmean = {mean:.6}\nsd = {sd:.6}\nz range = [{min:.6}, {max:.6}]",
                finite.len()
            ),
        );
        Ok(())
    }
}

/// 最小-最大归一化 App。
pub struct NormalizeApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl NormalizeApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for NormalizeApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for NormalizeApp {
    fn id(&self) -> &str {
        "builtin.normalize"
    }

    fn name(&self) -> &str {
        "Normalize"
    }

    fn description(&self) -> &str {
        "最小-最大归一化"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let finite = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return Err("no data".into());
        }
        let min = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let max = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let range = max - min;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmin = {min:.6}\nmax = {max:.6}\nrange = {range:.6}",
                finite.len()
            ),
        );
        Ok(())
    }
}

impl LinearFitApp {
    /// 创建默认 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
        }
    }
}

impl Default for LinearFitApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LinearFitApp {
    fn id(&self) -> &str {
        "builtin.linear-fit"
    }

    fn name(&self) -> &str {
        "Linear Fit"
    }

    fn description(&self) -> &str {
        "最小二乘线性拟合 y = slope * x + intercept"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let fit = fit::linear(x, y).ok_or_else(|| "linear fit failed".to_string())?;
        let text = format!(
            "y = {:.6} * x + {:.6}\nR² = {:.6}",
            fit.slope, fit.intercept, fit.r_squared
        );
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

fn find_table<'a>(
    project: &'a Project,
    workbook: &str,
    worksheet: &str,
) -> Result<&'a gpui_plot_core::DataTable, String> {
    let books = if workbook.is_empty() {
        project.workbooks.first().ok_or("project has no workbook")?
    } else {
        project
            .workbook(workbook)
            .ok_or_else(|| format!("workbook not found: {workbook}"))?
    };
    let sheet = if worksheet.is_empty() {
        books
            .worksheets
            .first()
            .ok_or("workbook has no worksheet")?
    } else {
        books
            .worksheet(worksheet)
            .ok_or_else(|| format!("worksheet not found: {worksheet}"))?
    };
    Ok(&sheet.table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_plot_core::{ColumnRole, DataTable, Workbook, Worksheet};

    fn project() -> Project {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 3.0, 5.0, 7.0], ColumnRole::Y);
        Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        )
    }

    fn peak_project() -> Project {
        let x = (0..80).map(|index| index as f64 * 0.1).collect::<Vec<_>>();
        let y = x
            .iter()
            .map(|value| 1.5 + 4.0 * (-0.5 * ((value - 4.0) / 0.6).powi(2)).exp())
            .collect::<Vec<_>>();
        let table = DataTable::new("Data")
            .add_f64("X", x, ColumnRole::X)
            .add_f64("Y", y, ColumnRole::Y);
        Project::new("Peak").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        )
    }

    fn image_project() -> Project {
        Project::new("Image").add_image(gpui_plot_core::ImageData::new(
            2,
            2,
            [
                ecolor::Color32::from_rgb(0, 0, 0),
                ecolor::Color32::from_rgb(255, 255, 255),
                ecolor::Color32::from_rgb(255, 0, 0),
                ecolor::Color32::from_rgb(0, 0, 255),
            ],
        ))
    }

    #[test]
    fn registers_and_runs_builtin_apps() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());

        registry
            .run("builtin.descriptive-statistics", &mut context)
            .unwrap();
        registry.run("builtin.linear-fit", &mut context).unwrap();

        assert_eq!(context.results.len(), 2);
        assert!(context.results[0].text.contains("Mean"));
        assert!(context.results[1].text.contains("R²"));
    }

    #[test]
    fn missing_app_is_reported() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        assert!(registry.run("missing", &mut context).is_err());
    }

    #[test]
    fn peak_and_batch_apps_run() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.peak-analysis", &mut context).unwrap();
        assert!(context.results[0].text.contains("Peaks"));

        let job = BatchJob::new(
            "Batch1",
            project(),
            [
                "builtin.descriptive-statistics".to_string(),
                "builtin.linear-fit".to_string(),
            ],
        );
        let results = BatchRunner::new().add_job(job).run(&mut registry);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].results.len(), 2);
        assert!(results[0].error.is_none());
    }

    #[test]
    fn correlation_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.correlation", &mut context).unwrap();
        assert!(context.results[0].text.contains("r = "));
        assert!(context.results[0].text.contains("covariance"));
    }

    #[test]
    fn gaussian_and_lorentzian_apps_run() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(peak_project());
        registry.run("builtin.gaussian-fit", &mut context).unwrap();
        assert!(context.results[0].text.contains("center"));

        let mut context = AppContext::new(peak_project());
        registry
            .run("builtin.lorentzian-fit", &mut context)
            .unwrap();
        assert!(context.results[0].text.contains("R²"));
    }

    #[test]
    fn image_apps_append_processed_images() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-grayscale", &mut context)
            .unwrap();
        registry
            .run("builtin.image-threshold", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 3);
        assert_eq!(context.results.len(), 2);
    }

    #[test]
    fn sobel_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-sobel", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert_eq!(context.results[0].text, "2 x 2");
    }

    #[test]
    fn cdf_and_box_stats_apps_run() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.cdf", &mut context).unwrap();
        registry.run("builtin.box-stats", &mut context).unwrap();
        assert_eq!(context.results.len(), 2);
        assert!(context.results[0].text.contains("P50"));
        assert!(context.results[1].text.contains("IQR"));
    }

    #[test]
    fn histogram_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.histogram", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("min ="));
    }

    #[test]
    fn skewness_kurtosis_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.skewness-kurtosis", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("skewness"));
    }

    #[test]
    fn one_way_anova_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".to_owned(),
                    "A".to_owned(),
                    "A".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                ],
                ColumnRole::Label,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("ANOVA").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.one-way-anova", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F ="));
    }

    #[test]
    fn two_sample_t_test_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".to_owned(),
                    "A".to_owned(),
                    "A".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                ],
                ColumnRole::Label,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("TTest").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.two-sample-t", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("t ="));
    }

    #[test]
    fn paired_t_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.paired-t", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("mean difference"));
    }

    #[test]
    fn mann_whitney_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".to_owned(),
                    "A".to_owned(),
                    "A".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                ],
                ColumnRole::Label,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("MannWhitney").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.mann-whitney", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("U1 ="));
    }

    #[test]
    fn kruskal_wallis_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".to_owned(),
                    "A".to_owned(),
                    "A".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                    "B".to_owned(),
                ],
                ColumnRole::Label,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("Kruskal").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry
            .run("builtin.kruskal-wallis", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("H ="));
    }

    #[test]
    fn wilcoxon_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.wilcoxon", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("W+ ="));
    }

    #[test]
    fn cpk_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.cpk", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Cpk ="));
    }

    #[test]
    fn polynomial_fit_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.polynomial-fit", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("R² ="));
    }

    #[test]
    fn fft_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.fft", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("bins ="));
    }

    #[test]
    fn moving_average_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.moving-average", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("window ="));
    }

    #[test]
    fn outlier_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.outliers", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("threshold ="));
    }

    #[test]
    fn fft_low_pass_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.fft-low-pass", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("cutoff ="));
    }

    #[test]
    fn standardize_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.standardize", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("z range"));
    }

    #[test]
    fn normalize_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.normalize", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("range ="));
    }

    #[test]
    fn invert_and_blur_apps_append_images() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-invert", &mut context).unwrap();
        registry.run("builtin.image-blur", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 3);
        assert_eq!(context.results.len(), 2);
    }

    #[test]
    fn median_and_equalize_apps_append_images() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-median", &mut context).unwrap();
        registry
            .run("builtin.image-equalize", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 3);
        assert_eq!(context.results.len(), 2);
    }

    #[test]
    fn batch_results_export_csv() {
        let mut registry = AppRegistry::with_builtins();
        let job = BatchJob::new(
            "Batch1",
            project(),
            ["builtin.descriptive-statistics".to_string()],
        );
        let csv = BatchRunner::new().add_job(job).run_to_csv(&mut registry);
        assert!(csv.starts_with("job,app_id,title,text\n"));
        assert!(csv.contains("Batch1,builtin.descriptive-statistics"));
    }
}
