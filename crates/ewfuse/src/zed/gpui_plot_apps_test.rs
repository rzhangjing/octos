//! OriginPro PlotApp 测试窗口。
//!
//! 创建示例项目，列出内置 PlotApp，并支持逐个运行和全部运行。

use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TitlebarOptions,
    Window, WindowBounds, WindowKind, WindowOptions, div, px, size,
};
use gpui_plot::{Color32, ColumnRole, DataTable, ImageData, Project, Workbook, Worksheet};
use gpui_plot_apps::{
    AppRegistry, AppRunContext, AutocorrelationApp, BatchJob, BatchResult, BatchRunner,
    BinomialTestApp, BlurImageApp, BrightnessImageApp, ChiSquareIndependenceApp,
    CochranArmitageApp, CohenKappaApp, ConfidenceIntervalApp, ContrastImageApp, CpkApp,
    CropImageApp, CusumApp, DunnTestApp, EmbossImageApp, EwmaApp, FftApp, FftLowPassApp,
    FisherExactApp, FlipImageApp, GammaImageApp, GrubbsTestApp, HistogramApp, HueImageApp,
    KMeansApp, MedianImageApp, MovingAverageApp, OddsRatioApp, OneSampleTTestApp, OutlierApp,
    PcaApp, PeakAnalysisApp, PixelateImageApp, PlotApp, PolynomialFitApp, PosterizeImageApp,
    ResizeImageApp, RiskDifferenceApp, RocAucApp, RotateImageApp, SaturationImageApp,
    ScheffeTestApp, SepiaImageApp, ShapiroFranciaApp, ShapiroWilkApp, SharpenImageApp,
    SobelImageApp, SolarizeImageApp, ThresholdImageApp, TwoProportionZTestApp, TwoWayAnovaApp,
    ZTestApp,
};

struct GpuiPlotAppsView {
    apps: Vec<(String, String, String)>,
    project: Project,
    results: Vec<gpui_plot_apps::AppResult>,
    threshold: u8,
    blur_radius: usize,
    histogram_bins: usize,
    median_radius: usize,
    moving_average_window: usize,
    fft_cutoff: usize,
    outlier_threshold: f64,
    cpk_lower: f64,
    cpk_upper: f64,
    polynomial_degree: usize,
    peak_min_height: f64,
    peak_min_distance: usize,
    sobel_threshold: u8,
    fft_peaks: usize,
    autocorrelation_max_lag: usize,
    contrast_factor: f32,
    brightness_offset: f32,
    gamma_value: f32,
    posterize_levels: usize,
    sharpen_strength: f32,
    emboss_strength: f32,
    solarize_threshold: u8,
    pixelate_block: usize,
    flip_horizontal: bool,
    rotate_clockwise: bool,
    resize_scale: f32,
    sepia_intensity: f32,
    saturation: f32,
    crop_margin: f32,
    hue_shift: f32,
    ewma_lambda: f32,
    cusum_target: f64,
    cusum_k: f64,
    categorical_pair: bool,
    hypothesis_mu: f64,
    confidence: f64,
    kmeans_k: usize,
    pca_standardize: bool,
    binomial_p: f64,
    grubbs_alpha: f64,
    shapiro_alpha: f64,
    shapiro_francia_alpha: f64,
    scheffe_alpha: f64,
    dunn_alpha: f64,
    batch: Vec<BatchResult>,
}

fn demo_project() -> Project {
    let table = DataTable::new("Data")
        .add_f64(
            "X",
            (0..48).map(|index| index as f64 / 4.0).collect::<Vec<_>>(),
            ColumnRole::X,
        )
        .add_f64(
            "Y",
            (0..48)
                .map(|index| {
                    let x = index as f64 / 4.0;
                    (x * 1.7).sin() * 2.0 + (x * 0.4).cos() * 0.5
                })
                .collect::<Vec<_>>(),
            ColumnRole::Y,
        )
        .add_text(
            "Group",
            (0..48)
                .map(|index| if index % 2 == 0 { "A" } else { "B" }.to_string())
                .collect::<Vec<_>>(),
            ColumnRole::Group,
        )
        .add_text(
            "Outcome",
            (0..48)
                .map(|index| if index % 3 == 0 { "X" } else { "Y" }.to_string())
                .collect::<Vec<_>>(),
            ColumnRole::Label,
        )
        .add_text(
            "Rater1",
            (0..48)
                .map(|index| if index % 2 == 0 { "A" } else { "B" }.to_string())
                .collect::<Vec<_>>(),
            ColumnRole::Label,
        )
        .add_text(
            "Rater2",
            (0..48)
                .map(|index| if index % 2 == 0 { "A" } else { "B" }.to_string())
                .collect::<Vec<_>>(),
            ColumnRole::Label,
        )
        .add_text(
            "A",
            (0..48)
                .map(|index| if index % 4 < 2 { "A1" } else { "A2" }.to_string())
                .collect::<Vec<_>>(),
            ColumnRole::Group,
        )
        .add_text(
            "B",
            (0..48)
                .map(|index| if index % 2 == 0 { "B1" } else { "B2" }.to_string())
                .collect::<Vec<_>>(),
            ColumnRole::Group,
        )
        .add_f64(
            "Time",
            (1..=48).map(|index| index as f64).collect::<Vec<_>>(),
            ColumnRole::Ignore,
        )
        .add_f64(
            "Event",
            (0..48)
                .map(|index| if index % 5 == 0 { 1.0 } else { 0.0 })
                .collect::<Vec<_>>(),
            ColumnRole::Ignore,
        );
    let pixels = (0..64)
        .map(|index| {
            let value = 40 + (index * 3 % 180) as u8;
            Color32::from_rgb(value, value / 2 + 40, 255 - value)
        })
        .collect::<Vec<_>>();
    Project::new("App Demo")
        .add_workbook(Workbook::new("Book1").add_worksheet(Worksheet::with_table("Sheet1", table)))
        .add_image(ImageData::new(8, 8, pixels))
}

