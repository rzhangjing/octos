#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! OriginPro PlotApp 框架。
//!
//! 提供 PlotApp 注册、运行上下文、运行结果以及内置的分析 PlotApp。

pub use gpui_plot_core::PlotError;
use gpui_plot_core::Project;

/// PlotApp 运行结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppResult {
    /// App 标识。
    pub app_id: String,
    /// 结果标题。
    pub title: String,
    /// 结果文本。
    pub text: String,
}

/// PlotApp 运行上下文。
pub struct AppRunContext {
    /// 当前项目。
    pub project: Project,
    /// 结果集合。
    pub results: Vec<AppResult>,
}

impl AppRunContext {
    /// 创建上下文。
    /// 输入：`project`。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new(project: Project) -> Self {
        Self {
            project,
            results: Vec::new(),
        }
    }

    /// 添加一个结果。
    /// 输入：`self`、`app_id`、`title`、`text`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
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

/// 可在项目上运行的 PlotApp。
pub trait PlotApp {
    /// 稳定标识。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str;
    /// 显示名称。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str;
    /// 说明。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        ""
    }
    /// 执行 App。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError>;
}

/// PlotApp 注册表。
#[derive(Default)]
pub struct AppRegistry {
    apps: Vec<Box<dyn PlotApp>>,
}

impl AppRegistry {
    /// 创建空注册表。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建带内置 PlotApp 的注册表。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn with_builtins() -> Self {
        let mut registry = Self::new();
        registry.register(DescriptiveStatisticsApp::new());
        registry.register(LinearFitApp::new());
        registry.register(MultipleRegressionApp::new());
        registry.register(PeakAnalysisApp::new());
        registry.register(GaussianFitApp::new());
        registry.register(LorentzianFitApp::new());
        registry.register(CorrelationApp::new());
        registry.register(SpearmanApp::new());
        registry.register(KendallTauApp::new());
        registry.register(PartialCorrelationApp::new());
        registry.register(CorrelationMatrixApp::new());
        registry.register(CovarianceMatrixApp::new());
        registry.register(PcaApp::new());
        registry.register(KMeansApp::new());
        registry.register(MoodMedianApp::new());
        registry.register(KuiperApp::new());
        registry.register(CochranArmitageApp::new());
        registry.register(BinomialTestApp::new());
        registry.register(SignTestApp::new());
        registry.register(PointBiserialApp::new());
        registry.register(DagostinoPearsonApp::new());
        registry.register(KaplanMeierApp::new());
        registry.register(LogRankApp::new());
        registry.register(CohensDApp::new());
        registry.register(VifApp::new());
        registry.register(LogisticRegressionApp::new());
        registry.register(PoissonRegressionApp::new());
        registry.register(GoodmanKruskalGammaApp::new());
        registry.register(SomersDApp::new());
        registry.register(YulesQApp::new());
        registry.register(ProbitRegressionApp::new());
        registry.register(GrubbsTestApp::new());
        registry.register(DunnTestApp::new());
        registry.register(CoxRegressionApp::new());
        registry.register(ShapiroWilkApp::new());
        registry.register(ShapiroFranciaApp::new());
        registry.register(ScheffeTestApp::new());
        registry.register(CdfApp::new());
        registry.register(BoxStatsApp::new());
        registry.register(HistogramApp::new());
        registry.register(SkewnessKurtosisApp::new());
        registry.register(JarqueBeraApp::new());
        registry.register(AndersonDarlingApp::new());
        registry.register(PettittApp::new());
        registry.register(DurbinWatsonApp::new());
        registry.register(RunsTestApp::new());
        registry.register(ZTestApp::new());
        registry.register(ConfidenceIntervalApp::new());
        registry.register(ChiSquareApp::new());
        registry.register(FriedmanTestApp::new());
        registry.register(ChiSquareIndependenceApp::new());
        registry.register(CronbachAlphaApp::new());
        registry.register(FisherExactApp::new());
        registry.register(OddsRatioApp::new());
        registry.register(TwoProportionZTestApp::new());
        registry.register(RiskDifferenceApp::new());
        registry.register(RocAucApp::new());
        registry.register(BlandAltmanApp::new());
        registry.register(LinCccApp::new());
        registry.register(BreuschPaganApp::new());
        registry.register(TheilSenApp::new());
        registry.register(CohenKappaApp::new());
        registry.register(KendallWApp::new());
        registry.register(CochranQApp::new());
        registry.register(McNemarApp::new());
        registry.register(OneSampleTTestApp::new());
        registry.register(FTestApp::new());
        registry.register(TwoWayAnovaApp::new());
        registry.register(LeveneTestApp::new());
        registry.register(BartlettTestApp::new());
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
        registry.register(AutocorrelationApp::new());
        registry.register(CrossCorrelationApp::new());
        registry.register(LjungBoxApp::new());
        registry.register(MannKendallApp::new());
        registry.register(KsTestApp::new());
        registry.register(IntegrateApp::new());
        registry.register(DerivativeApp::new());
        registry.register(CumulativeSumApp::new());
        registry.register(CusumApp::new());
        registry.register(EwmaApp::new());
        registry.register(StandardizeApp::new());
        registry.register(NormalizeApp::new());
        registry.register(GrayscaleImageApp::new());
        registry.register(ThresholdImageApp::new());
        registry.register(SobelImageApp::new());
        registry.register(ContrastImageApp::new());
        registry.register(BrightnessImageApp::new());
        registry.register(GammaImageApp::new());
        registry.register(PosterizeImageApp::new());
        registry.register(SharpenImageApp::new());
        registry.register(EmbossImageApp::new());
        registry.register(SolarizeImageApp::new());
        registry.register(PixelateImageApp::new());
        registry.register(FlipImageApp::new());
        registry.register(RotateImageApp::new());
        registry.register(ResizeImageApp::new());
        registry.register(SepiaImageApp::new());
        registry.register(SaturationImageApp::new());
        registry.register(HueImageApp::new());
        registry.register(CropImageApp::new());
        registry.register(InvertImageApp::new());
        registry.register(BlurImageApp::new());
        registry.register(MedianImageApp::new());
        registry.register(EqualizeImageApp::new());
        registry
    }

    /// 注册 App。
    /// 输入：`self`、`app`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn register(&mut self, app: impl PlotApp + 'static) {
        self.apps.push(Box::new(app));
    }

    /// 列出 App。
    /// 输入：`self`。
    /// 返回：返回 `&[Box<dyn PlotApp>]`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn apps(&self) -> &[Box<dyn PlotApp>] {
        &self.apps
    }

    /// 按 ID 执行 App。
    /// 输入：`self`、`id`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为公开接口使用。
    pub fn run(&mut self, id: &str, context: &mut AppRunContext) -> Result<(), PlotError> {
        let app = self
            .apps
            .iter_mut()
            .find(|app| app.id() == id)
            .ok_or_else(|| format!("app not found: {id}"))?;
        app.run(context)
    }
}

