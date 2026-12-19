//! OriginPro App 测试窗口。
//!
//! 创建示例项目，列出内置 App，并支持逐个运行和全部运行。

use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TitlebarOptions,
    Window, WindowBounds, WindowKind, WindowOptions, div, px, size,
};
use gpui_plot::{Color32, ColumnRole, DataTable, ImageData, Project, Workbook, Worksheet};
use gpui_plot_apps::{
    App as OriginApp, AppContext, AppRegistry, BatchJob, BatchResult, BatchRunner, BlurImageApp,
    CpkApp, FftLowPassApp, HistogramApp, MedianImageApp, MovingAverageApp, OutlierApp,
    PeakAnalysisApp, PolynomialFitApp, ThresholdImageApp,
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
        let mut context = AppContext::new(self.project.clone());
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
        let mut context = AppContext::new(self.project.clone());
        if id == "builtin.image-blur" {
            let mut app = BlurImageApp {
                image_index: 0,
                radius: self.blur_radius,
            };
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.histogram" {
            let mut app = HistogramApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                bins: self.histogram_bins,
            };
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.image-median" {
            let mut app = MedianImageApp {
                image_index: 0,
                radius: self.median_radius,
            };
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.moving-average" {
            let mut app = MovingAverageApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                window: self.moving_average_window,
            };
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.fft-low-pass" {
            let mut app = FftLowPassApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                cutoff: self.fft_cutoff,
            };
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
                context.push_result(id.clone(), id, format!("Error: {error}"));
            }
        } else if id == "builtin.outliers" {
            let mut app = OutlierApp {
                workbook: String::new(),
                worksheet: String::new(),
                column: "Y".into(),
                threshold: self.outlier_threshold,
            };
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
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
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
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
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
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
            if let Err(error) = OriginApp::run(&mut app, &mut context) {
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-blur", "Image Blur", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.histogram", "Histogram", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-median", "Image Median", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.moving-average", "Moving Average", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.fft-low-pass", "FFT Low Pass", error);
        }
        self.project = context.project;
        self.results = context.results;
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.outliers", "Outlier Detection", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.cpk", "Process Capability", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.polynomial-fit", "Polynomial Fit", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.peak-analysis", "Peak Analysis", error);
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
        let mut context = AppContext::new(self.project.clone());
        if let Err(error) = OriginApp::run(&mut app, &mut context) {
            context.push_result("builtin.image-threshold", "Image Threshold", error);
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