impl GpuiPlotAppsView {
    fn new() -> Self {
        let registry = AppRegistry::with_builtins();
        let apps = registry
            .apps()
            .iter()
            .map(|app| {
                (
                    app.id().to_string(),
                    app.name().to_string(),
                    app.description().to_string(),
                )
            })
            .collect::<Vec<_>>();
        let project = demo_project();
        let mut view = Self {
            apps,
            project,
            results: Vec::new(),
            threshold: 128,
            blur_radius: 1,
            histogram_bins: 8,
            median_radius: 1,
            moving_average_window: 5,
            fft_cutoff: 4,
            outlier_threshold: 3.0,
            cpk_lower: 0.0,
            cpk_upper: 1.0,
            polynomial_degree: 2,
            peak_min_height: 0.0,
            peak_min_distance: 3,
            sobel_threshold: 64,
            fft_peaks: 5,
            autocorrelation_max_lag: 10,
            contrast_factor: 1.0,
            brightness_offset: 0.0,
            gamma_value: 1.0,
            posterize_levels: 8,
            sharpen_strength: 1.0,
            emboss_strength: 1.0,
            solarize_threshold: 128,
            pixelate_block: 8,
            flip_horizontal: true,
            rotate_clockwise: true,
            resize_scale: 1.0,
            sepia_intensity: 1.0,
            saturation: 1.0,
            crop_margin: 0.1,
            hue_shift: 0.0,
            ewma_lambda: 0.2,
            cusum_target: 0.0,
            cusum_k: 0.5,
            categorical_pair: false,
            hypothesis_mu: 0.0,
            confidence: 0.95,
            kmeans_k: 3,
            pca_standardize: false,
            binomial_p: 0.5,
            grubbs_alpha: 0.05,
            shapiro_alpha: 0.05,
            shapiro_francia_alpha: 0.05,
            scheffe_alpha: 0.05,
            dunn_alpha: 0.05,
            batch: Vec::new(),
        };
        view.run_all_internal();
        view
    }