mod prelude {
    //! PlotApp 内部共享导入。

    pub(crate) use super::{AppRegistry, AppResult, AppRunContext, PlotApp};
    pub(crate) use ecolor::Color32;
    pub(crate) use gpui_plot_analysis::{fit, image as image_ops, signal, stats};
    pub(crate) use gpui_plot_core::{ColumnRole, ImageData, PlotError, Project};
    pub(crate) use std::collections::{BTreeMap, BTreeSet};
}

mod association;
mod batch;
mod comparison;
mod descriptive;
mod fitting;
mod helpers;
mod hypothesis;
mod image;
mod multivariate;
mod regression;
mod signal;
mod survival;

pub use association::*;
pub use batch::*;
pub use comparison::*;
pub use descriptive::*;
pub use fitting::*;
pub use hypothesis::*;
pub use image::*;
pub use multivariate::*;
pub use regression::*;
pub use signal::*;
pub use survival::*;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_plot_core::{ColumnRole, DataTable, Project, Workbook, Worksheet};

    /// 功能：项目（`project`）。
    /// 输入：无。
    /// 返回：返回 `Project`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn project() -> Project {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 3.0, 5.0, 7.0], ColumnRole::Y);
        Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        )
    }

    /// 功能：峰值项目（`peak_project`）。
    /// 输入：无。
    /// 返回：返回 `Project`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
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

    /// 功能：图像项目（`image_project`）。
    /// 输入：无。
    /// 返回：返回 `Project`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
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

    /// 功能：验证 `builtin_app_ids_are_unique` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn builtin_app_ids_are_unique() {
        let registry = AppRegistry::with_builtins();
        let mut ids = std::collections::HashSet::new();
        for app in registry.apps() {
            assert!(
                ids.insert(app.id().to_string()),
                "duplicate app id: {}",
                app.id()
            );
            assert!(!app.name().is_empty());
        }
    }

    /// 功能：验证 `registers_and_runs_builtin_apps` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn registers_and_runs_builtin_apps() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());

        registry
            .run("builtin.descriptive-statistics", &mut context)
            .unwrap();
        registry.run("builtin.linear-fit", &mut context).unwrap();

        assert_eq!(context.results.len(), 2);
        assert!(context.results[0].text.contains("Mean"));
        assert!(context.results[1].text.contains("R²"));
    }

    /// 功能：验证 `multiple_regression_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn multiple_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X1", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
            .add_f64("X2", vec![2.0, 1.0, 4.0, 3.0], ColumnRole::Y)
            .add_f64("Y", vec![9.0, 8.0, 19.0, 18.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.multiple-regression", &mut context)
            .unwrap();
        let text = &context.results[0].text;
        assert!(text.contains("intercept = 1.000000"));
        assert!(text.contains("R² = 1.000000"));
    }

    /// 功能：验证 `missing_app_is_reported` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn missing_app_is_reported() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        assert!(registry.run("missing", &mut context).is_err());
    }

    /// 功能：验证 `peak_and_batch_apps_run` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn peak_and_batch_apps_run() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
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

    /// 功能：验证 `correlation_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn correlation_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.correlation", &mut context).unwrap();
        assert!(context.results[0].text.contains("r = "));
        assert!(context.results[0].text.contains("covariance"));
    }

    /// 功能：验证 `correlation_matrix_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn correlation_matrix_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.correlation-matrix", &mut context)
            .unwrap();
        assert!(context.results[0].text.contains("correlation matrix"));
    }

    /// 功能：验证 `covariance_matrix_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn covariance_matrix_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.covariance-matrix", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("covariance matrix"));
    }

    /// 功能：验证 `pca_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn pca_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 4.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.pca", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("PC1"));
        assert!(context.results[0].text.contains("variance = 1.000000"));
        assert!(context.results[0].text.contains("X=0.447214"));
        assert!(context.results[0].text.contains("Y=0.894427"));
    }

    /// 功能：验证 `k_means_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn k_means_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 0.0, 10.0, 10.0], ColumnRole::X)
            .add_f64("Y", vec![0.0, 1.0, 10.0, 11.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut app = KMeansApp {
            workbook: String::new(),
            worksheet: String::new(),
            k: 2,
        };
        let mut context = AppRunContext::new(project);
        app.run(&mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Cluster 0: count = 2"));
        assert!(context.results[0].text.contains("Cluster 1: count = 2"));
        assert!(context.results[0].text.contains("inertia = 1.000000"));
        assert!(context.results[0].text.contains("silhouette = 0.929"));
        assert!(
            context.results[0]
                .text
                .contains("assignments = [0, 0, 1, 1]")
        );
    }

    /// 功能：验证 `mood_median_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn mood_median_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 10.0, 11.0, 12.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.mood-median", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 6.000000"));
        assert!(context.results[0].text.contains("df = 1"));
    }

    /// 功能：验证 `kuiper_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn kuiper_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.kuiper", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("V ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `cochran_armitage_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cochran_armitage_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            )
            .add_text(
                "Outcome",
                vec![
                    "X".into(),
                    "X".into(),
                    "Y".into(),
                    "Y".into(),
                    "Y".into(),
                    "Y".into(),
                ],
                ColumnRole::Label,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.cochran-armitage", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = Y"));
        assert!(context.results[0].text.contains("z = 1.732051"));
    }

    /// 功能：验证 `binomial_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn binomial_test_app_runs() {
        let mut outcomes = vec!["X".to_string(); 5];
        outcomes.extend(vec!["Y".to_string(); 5]);
        let table = DataTable::new("Data").add_text("Outcome", outcomes, ColumnRole::Label);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.binomial-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("successes = 5"));
        assert!(context.results[0].text.contains("p = 1.000000"));
    }

    /// 功能：验证 `sign_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn sign_test_app_runs() {
        let table = DataTable::new("Data")
            .add_f64(
                "X",
                (1..=10).map(|value| value as f64).collect::<Vec<_>>(),
                ColumnRole::X,
            )
            .add_f64(
                "Y",
                (0..10).map(|value| value as f64).collect::<Vec<_>>(),
                ColumnRole::Y,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.sign-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = 10"));
        assert!(context.results[0].text.contains("p = 0.001953"));
    }

    /// 功能：验证 `point_biserial_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn point_biserial_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.point-biserial", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("r = 0.878310"));
    }

    /// 功能：验证 `dagostino_pearson_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn dagostino_pearson_app_runs() {
        let table = DataTable::new("Data").add_f64(
            "Y",
            (1..=20).map(|value| value as f64).collect::<Vec<_>>(),
            ColumnRole::Y,
        );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.dagostino-pearson", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Z_skew ="));
        assert!(context.results[0].text.contains("K2 ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `kaplan_meier_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn kaplan_meier_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Time", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::X)
            .add_f64("Event", vec![1.0, 1.0, 0.0, 1.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.kaplan-meier", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("survival = 0.750000"));
        assert!(context.results[0].text.contains("survival = 0.500000"));
        assert!(context.results[0].text.contains("survival = 0.000000"));
        assert!(
            context.results[0]
                .text
                .contains("median_survival = 2.000000")
        );
        assert!(context.results[0].text.contains("rmst = 2.750000"));
    }

    /// 功能：验证 `log_rank_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn log_rank_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Time", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::X)
            .add_f64("Event", vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0], ColumnRole::Y)
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.log-rank", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 5.051661"));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `cohens_d_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cohens_d_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.cohens-d", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("d = 3.000000"));
        assert!(context.results[0].text.contains("g = 2.400000"));
    }

    /// 功能：验证 `vif_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn vif_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.vif", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("X: VIF = 28.000000"));
        assert!(context.results[0].text.contains("Y: VIF = 28.000000"));
    }

    /// 功能：验证 `logistic_regression_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn logistic_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::X)
            .add_text(
                "Outcome",
                vec!["N".into(), "Y".into(), "N".into(), "Y".into()],
                ColumnRole::Group,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.logistic-regression", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = Y"));
        assert!(context.results[0].text.contains("converged = true"));
        assert!(
            context.results[0].text.contains("intercept = 0.000000"),
            "{}",
            context.results[0].text
        );
        assert!(context.results[0].text.contains("slope = 0.000000"));
        assert!(context.results[0].text.contains("OR = 1.000000"));
        assert!(context.results[0].text.contains("mcfadden_r2 = 0.000000"));
        assert!(context.results[0].text.contains("AIC = 9.545177"));
    }

    /// 功能：验证 `poisson_regression_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn poisson_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 2.0, 2.0, 2.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.poisson-regression", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("converged = true"));
        assert!(context.results[0].text.contains("intercept = 0.693147"));
        assert!(context.results[0].text.contains("slope = 0.000000"));
        assert!(context.results[0].text.contains("IRR = 1.000000"));
        assert!(
            context.results[0]
                .text
                .contains("log_likelihood = -5.227411")
        );
        assert!(context.results[0].text.contains("mcfadden_r2 = 0.000000"));
        assert!(context.results[0].text.contains("AIC = 14.454823"));
    }

    /// 功能：验证 `goodman_kruskal_gamma_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn goodman_kruskal_gamma_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.goodman-kruskal-gamma", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("concordant = 3"));
        assert!(context.results[0].text.contains("discordant = 0"));
        assert!(context.results[0].text.contains("gamma = 1.000000"));
    }

    /// 功能：验证 `somers_d_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn somers_d_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.somers-d", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("concordant = 3"));
        assert!(context.results[0].text.contains("d_yx = 1.000000"));
        assert!(context.results[0].text.contains("d_xy = 1.000000"));
    }

    /// 功能：验证 `yules_q_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn yules_q_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec!["A".into(), "A".into(), "B".into(), "B".into()],
                ColumnRole::Group,
            )
            .add_text(
                "Outcome",
                vec!["P".into(), "P".into(), "Q".into(), "Q".into()],
                ColumnRole::Group,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.yules-q", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("a = 2"));
        assert!(context.results[0].text.contains("d = 2"));
        assert!(context.results[0].text.contains("Q = 1.000000"));
        assert!(context.results[0].text.contains("phi = 1.000000"));
    }

    /// 功能：验证 `probit_regression_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn probit_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::X)
            .add_text(
                "Outcome",
                vec!["N".into(), "Y".into(), "N".into(), "Y".into()],
                ColumnRole::Group,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.probit-regression", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = Y"));
        assert!(context.results[0].text.contains("converged = true"));
        assert!(
            context.results[0].text.contains("intercept = 0.000000"),
            "{}",
            context.results[0].text
        );
        assert!(context.results[0].text.contains("slope = 0.000000"));
        assert!(context.results[0].text.contains("OR = 1.000000"));
        assert!(context.results[0].text.contains("mcfadden_r2 = 0.000000"));
        assert!(context.results[0].text.contains("AIC = 9.545177"));
    }

    /// 功能：验证 `grubbs_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn grubbs_test_app_runs() {
        let table =
            DataTable::new("Data").add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 100.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.grubbs-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("n = 5"));
        assert!(context.results[0].text.contains("outlier_index = 4"));
        assert!(context.results[0].text.contains("significant = true"));
    }

    /// 功能：验证 `dunn_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn dunn_test_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "C".into(),
                    "C".into(),
                ],
                ColumnRole::Group,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.dunn-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("A: n = 2, mean_rank = 1.500000"));
        assert!(text.contains("A vs B"));
        assert!(text.contains("A vs C"));
        assert!(text.contains("B vs C"));
        assert!(text.contains("significant ="));
    }

    /// 功能：验证 `cox_regression_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cox_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Time", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Event", vec![1.0, 0.0, 0.0], ColumnRole::Y)
            .add_f64("X", vec![1.0, 0.0, 2.0], ColumnRole::X);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.cox-regression", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("events = 1"));
        assert!(text.contains("converged = true"));
        assert!(text.contains("beta = 0.000000"));
        assert!(text.contains("HR = 1.000000"));
        assert!(text.contains("concordance = 0.500000"));
        assert!(text.contains("mcfadden_r2 = 0.000000"));
        assert!(text.contains("AIC = 4.197225"));
    }

    /// 功能：验证 `shapiro_wilk_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn shapiro_wilk_app_runs() {
        let table = DataTable::new("Data").add_f64(
            "Y",
            vec![
                148.0, 154.0, 158.0, 160.0, 161.0, 162.0, 166.0, 170.0, 182.0, 195.0, 236.0,
            ],
            ColumnRole::Y,
        );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.shapiro-wilk", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("n = 11"));
        assert!(text.contains("W = 0.7888"), "{text}");
        assert!(text.contains("p = 0.0067"), "{text}");
    }

    /// 功能：验证 `shapiro_wilk_long_sample` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn shapiro_wilk_long_sample() {
        let table = DataTable::new("Data").add_f64(
            "Y",
            (1..=25)
                .map(|value| (value as f64).ln())
                .collect::<Vec<_>>(),
            ColumnRole::Y,
        );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.shapiro-wilk", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("n = 25"));
        assert!(text.contains("W = 0.8814"), "{text}");
        assert!(text.contains("p = 0.0074"), "{text}");
    }

    /// 功能：验证 `shapiro_francia_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn shapiro_francia_app_runs() {
        let table = DataTable::new("Data").add_f64(
            "Y",
            vec![
                148.0, 154.0, 158.0, 160.0, 161.0, 162.0, 166.0, 170.0, 182.0, 195.0, 236.0,
            ],
            ColumnRole::Y,
        );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.shapiro-francia", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("n = 11"));
        assert!(text.contains("W' = 0.771382"), "{text}");
        assert!(text.contains("p = 0.007348"), "{text}");
    }

    /// 功能：验证 `scheffe_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn scheffe_test_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "C".into(),
                    "C".into(),
                ],
                ColumnRole::Group,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.scheffe-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("MSE = 0.500000"));
        assert!(text.contains("A vs B: F = 4.000000"), "{text}");
        assert!(text.contains("A vs C: F = 16.000000"), "{text}");
        assert!(text.contains("p = 0.142"), "{text}");
        assert!(text.contains("p = 0.025"), "{text}");
    }

    /// 功能：验证 `spearman_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn spearman_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.spearman", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("rho ="));
    }

    /// 功能：验证 `kendall_tau_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn kendall_tau_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.kendall-tau", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("tau_b ="));
    }

    /// 功能：验证 `partial_correlation_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn partial_correlation_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 4.0, 5.0, 9.0], ColumnRole::Y)
            .add_f64("Z", vec![1.0, 3.0, 2.0, 5.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.partial-correlation", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("r_xy.z ="));
    }

    /// 功能：验证 `gaussian_and_lorentzian_apps_run` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn gaussian_and_lorentzian_apps_run() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(peak_project());
        registry.run("builtin.gaussian-fit", &mut context).unwrap();
        assert!(context.results[0].text.contains("center"));

        let mut context = AppRunContext::new(peak_project());
        registry
            .run("builtin.lorentzian-fit", &mut context)
            .unwrap();
        assert!(context.results[0].text.contains("R²"));
    }

    /// 功能：验证 `image_apps_append_processed_images` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn image_apps_append_processed_images() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-grayscale", &mut context)
            .unwrap();
        registry
            .run("builtin.image-threshold", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 3);
        assert_eq!(context.results.len(), 2);
    }

    /// 功能：验证 `sobel_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn sobel_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-sobel", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert_eq!(context.results[0].text, "2 x 2");
    }

    /// 功能：验证 `cdf_and_box_stats_apps_run` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cdf_and_box_stats_apps_run() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.cdf", &mut context).unwrap();
        registry.run("builtin.box-stats", &mut context).unwrap();
        assert_eq!(context.results.len(), 2);
        assert!(context.results[0].text.contains("P50"));
        assert!(context.results[1].text.contains("IQR"));
    }

    /// 功能：验证 `histogram_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn histogram_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.histogram", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("min ="));
    }

    /// 功能：验证 `skewness_kurtosis_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn skewness_kurtosis_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.skewness-kurtosis", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("skewness"));
    }

    /// 功能：验证 `jarque_bera_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn jarque_bera_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.jarque-bera", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("JB ="));
    }

    /// 功能：验证 `anderson_darling_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn anderson_darling_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.anderson-darling", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("A2 ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `pettitt_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn pettitt_app_runs() {
        let table = DataTable::new("Data").add_f64(
            "Y",
            vec![1.0, 1.0, 1.0, 1.0, 10.0, 10.0, 10.0, 10.0],
            ColumnRole::Y,
        );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.pettitt", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("change_index = 4"));
        assert!(context.results[0].text.contains("K = 16"));
    }

    /// 功能：验证 `durbin_watson_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn durbin_watson_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.durbin-watson", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("DW ="));
    }

    /// 功能：验证 `runs_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn runs_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.runs-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("runs ="));
    }

    /// 功能：验证 `z_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn z_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.z-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("z ="));
    }

    /// 功能：验证 `confidence_interval_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn confidence_interval_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.confidence-interval", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("lower ="));
    }

    /// 功能：验证 `chi_square_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn chi_square_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Observed", vec![10.0, 20.0, 30.0], ColumnRole::Y)
            .add_f64("Expected", vec![10.0, 20.0, 30.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.chi-square", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 ="));
    }

    /// 功能：验证 `chi_square_independence_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn chi_square_independence_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            )
            .add_text(
                "Outcome",
                vec![
                    "X".into(),
                    "X".into(),
                    "Y".into(),
                    "X".into(),
                    "Y".into(),
                    "Y".into(),
                ],
                ColumnRole::Label,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.chi-square-independence", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 0.666667"));
        assert!(context.results[0].text.contains("V = 0.333333"));
    }

    /// 功能：验证 `friedman_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn friedman_test_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("A", vec![1.0, 1.0, 1.0, 1.0], ColumnRole::Y)
            .add_f64("B", vec![2.0, 2.0, 2.0, 2.0], ColumnRole::Y)
            .add_f64("C", vec![3.0, 3.0, 3.0, 3.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.friedman", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 8.000000"));
        assert!(context.results[0].text.contains("df = 2"));
    }

    /// 功能：验证 `kendall_w_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn kendall_w_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("A", vec![1.0, 1.0, 1.0, 1.0], ColumnRole::Y)
            .add_f64("B", vec![2.0, 2.0, 2.0, 2.0], ColumnRole::Y)
            .add_f64("C", vec![3.0, 3.0, 3.0, 3.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.kendall-w", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("W = 1.000000"));
        assert!(context.results[0].text.contains("chi2 = 8.000000"));
    }

    /// 功能：验证 `cochran_q_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cochran_q_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("A", vec![1.0, 1.0, 0.0, 1.0], ColumnRole::Y)
            .add_f64("B", vec![1.0, 0.0, 1.0, 1.0], ColumnRole::Y)
            .add_f64("C", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.cochran-q", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Q = 0.666667"));
        assert!(context.results[0].text.contains("df = 2"));
    }

    /// 功能：验证 `mcnemar_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn mcnemar_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Before", vec![1.0, 1.0, 1.0, 0.0, 0.0, 0.0], ColumnRole::Y)
            .add_f64("After", vec![1.0, 1.0, 0.0, 0.0, 0.0, 1.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.mcnemar", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("b = 1"));
        assert!(context.results[0].text.contains("c = 1"));
        assert!(context.results[0].text.contains("chi2 = 0.500000"));
    }

    /// 功能：验证 `cronbach_alpha_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cronbach_alpha_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("A", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
            .add_f64("B", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
            .add_f64("C", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.cronbach-alpha", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("alpha = 1.000000"));
    }

    /// 功能：验证 `fisher_exact_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn fisher_exact_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Group",
                vec![
                    "A".into(),
                    "A".into(),
                    "A".into(),
                    "B".into(),
                    "B".into(),
                    "B".into(),
                ],
                ColumnRole::Group,
            )
            .add_text(
                "Outcome",
                vec![
                    "X".into(),
                    "X".into(),
                    "X".into(),
                    "Y".into(),
                    "Y".into(),
                    "Y".into(),
                ],
                ColumnRole::Label,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.fisher-exact", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("a = 3"));
        assert!(context.results[0].text.contains("p = 0.100000"));
    }

    /// 功能：验证 `odds_ratio_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn odds_ratio_app_runs() {
        let mut groups = Vec::new();
        let mut outcomes = Vec::new();
        for (count, group, outcome) in [
            (10, "A", "X"),
            (20, "A", "Y"),
            (30, "B", "X"),
            (40, "B", "Y"),
        ] {
            for _ in 0..count {
                groups.push(group.to_string());
                outcomes.push(outcome.to_string());
            }
        }
        let table = DataTable::new("Data")
            .add_text("Group", groups, ColumnRole::Group)
            .add_text("Outcome", outcomes, ColumnRole::Label);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.odds-ratio", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("OR = 0.666667"));
        assert!(context.results[0].text.contains("RR = 0.777778"));
    }

    /// 功能：验证 `two_proportion_z_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn two_proportion_z_test_app_runs() {
        let mut groups = Vec::new();
        let mut outcomes = Vec::new();
        for (count, group, outcome) in [
            (10, "A", "X"),
            (20, "A", "Y"),
            (30, "B", "X"),
            (40, "B", "Y"),
        ] {
            for _ in 0..count {
                groups.push(group.to_string());
                outcomes.push(outcome.to_string());
            }
        }
        let table = DataTable::new("Data")
            .add_text("Group", groups, ColumnRole::Group)
            .add_text("Outcome", outcomes, ColumnRole::Label);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.two-proportion-z", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("p1 = 0.333333"));
        assert!(context.results[0].text.contains("p2 = 0.428571"));
        assert!(context.results[0].text.contains("z = -0.890871"));
    }

    /// 功能：验证 `risk_difference_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn risk_difference_app_runs() {
        let mut groups = Vec::new();
        let mut outcomes = Vec::new();
        for (count, group, outcome) in [
            (10, "A", "X"),
            (20, "A", "Y"),
            (30, "B", "X"),
            (40, "B", "Y"),
        ] {
            for _ in 0..count {
                groups.push(group.to_string());
                outcomes.push(outcome.to_string());
            }
        }
        let table = DataTable::new("Data")
            .add_text("Group", groups, ColumnRole::Group)
            .add_text("Outcome", outcomes, ColumnRole::Label);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.risk-difference", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("RD = -0.095238"));
        assert!(context.results[0].text.contains("NNT = 10.5000"));
    }

    /// 功能：验证 `roc_auc_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn roc_auc_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Outcome",
                vec!["X".into(), "X".into(), "Y".into(), "Y".into()],
                ColumnRole::Label,
            )
            .add_f64("Y", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.roc-auc", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = Y"));
        assert!(context.results[0].text.contains("AUC = 1.000000"));
        assert!(context.results[0].text.contains("AP = 1.000000"));
    }

    /// 功能：验证 `bland_altman_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn bland_altman_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 3.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.bland-altman", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("mean_diff = -1.000000"));
        assert!(context.results[0].text.contains("sd_diff = 0.000000"));
    }

    /// 功能：验证 `lin_ccc_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn lin_ccc_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.lin-ccc", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("CCC = 1.000000"));
    }

    /// 功能：验证 `breusch_pagan_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn breusch_pagan_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0, 4.0, 5.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0, 6.0, 10.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.breusch-pagan", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("LM ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `theil_sen_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn theil_sen_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.theil-sen", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("slope = 2.000000"));
        assert!(context.results[0].text.contains("intercept = 1.000000"));
    }

    /// 功能：验证 `cohen_kappa_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cohen_kappa_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "Rater1",
                vec!["A".into(), "A".into(), "B".into(), "B".into()],
                ColumnRole::Label,
            )
            .add_text(
                "Rater2",
                vec!["A".into(), "A".into(), "B".into(), "B".into()],
                ColumnRole::Label,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.cohen-kappa", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("kappa = 1.000000"));
    }

    /// 功能：验证 `one_sample_t_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn one_sample_t_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.one-sample-t", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("t ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `f_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn f_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.f-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `integrate_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn integrate_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.integrate", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("area = 12.000000"));
    }

    /// 功能：验证 `derivative_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn derivative_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.derivative", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("mean = 2.000000"));
    }

    /// 功能：验证 `cumulative_sum_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cumulative_sum_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.cumulative-sum", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("sum = 16.000000"));
    }

    /// 功能：验证 `cusum_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cusum_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.cusum", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("cusum_pos ="));
        assert!(context.results[0].text.contains("cusum_neg ="));
    }

    /// 功能：验证 `ewma_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn ewma_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.ewma", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("final ="));
    }

    /// 功能：验证 `two_way_anova_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn two_way_anova_app_runs() {
        let table = DataTable::new("Data")
            .add_text(
                "A",
                vec![
                    "A1".into(),
                    "A1".into(),
                    "A1".into(),
                    "A1".into(),
                    "A2".into(),
                    "A2".into(),
                    "A2".into(),
                    "A2".into(),
                ],
                ColumnRole::Y,
            )
            .add_text(
                "B",
                vec![
                    "B1".into(),
                    "B1".into(),
                    "B2".into(),
                    "B2".into(),
                    "B1".into(),
                    "B1".into(),
                    "B2".into(),
                    "B2".into(),
                ],
                ColumnRole::Y,
            )
            .add_f64(
                "Y",
                vec![10.0, 12.0, 20.0, 22.0, 14.0, 16.0, 24.0, 26.0],
                ColumnRole::Y,
            );
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.two-way-anova", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F_A ="));
        assert!(context.results[0].text.contains("F_AB ="));
    }

    /// 功能：验证 `levene_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn levene_test_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
            .add_f64("Y2", vec![2.0, 4.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.levene", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `bartlett_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn bartlett_test_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y1", vec![1.0, 2.0, 3.0], ColumnRole::Y)
            .add_f64("Y2", vec![2.0, 4.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project);
        registry.run("builtin.bartlett", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("B ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `one_way_anova_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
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
        let mut context = AppRunContext::new(project);
        registry.run("builtin.one-way-anova", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F ="));
    }

    /// 功能：验证 `two_sample_t_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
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
        let mut context = AppRunContext::new(project);
        registry.run("builtin.two-sample-t", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("t ="));
    }

    /// 功能：验证 `paired_t_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn paired_t_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.paired-t", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("mean difference"));
    }

    /// 功能：验证 `mann_whitney_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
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
        let mut context = AppRunContext::new(project);
        registry.run("builtin.mann-whitney", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("U1 ="));
    }

    /// 功能：验证 `kruskal_wallis_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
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
        let mut context = AppRunContext::new(project);
        registry
            .run("builtin.kruskal-wallis", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("H ="));
    }

    /// 功能：验证 `wilcoxon_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn wilcoxon_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.wilcoxon", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("W+ ="));
    }

    /// 功能：验证 `cpk_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cpk_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.cpk", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Cpk ="));
    }

    /// 功能：验证 `polynomial_fit_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn polynomial_fit_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.polynomial-fit", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("R² ="));
    }

    /// 功能：验证 `fft_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn fft_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.fft", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("bins ="));
    }

    /// 功能：验证 `moving_average_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn moving_average_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.moving-average", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("window ="));
    }

    /// 功能：验证 `outlier_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn outlier_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.outliers", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("threshold ="));
    }

    /// 功能：验证 `fft_low_pass_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn fft_low_pass_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.fft-low-pass", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("cutoff ="));
    }

    /// 功能：验证 `autocorrelation_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn autocorrelation_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.autocorrelation", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("lag 1:"));
    }

    /// 功能：验证 `cross_correlation_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn cross_correlation_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry
            .run("builtin.cross-correlation", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("lag 0:"));
    }

    /// 功能：验证 `ljung_box_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn ljung_box_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.ljung-box", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Q ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `mann_kendall_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn mann_kendall_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.mann-kendall", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("S ="));
        assert!(context.results[0].text.contains("z ="));
    }

    /// 功能：验证 `ks_test_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn ks_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.ks-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("D ="));
        assert!(context.results[0].text.contains("p ="));
    }

    /// 功能：验证 `standardize_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn standardize_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.standardize", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("z range"));
    }

    /// 功能：验证 `normalize_app_runs` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn normalize_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(project());
        registry.run("builtin.normalize", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("range ="));
    }

    /// 功能：验证 `invert_and_blur_apps_append_images` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn invert_and_blur_apps_append_images() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-invert", &mut context).unwrap();
        registry.run("builtin.image-blur", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 3);
        assert_eq!(context.results.len(), 2);
    }

    /// 功能：验证 `contrast_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn contrast_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-contrast", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert_eq!(context.results.len(), 1);
    }

    /// 功能：验证 `brightness_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn brightness_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-brightness", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("offset ="));
    }

    /// 功能：验证 `gamma_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn gamma_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-gamma", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("gamma ="));
    }

    /// 功能：验证 `posterize_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn posterize_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-posterize", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("levels ="));
    }

    /// 功能：验证 `sharpen_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn sharpen_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-sharpen", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("strength ="));
    }

    /// 功能：验证 `emboss_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn emboss_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-emboss", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("strength ="));
    }

    /// 功能：验证 `solarize_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn solarize_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-solarize", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("threshold ="));
    }

    /// 功能：验证 `pixelate_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn pixelate_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-pixelate", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("block ="));
    }

    /// 功能：验证 `flip_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn flip_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-flip", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("direction ="));
    }

    /// 功能：验证 `rotate_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn rotate_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-rotate", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("direction ="));
    }

    /// 功能：验证 `resize_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn resize_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-resize", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("scale ="));
    }

    /// 功能：验证 `sepia_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn sepia_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-sepia", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("intensity ="));
    }

    /// 功能：验证 `saturation_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn saturation_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry
            .run("builtin.image-saturation", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("saturation ="));
    }

    /// 功能：验证 `crop_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn crop_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-crop", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("margin ="));
    }

    /// 功能：验证 `hue_app_appends_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn hue_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-hue", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("shift ="));
    }

    /// 功能：验证 `median_and_equalize_apps_append_images` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn median_and_equalize_apps_append_images() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(image_project());
        registry.run("builtin.image-median", &mut context).unwrap();
        registry
            .run("builtin.image-equalize", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 3);
        assert_eq!(context.results.len(), 2);
    }

    /// 功能：验证 `batch_results_export_csv` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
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

    /// 功能：验证 `batch_results_write_csv_file` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn batch_results_write_csv_file() {
        let mut registry = AppRegistry::with_builtins();
        let job = BatchJob::new(
            "Batch1",
            project(),
            ["builtin.descriptive-statistics".to_string()],
        );
        let path = std::env::temp_dir().join(format!("gpui_plot_batch_{}.csv", std::process::id()));
        BatchRunner::new()
            .add_job(job)
            .run_to_csv_file(&mut registry, &path)
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("job,app_id,title,text\n"));
        let _ = std::fs::remove_file(&path);
    }

    /// 功能：验证 `batch_results_export_json` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn batch_results_export_json() {
        let result = BatchResult {
            name: "Batch\"1".into(),
            results: vec![AppResult {
                app_id: "builtin.x".into(),
                title: "Title".into(),
                text: "line1\nline2".into(),
            }],
            error: Some("bad\"error".into()),
        };
        let json = result.to_json();
        assert!(json.contains("\"name\":\"Batch\\\"1\""));
        assert!(json.contains("\"text\":\"line1\\nline2\""));
        assert!(json.contains("\"error\":\"bad\\\"error\""));
    }

    /// 功能：验证 `batch_runner_export_json` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn batch_runner_export_json() {
        let mut registry = AppRegistry::with_builtins();
        let job = BatchJob::new(
            "Batch1",
            project(),
            ["builtin.descriptive-statistics".to_string()],
        );
        let json = BatchRunner::new().add_job(job).run_to_json(&mut registry);
        assert!(json.starts_with("[{"));
        assert!(json.contains("\"name\":\"Batch1\""));
        assert!(json.contains("\"app_id\":\"builtin.descriptive-statistics\""));
    }

    /// 功能：验证 `batch_results_write_json_file` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn batch_results_write_json_file() {
        let mut registry = AppRegistry::with_builtins();
        let job = BatchJob::new(
            "Batch1",
            project(),
            ["builtin.descriptive-statistics".to_string()],
        );
        let path =
            std::env::temp_dir().join(format!("gpui_plot_batch_{}.json", std::process::id()));
        BatchRunner::new()
            .add_job(job)
            .run_to_json_file(&mut registry, &path)
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("[{"));
        assert!(text.contains("\"name\":\"Batch1\""));
        let _ = std::fs::remove_file(&path);
    }
}