    fn run_all_internal(&mut self) {
        let mut registry = AppRegistry::with_builtins();
        let ids = self
            .apps
            .iter()
            .map(|(id, _, _)| id.clone())
            .collect::<Vec<_>>();
        let mut context = AppRunContext::new(self.project.clone());
        for id in ids {
            if let Err(error) = registry.run(&id, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        }
        self.project = context.project;
        self.results = context.results;
    }

    fn run_all(&mut self, cx: &mut Context<Self>) {
        self.run_all_internal();
        cx.notify();
    }

    fn run_app(&mut self, id: String, cx: &mut Context<Self>) {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppRunContext::new(self.project.clone());
        if id == "builtin.image-blur" {
            let mut app = BlurImageApp {
                image_index: 0,
                radius: self.blur_radius,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.histogram" {
            let mut app = HistogramApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                bins: self.histogram_bins,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-median" {
            let mut app = MedianImageApp {
                image_index: 0,
                radius: self.median_radius,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-sobel" {
            let mut app = SobelImageApp {
                image_index: 0,
                threshold: self.sobel_threshold,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.moving-average" {
            let mut app = MovingAverageApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                window: self.moving_average_window,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.fft-low-pass" {
            let mut app = FftLowPassApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                cutoff: self.fft_cutoff,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.outliers" {
            let mut app = OutlierApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                threshold: self.outlier_threshold,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.cpk" {
            let mut app = CpkApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                lower: self.cpk_lower,
                upper: self.cpk_upper,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.polynomial-fit" {
            let mut app = PolynomialFitApp {
                workbook: String::new(),
                worksheet: String::new(),
                x: "X".into(),
                y: "Y".into(),
                degree: self.polynomial_degree,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.peak-analysis" {
            let mut app = PeakAnalysisApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                min_height: self.peak_min_height,
                min_distance: self.peak_min_distance,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.fft" {
            let mut app = FftApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                peaks: self.fft_peaks,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.autocorrelation" {
            let mut app = AutocorrelationApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                max_lag: self.autocorrelation_max_lag,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-contrast" {
            let mut app = ContrastImageApp {
                image_index: 0,
                factor: self.contrast_factor,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-brightness" {
            let mut app = BrightnessImageApp {
                image_index: 0,
                offset: self.brightness_offset,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-gamma" {
            let mut app = GammaImageApp {
                image_index: 0,
                gamma: self.gamma_value,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-posterize" {
            let mut app = PosterizeImageApp {
                image_index: 0,
                levels: self.posterize_levels,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-sharpen" {
            let mut app = SharpenImageApp {
                image_index: 0,
                strength: self.sharpen_strength,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-emboss" {
            let mut app = EmbossImageApp {
                image_index: 0,
                strength: self.emboss_strength,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-solarize" {
            let mut app = SolarizeImageApp {
                image_index: 0,
                threshold: self.solarize_threshold,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-pixelate" {
            let mut app = PixelateImageApp {
                image_index: 0,
                block_size: self.pixelate_block,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-flip" {
            let mut app = FlipImageApp {
                image_index: 0,
                horizontal: self.flip_horizontal,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-rotate" {
            let mut app = RotateImageApp {
                image_index: 0,
                clockwise: self.rotate_clockwise,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-resize" {
            let mut app = ResizeImageApp {
                image_index: 0,
                scale: self.resize_scale,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-sepia" {
            let mut app = SepiaImageApp {
                image_index: 0,
                intensity: self.sepia_intensity,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-saturation" {
            let mut app = SaturationImageApp {
                image_index: 0,
                saturation: self.saturation,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-crop" {
            let mut app = CropImageApp {
                image_index: 0,
                margin: self.crop_margin,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-hue" {
            let mut app = HueImageApp {
                image_index: 0,
                shift_degrees: self.hue_shift,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.ewma" {
            let mut app = EwmaApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                lambda: f64::from(self.ewma_lambda),
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.cusum" {
            let mut app = CusumApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                target: self.cusum_target,
                k: self.cusum_k,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if matches!(
            id.as_str(),
            "builtin.chi-square-independence"
                | "builtin.fisher-exact"
                | "builtin.cohen-kappa"
                | "builtin.odds-ratio"
                | "builtin.two-proportion-z"
                | "builtin.risk-difference"
                | "builtin.roc-auc"
                | "builtin.two-way-anova"
                | "builtin.cochran-armitage"
        ) {
            let (row, column) = if self.categorical_pair {
                ("Rater1", "Rater2")
            } else {
                ("Group", "Outcome")
            };
            if id == "builtin.chi-square-independence" {
                let mut app = ChiSquareIndependenceApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    row: row.into(),
                    column: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.fisher-exact" {
                let mut app = FisherExactApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    row: row.into(),
                    column: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.odds-ratio" {
                let mut app = OddsRatioApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    row: row.into(),
                    column: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.two-proportion-z" {
                let mut app = TwoProportionZTestApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    row: row.into(),
                    column: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.risk-difference" {
                let mut app = RiskDifferenceApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    row: row.into(),
                    column: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.roc-auc" {
                let mut app = RocAucApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    outcome: if self.categorical_pair {
                        "Group".into()
                    } else {
                        "Outcome".into()
                    },
                    score: "Y".into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.two-way-anova" {
                let (factor_a, factor_b) = if self.categorical_pair {
                    ("Group", "Outcome")
                } else {
                    ("A", "B")
                };
                let mut app = TwoWayAnovaApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    factor_a: factor_a.into(),
                    factor_b: factor_b.into(),
                    value: "Y".into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else if id == "builtin.cochran-armitage" {
                let mut app = CochranArmitageApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    group: row.into(),
                    outcome: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            } else {
                let mut app = CohenKappaApp {
                    workbook: String::new(),
                    worksheet: String::new(),
                    row: row.into(),
                    column: column.into(),
                };
                if let Err(error) = PlotApp::run(&mut app, &mut context) {
                    context.push_result(id.clone(), id, format!("Error: {error}"));
                }
            }
        } else if id == "builtin.z-test" {
            let mut app = ZTestApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                mu: self.hypothesis_mu,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.one-sample-t" {
            let mut app = OneSampleTTestApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                mu: self.hypothesis_mu,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.confidence-interval" {
            let mut app = ConfidenceIntervalApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                confidence: self.confidence,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.k-means" {
            let mut app = KMeansApp {
                workbook: String::new(),
                worksheet: String::new(),
                k: self.kmeans_k,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.pca" {
            let mut app = PcaApp {
                workbook: String::new(),
                worksheet: String::new(),
                standardize: self.pca_standardize,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.binomial-test" {
            let mut app = BinomialTestApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Outcome".into(),
                p: self.binomial_p,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.grubbs-test" {
            let mut app = GrubbsTestApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                alpha: self.grubbs_alpha,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.shapiro-wilk" {
            let mut app = ShapiroWilkApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                alpha: self.shapiro_alpha,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.shapiro-francia" {
            let mut app = ShapiroFranciaApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                alpha: self.shapiro_francia_alpha,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.scheffe-test" {
            let mut app = ScheffeTestApp {
                workbook: String::new(),
                worksheet: String::new(),
                group: "Group".into(),
                value: "Y".into(),
                alpha: self.scheffe_alpha,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.dunn-test" {
            let mut app = DunnTestApp {
                workbook: String::new(),
                worksheet: String::new(),
                group: "Group".into(),
                value: "Y".into(),
                alpha: self.dunn_alpha,
            };
            if let Err(error) = PlotApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if let Err(error) = registry.run(&id, &mut context) {
            context.push_result(id.clone(), id, format!("Error: {error}"));
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_blur_radius(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.blur_radius = (self.blur_radius as i16 + delta).clamp(0, 8) as usize;
        let mut app = BlurImageApp {
            image_index: 0,
            radius: self.blur_radius,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-blur", "Image Blur", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_histogram_bins(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.histogram_bins = (self.histogram_bins as i16 + delta).clamp(2, 32) as usize;
        let mut app = HistogramApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            bins: self.histogram_bins,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.histogram", "Histogram", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_median_radius(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.median_radius = (self.median_radius as i16 + delta).clamp(0, 8) as usize;
        let mut app = MedianImageApp {
            image_index: 0,
            radius: self.median_radius,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-median", "Image Median", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_moving_average_window(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.moving_average_window =
            (self.moving_average_window as i16 + delta).clamp(1, 32) as usize;
        let mut app = MovingAverageApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            window: self.moving_average_window,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.moving-average",
                "Moving Average",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_fft_cutoff(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.fft_cutoff = (self.fft_cutoff as i16 + delta).clamp(1, 64) as usize;
        let mut app = FftLowPassApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            cutoff: self.fft_cutoff,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.fft-low-pass", "FFT Low Pass", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_sobel_threshold(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.sobel_threshold = (i16::from(self.sobel_threshold) + delta).clamp(0, 255) as u8;
        let mut app = SobelImageApp {
            image_index: 0,
            threshold: self.sobel_threshold,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-sobel", "Image Sobel", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_fft_peaks(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.fft_peaks = (self.fft_peaks as i16 + delta).clamp(1, 32) as usize;
        let mut app = FftApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            peaks: self.fft_peaks,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.fft", "FFT", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_autocorrelation_max_lag(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.autocorrelation_max_lag =
            (self.autocorrelation_max_lag as i16 + delta).clamp(1, 64) as usize;
        let mut app = AutocorrelationApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            max_lag: self.autocorrelation_max_lag,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.autocorrelation",
                "Autocorrelation",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_contrast_factor(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.contrast_factor = (self.contrast_factor + delta).clamp(0.1, 3.0);
        let mut app = ContrastImageApp {
            image_index: 0,
            factor: self.contrast_factor,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-contrast",
                "Image Contrast",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_brightness_offset(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.brightness_offset = (self.brightness_offset + delta).clamp(-255.0, 255.0);
        let mut app = BrightnessImageApp {
            image_index: 0,
            offset: self.brightness_offset,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-brightness",
                "Image Brightness",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_gamma_value(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.gamma_value = (self.gamma_value + delta).clamp(0.2, 3.0);
        let mut app = GammaImageApp {
            image_index: 0,
            gamma: self.gamma_value,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-gamma", "Image Gamma", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_posterize_levels(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.posterize_levels = (self.posterize_levels as i16 + delta).clamp(2, 64) as usize;
        let mut app = PosterizeImageApp {
            image_index: 0,
            levels: self.posterize_levels,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-posterize",
                "Image Posterize",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_sharpen_strength(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.sharpen_strength = (self.sharpen_strength + delta).clamp(0.0, 2.0);
        let mut app = SharpenImageApp {
            image_index: 0,
            strength: self.sharpen_strength,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-sharpen", "Image Sharpen", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_emboss_strength(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.emboss_strength = (self.emboss_strength + delta).clamp(0.0, 2.0);
        let mut app = EmbossImageApp {
            image_index: 0,
            strength: self.emboss_strength,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-emboss", "Image Emboss", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_solarize_threshold(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.solarize_threshold = (i16::from(self.solarize_threshold) + delta).clamp(0, 255) as u8;
        let mut app = SolarizeImageApp {
            image_index: 0,
            threshold: self.solarize_threshold,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-solarize",
                "Image Solarize",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_pixelate_block(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.pixelate_block = (self.pixelate_block as i16 + delta).clamp(1, 128) as usize;
        let mut app = PixelateImageApp {
            image_index: 0,
            block_size: self.pixelate_block,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-pixelate",
                "Image Pixelate",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn toggle_flip_direction(&mut self, cx: &mut Context<Self>) {
        self.flip_horizontal = !self.flip_horizontal;
        let mut app = FlipImageApp {
            image_index: 0,
            horizontal: self.flip_horizontal,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-flip", "Image Flip", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn toggle_rotate_direction(&mut self, cx: &mut Context<Self>) {
        self.rotate_clockwise = !self.rotate_clockwise;
        let mut app = RotateImageApp {
            image_index: 0,
            clockwise: self.rotate_clockwise,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-rotate", "Image Rotate", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_resize_scale(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.resize_scale = (self.resize_scale + delta).clamp(0.05, 8.0);
        let mut app = ResizeImageApp {
            image_index: 0,
            scale: self.resize_scale,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-resize", "Image Resize", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_sepia_intensity(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.sepia_intensity = (self.sepia_intensity + delta).clamp(0.0, 1.0);
        let mut app = SepiaImageApp {
            image_index: 0,
            intensity: self.sepia_intensity,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-sepia", "Image Sepia", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_saturation(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.saturation = (self.saturation + delta).clamp(0.0, 3.0);
        let mut app = SaturationImageApp {
            image_index: 0,
            saturation: self.saturation,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-saturation",
                "Image Saturation",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_crop_margin(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.crop_margin = (self.crop_margin + delta).clamp(0.0, 0.49);
        let mut app = CropImageApp {
            image_index: 0,
            margin: self.crop_margin,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-crop", "Image Crop", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_hue_shift(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.hue_shift = (self.hue_shift + delta).clamp(-180.0, 180.0);
        let mut app = HueImageApp {
            image_index: 0,
            shift_degrees: self.hue_shift,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-hue", "Image Hue", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_ewma_lambda(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.ewma_lambda = (self.ewma_lambda + delta).clamp(0.0, 1.0);
        let mut app = EwmaApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            lambda: f64::from(self.ewma_lambda),
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.ewma", "EWMA", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_cusum_target(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.cusum_target += delta;
        self.run_cusum(cx);
    }

    fn adjust_cusum_k(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.cusum_k = (self.cusum_k + delta).clamp(0.0, 5.0);
        self.run_cusum(cx);
    }

    fn run_cusum(&mut self, cx: &mut Context<Self>) {
        let mut app = CusumApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            target: self.cusum_target,
            k: self.cusum_k,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.cusum", "CUSUM", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn toggle_categorical_pair(&mut self, cx: &mut Context<Self>) {
        self.categorical_pair = !self.categorical_pair;
        cx.notify();
    }

    fn adjust_hypothesis_mu(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.hypothesis_mu += delta;
        cx.notify();
    }

    fn adjust_confidence(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.confidence = (self.confidence + delta).clamp(0.5, 0.999);
        cx.notify();
    }

    fn adjust_kmeans_k(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.kmeans_k = (self.kmeans_k as i16 + delta).clamp(1, 20) as usize;
        cx.notify();
    }

    fn toggle_pca_standardize(&mut self, cx: &mut Context<Self>) {
        self.pca_standardize = !self.pca_standardize;
        cx.notify();
    }

    fn adjust_binomial_p(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.binomial_p = (self.binomial_p + delta).clamp(0.01, 0.99);
        cx.notify();
    }

    fn adjust_grubbs_alpha(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.grubbs_alpha = (self.grubbs_alpha + delta).clamp(0.01, 0.2);
        cx.notify();
    }

    fn adjust_shapiro_alpha(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.shapiro_alpha = (self.shapiro_alpha + delta).clamp(0.01, 0.2);
        cx.notify();
    }

    fn adjust_shapiro_francia_alpha(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.shapiro_francia_alpha = (self.shapiro_francia_alpha + delta).clamp(0.01, 0.2);
        cx.notify();
    }

    fn adjust_scheffe_alpha(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.scheffe_alpha = (self.scheffe_alpha + delta).clamp(0.01, 0.2);
        cx.notify();
    }

    fn adjust_dunn_alpha(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.dunn_alpha = (self.dunn_alpha + delta).clamp(0.01, 0.2);
        cx.notify();
    }

    fn adjust_outlier_threshold(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.outlier_threshold = (self.outlier_threshold + delta).clamp(0.5, 10.0);
        let mut app = OutlierApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            threshold: self.outlier_threshold,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.outliers", "Outlier Detection", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn run_cpk(&mut self, lower: f64, upper: f64, cx: &mut Context<Self>) {
        let mut app = CpkApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            lower,
            upper,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.cpk", "Process Capability", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_polynomial_degree(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.polynomial_degree = (self.polynomial_degree as i16 + delta).clamp(1, 10) as usize;
        let mut app = PolynomialFitApp {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
            degree: self.polynomial_degree,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.polynomial-fit",
                "Polynomial Fit",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn run_peak(&mut self, height: f64, distance: usize, cx: &mut Context<Self>) {
        let mut app = PeakAnalysisApp {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            min_height: height,
            min_distance: distance,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result("builtin.peak-analysis", "Peak Analysis", error.to_string());
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn adjust_threshold(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.threshold = (i16::from(self.threshold) + delta).clamp(0, 255) as u8;
        let mut app = ThresholdImageApp {
            image_index: 0,
            level: self.threshold,
        };
        let mut context = AppRunContext::new(self.project.clone());
        if let Err(error) = PlotApp::run(&mut app, &mut context) {
            context.push_result(
                "builtin.image-threshold",
                "Image Threshold",
                error.to_string(),
            );
        }
        self.project = context.project;
        self.results = context.results;
        cx.notify();
    }

    fn run_batch(&mut self, cx: &mut Context<Self>) {
        let ids = self
            .apps
            .iter()
            .map(|(id, _, _)| id.clone())
            .collect::<Vec<_>>();
        let job = BatchJob::new("Batch1", self.project.clone(), ids);
        let mut registry = AppRegistry::with_builtins();
        self.batch = BatchRunner::new().add_job(job).run(&mut registry);
        cx.notify();
    }

    fn app_button(
        &self,
        index: usize,
        id: String,
        name: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(("gpui-plot-app", index))
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .bg(gpui::rgb(0x2a2a2a))
            .text_color(gpui::rgb(0xc8c8c8))
            .on_click(cx.listener(move |view, _, _, cx| view.run_app(id.clone(), cx)))
            .child(name)
            .into_any_element()
    }
}

impl Render for GpuiPlotAppsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(gpui::rgb(0x1e1e1e))
            .text_color(gpui::rgb(0xd4d4d4))
            .child(div().text_xl().child("OriginPro Apps Test"))
            .child(
                div()
                    .text_xs()
                    .text_color(gpui::rgb(0x8a8a8a))
                    .child(format!(
                        "{} built-in apps, {} results",
                        self.apps.len(),
                        self.results.len()
                    )),
            );
        let mut buttons = div().flex().flex_wrap().gap_2();
        for (index, (id, name, _)) in self.apps.iter().enumerate() {
            buttons = buttons.child(self.app_button(index, id.clone(), name.clone(), cx));
        }
        buttons = buttons.child(
            div()
                .id("gpui-plot-apps-run-all")
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .bg(gpui::rgb(0x2f6feb))
                .text_color(gpui::rgb(0xffffff))
                .on_click(cx.listener(|view, _, _, cx| view.run_all(cx)))
                .child("Run All"),
        );
        buttons = buttons.child(
            div()
                .id("gpui-plot-apps-run-batch")
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .bg(gpui::rgb(0x6a4c93))
                .text_color(gpui::rgb(0xffffff))
                .on_click(cx.listener(|view, _, _, cx| view.run_batch(cx)))
                .child("Run Batch"),
        );
        page = page.child(buttons);
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Threshold level: {}", self.threshold)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-threshold-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_threshold(-16, cx)))
                        .child("-16"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-threshold-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_threshold(16, cx)))
                        .child("+16"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Blur radius: {}", self.blur_radius)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-blur-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_blur_radius(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-blur-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_blur_radius(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Histogram bins: {}", self.histogram_bins)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-histogram-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_histogram_bins(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-histogram-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_histogram_bins(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Median radius: {}", self.median_radius)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-median-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_median_radius(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-median-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_median_radius(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(div().text_sm().child(format!(
                    "Moving average window: {}",
                    self.moving_average_window
                )))
                .child(
                    div()
                        .id("gpui-plot-apps-ma-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_moving_average_window(-1, cx)),
                        )
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-ma-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_moving_average_window(1, cx)),
                        )
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("FFT low-pass cutoff: {}", self.fft_cutoff)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-fft-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_fft_cutoff(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-fft-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_fft_cutoff(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Outlier threshold: {:.2}", self.outlier_threshold)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-outlier-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_outlier_threshold(-0.5, cx)),
                        )
                        .child("-0.5"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-outlier-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_outlier_threshold(0.5, cx)),
                        )
                        .child("+0.5"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Cpk lower: {:.2}", self.cpk_lower)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cpk-lower-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let lower = (view.cpk_lower - 0.1).max(-100.0);
                            let upper = view.cpk_upper;
                            view.cpk_lower = lower;
                            view.run_cpk(lower, upper, cx);
                        }))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cpk-lower-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let lower = (view.cpk_lower + 0.1).min(view.cpk_upper - 0.1);
                            let upper = view.cpk_upper;
                            view.cpk_lower = lower;
                            view.run_cpk(lower, upper, cx);
                        }))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Cpk upper: {:.2}", self.cpk_upper)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cpk-upper-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let upper = (view.cpk_upper - 0.1).max(view.cpk_lower + 0.1);
                            let lower = view.cpk_lower;
                            view.cpk_upper = upper;
                            view.run_cpk(lower, upper, cx);
                        }))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cpk-upper-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let upper = (view.cpk_upper + 0.1).min(100.0);
                            let lower = view.cpk_lower;
                            view.cpk_upper = upper;
                            view.run_cpk(lower, upper, cx);
                        }))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Polynomial degree: {}", self.polynomial_degree)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-poly-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_polynomial_degree(-1, cx)),
                        )
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-poly-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_polynomial_degree(1, cx)),
                        )
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Peak min height: {:.2}", self.peak_min_height)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-peak-height-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let height = (view.peak_min_height - 0.1).max(0.0);
                            let distance = view.peak_min_distance;
                            view.peak_min_height = height;
                            view.run_peak(height, distance, cx);
                        }))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-peak-height-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let height = (view.peak_min_height + 0.1).min(100.0);
                            let distance = view.peak_min_distance;
                            view.peak_min_height = height;
                            view.run_peak(height, distance, cx);
                        }))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Peak min distance: {}", self.peak_min_distance)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-peak-distance-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let distance = view.peak_min_distance.saturating_sub(1).max(1);
                            let height = view.peak_min_height;
                            view.peak_min_distance = distance;
                            view.run_peak(height, distance, cx);
                        }))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-peak-distance-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| {
                            let distance = (view.peak_min_distance + 1).min(100);
                            let height = view.peak_min_height;
                            view.peak_min_distance = distance;
                            view.run_peak(height, distance, cx);
                        }))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Sobel threshold: {}", self.sobel_threshold)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-sobel-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_sobel_threshold(-16, cx)),
                        )
                        .child("-16"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-sobel-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_sobel_threshold(16, cx)))
                        .child("+16"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("FFT peaks: {}", self.fft_peaks)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-fft-peaks-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_fft_peaks(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-fft-peaks-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_fft_peaks(1, cx)))
                        .child("+1"),
                ),
        );
        page =
            page.child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().text_sm().child(format!(
                        "Autocorrelation max lag: {}",
                        self.autocorrelation_max_lag
                    )))
                    .child(
                        div()
                            .id("gpui-plot-apps-autocorr-down")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(gpui::rgb(0x2a2a2a))
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_autocorrelation_max_lag(-1, cx)
                            }))
                            .child("-1"),
                    )
                    .child(
                        div()
                            .id("gpui-plot-apps-autocorr-up")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(gpui::rgb(0x2a2a2a))
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_autocorrelation_max_lag(1, cx)
                            }))
                            .child("+1"),
                    ),
            );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Contrast factor: {:.2}", self.contrast_factor)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-contrast-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_contrast_factor(-0.1, cx)),
                        )
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-contrast-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_contrast_factor(0.1, cx)),
                        )
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Brightness offset: {:.0}", self.brightness_offset)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-brightness-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_brightness_offset(-16.0, cx)),
                        )
                        .child("-16"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-brightness-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_brightness_offset(16.0, cx)),
                        )
                        .child("+16"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Gamma: {:.2}", self.gamma_value)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-gamma-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_gamma_value(-0.1, cx)))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-gamma-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_gamma_value(0.1, cx)))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Posterize levels: {}", self.posterize_levels)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-posterize-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_posterize_levels(-1, cx)),
                        )
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-posterize-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_posterize_levels(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Sharpen strength: {:.2}", self.sharpen_strength)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-sharpen-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_sharpen_strength(-0.1, cx)),
                        )
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-sharpen-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_sharpen_strength(0.1, cx)),
                        )
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Emboss strength: {:.2}", self.emboss_strength)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-emboss-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_emboss_strength(-0.1, cx)),
                        )
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-emboss-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_emboss_strength(0.1, cx)),
                        )
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Solarize threshold: {}", self.solarize_threshold)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-solarize-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_solarize_threshold(-16, cx)),
                        )
                        .child("-16"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-solarize-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_solarize_threshold(16, cx)),
                        )
                        .child("+16"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Pixelate block: {}", self.pixelate_block)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-pixelate-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_pixelate_block(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-pixelate-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_pixelate_block(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(div().text_sm().child(format!(
                    "Flip: {}",
                    if self.flip_horizontal {
                        "horizontal"
                    } else {
                        "vertical"
                    }
                )))
                .child(
                    div()
                        .id("gpui-plot-apps-flip-toggle")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.toggle_flip_direction(cx)))
                        .child("Toggle"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(div().text_sm().child(format!(
                    "Rotate: {}",
                    if self.rotate_clockwise {
                        "clockwise"
                    } else {
                        "counterclockwise"
                    }
                )))
                .child(
                    div()
                        .id("gpui-plot-apps-rotate-toggle")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.toggle_rotate_direction(cx)))
                        .child("Toggle"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Resize scale: {:.2}", self.resize_scale)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-resize-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_resize_scale(-0.1, cx)))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-resize-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_resize_scale(0.1, cx)))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Sepia intensity: {:.2}", self.sepia_intensity)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-sepia-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_sepia_intensity(-0.1, cx)),
                        )
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-sepia-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_sepia_intensity(0.1, cx)),
                        )
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Saturation: {:.2}", self.saturation)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-saturation-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_saturation(-0.1, cx)))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-saturation-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_saturation(0.1, cx)))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Crop margin: {:.2}", self.crop_margin)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-crop-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_crop_margin(-0.05, cx)))
                        .child("-0.05"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-crop-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_crop_margin(0.05, cx)))
                        .child("+0.05"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Hue shift: {:.0}", self.hue_shift)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-hue-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_hue_shift(-15.0, cx)))
                        .child("-15"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-hue-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_hue_shift(15.0, cx)))
                        .child("+15"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("EWMA lambda: {:.2}", self.ewma_lambda)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-ewma-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_ewma_lambda(-0.05, cx)))
                        .child("-0.05"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-ewma-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_ewma_lambda(0.05, cx)))
                        .child("+0.05"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("CUSUM target: {:.2}", self.cusum_target)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cusum-target-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_cusum_target(-1.0, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cusum-target-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_cusum_target(1.0, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("CUSUM k: {:.2}", self.cusum_k)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cusum-k-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_cusum_k(-0.1, cx)))
                        .child("-0.1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-cusum-k-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_cusum_k(0.1, cx)))
                        .child("+0.1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(div().text_sm().child(format!(
                    "Categorical pair: {}",
                    if self.categorical_pair {
                        "Rater1/Rater2"
                    } else {
                        "Group/Outcome"
                    }
                )))
                .child(
                    div()
                        .id("gpui-plot-apps-categorical-pair")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.toggle_categorical_pair(cx)))
                        .child("Swap"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Hypothesis mu: {:.2}", self.hypothesis_mu)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-mu-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_hypothesis_mu(-0.5, cx)))
                        .child("-0.5"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-mu-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_hypothesis_mu(0.5, cx)))
                        .child("+0.5"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Confidence: {:.2}", self.confidence)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-confidence-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_confidence(-0.05, cx)))
                        .child("-0.05"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-confidence-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_confidence(0.05, cx)))
                        .child("+0.05"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("K-Means k: {}", self.kmeans_k)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-kmeans-k-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_kmeans_k(-1, cx)))
                        .child("-1"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-kmeans-k-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_kmeans_k(1, cx)))
                        .child("+1"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(div().text_sm().child(format!(
                    "PCA standardize: {}",
                    if self.pca_standardize { "on" } else { "off" }
                )))
                .child(
                    div()
                        .id("gpui-plot-apps-pca-standardize")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.toggle_pca_standardize(cx)))
                        .child("Toggle"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Binomial p: {:.2}", self.binomial_p)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-binomial-p-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_binomial_p(-0.05, cx)))
                        .child("-0.05"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-binomial-p-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_binomial_p(0.05, cx)))
                        .child("+0.05"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Grubbs alpha: {:.2}", self.grubbs_alpha)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-grubbs-alpha-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_grubbs_alpha(-0.01, cx)))
                        .child("-0.01"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-grubbs-alpha-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_grubbs_alpha(0.01, cx)))
                        .child("+0.01"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Shapiro alpha: {:.2}", self.shapiro_alpha)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-shapiro-alpha-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_shapiro_alpha(-0.01, cx)),
                        )
                        .child("-0.01"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-shapiro-alpha-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_shapiro_alpha(0.01, cx)))
                        .child("+0.01"),
                ),
        );
        page =
            page.child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().text_sm().child(format!(
                        "Shapiro-Francia alpha: {:.2}",
                        self.shapiro_francia_alpha
                    )))
                    .child(
                        div()
                            .id("gpui-plot-apps-shapiro-francia-alpha-down")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(gpui::rgb(0x2a2a2a))
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_shapiro_francia_alpha(-0.01, cx)
                            }))
                            .child("-0.01"),
                    )
                    .child(
                        div()
                            .id("gpui-plot-apps-shapiro-francia-alpha-up")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(gpui::rgb(0x2a2a2a))
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_shapiro_francia_alpha(0.01, cx)
                            }))
                            .child("+0.01"),
                    ),
            );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Scheffe alpha: {:.2}", self.scheffe_alpha)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-scheffe-alpha-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(
                            cx.listener(|view, _, _, cx| view.adjust_scheffe_alpha(-0.01, cx)),
                        )
                        .child("-0.01"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-scheffe-alpha-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_scheffe_alpha(0.01, cx)))
                        .child("+0.01"),
                ),
        );
        page = page.child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .child(format!("Dunn alpha: {:.2}", self.dunn_alpha)),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-dunn-alpha-down")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_dunn_alpha(-0.01, cx)))
                        .child("-0.01"),
                )
                .child(
                    div()
                        .id("gpui-plot-apps-dunn-alpha-up")
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .bg(gpui::rgb(0x2a2a2a))
                        .on_click(cx.listener(|view, _, _, cx| view.adjust_dunn_alpha(0.01, cx)))
                        .child("+0.01"),
                ),
        );
        for (id, name, description) in &self.apps {
            page = page.child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().text_sm().child(name.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(gpui::rgb(0x8a8a8a))
                            .child(format!("{id} — {description}")),
                    ),
            );
        }
        page = page.child(div().h(px(1.)).bg(gpui::rgb(0x3a3a3a)));
        for result in &self.results {
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().child(result.title.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(gpui::rgb(0xb0b0b0))
                            .child(result.text.clone()),
                    ),
            );
        }
        if !self.batch.is_empty() {
            page = page.child(
                div()
                    .text_sm()
                    .child(format!("Batch results: {}", self.batch.len())),
            );
            for batch in &self.batch {
                for result in &batch.results {
                    page = page.child(div().text_xs().child(format!(
                        "{} / {}: {}",
                        batch.name, result.title, result.text
                    )));
                }
                if let Some(error) = &batch.error {
                    page = page.child(
                        div()
                            .text_xs()
                            .text_color(gpui::rgb(0xf48771))
                            .child(format!("{}: {}", batch.name, error)),
                    );
                }
            }
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_project_has_categorical_columns() {
        let project = demo_project();
        let table = &project
            .workbook("Book1")
            .unwrap()
            .worksheet("Sheet1")
            .unwrap()
            .table;
        for name in ["Group", "Outcome", "Rater1", "Rater2", "A", "B"] {
            assert!(
                table
                    .column(name)
                    .and_then(|column| column.values.as_strings())
                    .is_some(),
                "missing categorical column {name}"
            );
        }
        for name in ["Time", "Event"] {
            assert!(
                table
                    .column(name)
                    .and_then(|column| column.values.as_f64())
                    .is_some(),
                "missing numeric column {name}"
            );
        }
    }
}

pub fn open_later(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(16))
            .await;
        cx.update(open);
    })
    .detach();
}

pub fn open(cx: &mut App) {
    if cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<GpuiPlotAppsView>())
        .is_some()
    {
        return;
    }
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("GPUI Plot Apps Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(760.)), cx)),
        kind: WindowKind::Normal,
        focus: true,
        ..Default::default()
    };
    if let Err(error) = cx.open_window(options, |_, cx| cx.new(|_| GpuiPlotAppsView::new())) {
        log::error!("[gpui-plot-apps] could not open window: {error}");
    }
}

pub fn init(cx: &mut App) {
    if std::env::var("ZED_GPUI_PLOT_APPS").is_ok_and(|value| value != "0") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1200))
                .await;
            cx.update(open_later);
        })
        .detach();
    }
}
