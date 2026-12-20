//! OriginPro App 框架。
//!
//! 提供 App 注册、上下文、运行结果以及内置的分析 App。

use ecolor::Color32;
use gpui_plot_analysis::{fit, image as image_ops, signal, stats};
use gpui_plot_core::{ColumnRole, ImageData, Project};
use std::collections::{BTreeMap, BTreeSet};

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
    /// 边缘阈值。
    pub threshold: u8,
}

impl SobelImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            threshold: 64,
        }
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
        let pixels = result
            .pixels
            .iter()
            .map(|color| {
                let luma = (u32::from(color.r()) * 299
                    + u32::from(color.g()) * 587
                    + u32::from(color.b()) * 114)
                    / 1000;
                if luma >= u32::from(self.threshold) {
                    Color32::from_rgb(255, 255, 255)
                } else {
                    Color32::from_rgb(0, 0, 0)
                }
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(result.width, result.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像对比度 App。
pub struct ContrastImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 对比度系数。
    pub factor: f32,
}

impl ContrastImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            factor: 1.0,
        }
    }
}

impl Default for ContrastImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ContrastImageApp {
    fn id(&self) -> &str {
        "builtin.image-contrast"
    }

    fn name(&self) -> &str {
        "Image Contrast"
    }

    fn description(&self) -> &str {
        "调整图像对比度"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let factor = self.factor.clamp(0.1, 3.0);
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let channel = |value: u8| {
                    (((f32::from(value) - 128.0) * factor) + 128.0).clamp(0.0, 255.0) as u8
                };
                Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\nfactor = {factor:.2}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像亮度 App。
pub struct BrightnessImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 亮度偏移。
    pub offset: f32,
}

impl BrightnessImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            offset: 0.0,
        }
    }
}

impl Default for BrightnessImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BrightnessImageApp {
    fn id(&self) -> &str {
        "builtin.image-brightness"
    }

    fn name(&self) -> &str {
        "Image Brightness"
    }

    fn description(&self) -> &str {
        "调整图像亮度"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let offset = self.offset.clamp(-255.0, 255.0);
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let channel = |value: u8| (f32::from(value) + offset).clamp(0.0, 255.0) as u8;
                Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\noffset = {offset:.1}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像伽马 App。
pub struct GammaImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 伽马值。
    pub gamma: f32,
}

impl GammaImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            gamma: 1.0,
        }
    }
}

impl Default for GammaImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for GammaImageApp {
    fn id(&self) -> &str {
        "builtin.image-gamma"
    }

    fn name(&self) -> &str {
        "Image Gamma"
    }

    fn description(&self) -> &str {
        "图像伽马校正"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let gamma = self.gamma.clamp(0.2, 3.0);
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let channel = |value: u8| {
                    ((f32::from(value) / 255.0).powf(gamma) * 255.0).clamp(0.0, 255.0) as u8
                };
                Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\ngamma = {gamma:.2}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像色调分离 App。
pub struct PosterizeImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 色阶数量。
    pub levels: usize,
}

impl PosterizeImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            levels: 8,
        }
    }
}

impl Default for PosterizeImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PosterizeImageApp {
    fn id(&self) -> &str {
        "builtin.image-posterize"
    }

    fn name(&self) -> &str {
        "Image Posterize"
    }

    fn description(&self) -> &str {
        "图像色调分离"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let levels = self.levels.clamp(2, 64);
        let divisor = (levels - 1) as f32;
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let channel = |value: u8| {
                    let normalized = f32::from(value) / 255.0;
                    ((normalized * divisor).round() / divisor * 255.0).clamp(0.0, 255.0) as u8
                };
                Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\nlevels = {levels}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像锐化 App。
pub struct SharpenImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 锐化强度。
    pub strength: f32,
}

impl SharpenImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            strength: 1.0,
        }
    }
}

impl Default for SharpenImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SharpenImageApp {
    fn id(&self) -> &str {
        "builtin.image-sharpen"
    }

    fn name(&self) -> &str {
        "Image Sharpen"
    }

    fn description(&self) -> &str {
        "拉普拉斯锐化"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let strength = self.strength.clamp(0.0, 2.0);
        let width = image.width;
        let height = image.height;
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut rgb = [0.0_f32; 3];
                let center = image
                    .pixel(x, y)
                    .ok_or("image pixel out of range")?
                    .to_array();
                for (channel, value) in rgb.iter_mut().enumerate() {
                    *value = f32::from(center[channel]) * (1.0 + 4.0 * strength);
                    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let nx = x as isize + dx;
                        let ny = y as isize + dy;
                        if nx >= 0 && ny >= 0 {
                            if let Some(neighbor) = image.pixel(nx as usize, ny as usize) {
                                *value -= f32::from(neighbor.to_array()[channel]) * strength;
                            }
                        }
                    }
                }
                pixels.push(Color32::from_rgb(
                    rgb[0].clamp(0.0, 255.0) as u8,
                    rgb[1].clamp(0.0, 255.0) as u8,
                    rgb[2].clamp(0.0, 255.0) as u8,
                ));
            }
        }
        let result = ImageData::new(width, height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\nstrength = {strength:.2}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像浮雕 App。
pub struct EmbossImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 浮雕强度。
    pub strength: f32,
}

impl EmbossImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            strength: 1.0,
        }
    }
}

impl Default for EmbossImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for EmbossImageApp {
    fn id(&self) -> &str {
        "builtin.image-emboss"
    }

    fn name(&self) -> &str {
        "Image Emboss"
    }

    fn description(&self) -> &str {
        "图像浮雕"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let strength = self.strength.clamp(0.0, 2.0);
        let width = image.width;
        let height = image.height;
        let kernel = [[-2.0_f32, -1.0, 0.0], [-1.0, 0.0, 1.0], [0.0, 1.0, 2.0]];
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = 0.0_f32;
                for (dy, row) in kernel.iter().enumerate() {
                    for (dx, weight) in row.iter().enumerate() {
                        let nx = (x as isize + dx as isize - 1).clamp(0, width as isize - 1);
                        let ny = (y as isize + dy as isize - 1).clamp(0, height as isize - 1);
                        let color = image
                            .pixel(nx as usize, ny as usize)
                            .ok_or("image pixel out of range")?
                            .to_array();
                        let luma = f32::from(color[0]) * 0.299
                            + f32::from(color[1]) * 0.587
                            + f32::from(color[2]) * 0.114;
                        sum += luma * weight;
                    }
                }
                let value = (128.0 + sum * strength).clamp(0.0, 255.0) as u8;
                pixels.push(Color32::from_rgb(value, value, value));
            }
        }
        let result = ImageData::new(width, height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\nstrength = {strength:.2}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像曝光过度（Solarize）App。
pub struct SolarizeImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 反相阈值。
    pub threshold: u8,
}

impl SolarizeImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            threshold: 128,
        }
    }
}

impl Default for SolarizeImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SolarizeImageApp {
    fn id(&self) -> &str {
        "builtin.image-solarize"
    }

    fn name(&self) -> &str {
        "Image Solarize"
    }

    fn description(&self) -> &str {
        "图像曝光过度效果"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let threshold = self.threshold;
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let channel = |value: u8| {
                    if value > threshold {
                        255 - value
                    } else {
                        value
                    }
                };
                Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\nthreshold = {threshold}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像像素化 App。
pub struct PixelateImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 像素块边长。
    pub block_size: usize,
}

impl PixelateImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            block_size: 8,
        }
    }
}

impl Default for PixelateImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PixelateImageApp {
    fn id(&self) -> &str {
        "builtin.image-pixelate"
    }

    fn name(&self) -> &str {
        "Image Pixelate"
    }

    fn description(&self) -> &str {
        "图像像素化"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let block = self.block_size.clamp(1, 128);
        let mut pixels = vec![Color32::from_rgb(0, 0, 0); image.width * image.height];
        for block_y in (0..image.height).step_by(block) {
            for block_x in (0..image.width).step_by(block) {
                let end_x = (block_x + block).min(image.width);
                let end_y = (block_y + block).min(image.height);
                let mut sum = [0_u32; 3];
                let mut count = 0_u32;
                for y in block_y..end_y {
                    for x in block_x..end_x {
                        if let Some(color) = image.pixel(x, y) {
                            sum[0] += u32::from(color.r());
                            sum[1] += u32::from(color.g());
                            sum[2] += u32::from(color.b());
                            count += 1;
                        }
                    }
                }
                if count == 0 {
                    continue;
                }
                let color = Color32::from_rgb(
                    (sum[0] / count) as u8,
                    (sum[1] / count) as u8,
                    (sum[2] / count) as u8,
                );
                for y in block_y..end_y {
                    for x in block_x..end_x {
                        pixels[y * image.width + x] = color;
                    }
                }
            }
        }
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\nblock = {block}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像翻转 App。
pub struct FlipImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// true 为水平翻转，false 为垂直翻转。
    pub horizontal: bool,
}

impl FlipImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            horizontal: true,
        }
    }
}

impl Default for FlipImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for FlipImageApp {
    fn id(&self) -> &str {
        "builtin.image-flip"
    }

    fn name(&self) -> &str {
        "Image Flip"
    }

    fn description(&self) -> &str {
        "图像水平/垂直翻转"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let mut pixels = Vec::with_capacity(image.width * image.height);
        for y in 0..image.height {
            for x in 0..image.width {
                let source_x = if self.horizontal {
                    image.width - 1 - x
                } else {
                    x
                };
                let source_y = if self.horizontal {
                    y
                } else {
                    image.height - 1 - y
                };
                pixels.push(
                    image
                        .pixel(source_x, source_y)
                        .ok_or("image pixel out of range")?,
                );
            }
        }
        let result = ImageData::new(image.width, image.height, pixels);
        let direction = if self.horizontal {
            "horizontal"
        } else {
            "vertical"
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\ndirection = {direction}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像旋转 App。
pub struct RotateImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// true 为顺时针 90°，false 为逆时针 90°。
    pub clockwise: bool,
}

impl RotateImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            clockwise: true,
        }
    }
}

impl Default for RotateImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for RotateImageApp {
    fn id(&self) -> &str {
        "builtin.image-rotate"
    }

    fn name(&self) -> &str {
        "Image Rotate"
    }

    fn description(&self) -> &str {
        "图像顺时针/逆时针旋转 90°"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let width = image.height;
        let height = image.width;
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let (source_x, source_y) = if self.clockwise {
                    (y, image.height - 1 - x)
                } else {
                    (image.width - 1 - y, x)
                };
                pixels.push(
                    image
                        .pixel(source_x, source_y)
                        .ok_or("image pixel out of range")?,
                );
            }
        }
        let result = ImageData::new(width, height, pixels);
        let direction = if self.clockwise {
            "clockwise"
        } else {
            "counterclockwise"
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\ndirection = {direction}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像缩放 App。
pub struct ResizeImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 缩放比例。
    pub scale: f32,
}

impl ResizeImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            scale: 1.0,
        }
    }
}

impl Default for ResizeImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ResizeImageApp {
    fn id(&self) -> &str {
        "builtin.image-resize"
    }

    fn name(&self) -> &str {
        "Image Resize"
    }

    fn description(&self) -> &str {
        "图像最近邻缩放"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let scale = self.scale.clamp(0.05, 8.0);
        let width = ((image.width as f32 * scale).round() as usize).max(1);
        let height = ((image.height as f32 * scale).round() as usize).max(1);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            let source_y = (y as f32 * image.height as f32 / height as f32) as usize;
            for x in 0..width {
                let source_x = (x as f32 * image.width as f32 / width as f32) as usize;
                pixels.push(
                    image
                        .pixel(source_x, source_y)
                        .ok_or("image pixel out of range")?,
                );
            }
        }
        let result = ImageData::new(width, height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\nscale = {scale:.2}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像棕褐色（Sepia）App。
pub struct SepiaImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 棕褐色强度。
    pub intensity: f32,
}

impl SepiaImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            intensity: 1.0,
        }
    }
}

impl Default for SepiaImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SepiaImageApp {
    fn id(&self) -> &str {
        "builtin.image-sepia"
    }

    fn name(&self) -> &str {
        "Image Sepia"
    }

    fn description(&self) -> &str {
        "图像棕褐色效果"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let intensity = self.intensity.clamp(0.0, 1.0);
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let r = f32::from(color.r());
                let g = f32::from(color.g());
                let b = f32::from(color.b());
                let sepia = [
                    (0.393 * r + 0.769 * g + 0.189 * b).clamp(0.0, 255.0),
                    (0.349 * r + 0.686 * g + 0.168 * b).clamp(0.0, 255.0),
                    (0.272 * r + 0.534 * g + 0.131 * b).clamp(0.0, 255.0),
                ];
                let blend = |original: f32, sepia: f32| {
                    (original * (1.0 - intensity) + sepia * intensity) as u8
                };
                Color32::from_rgb(blend(r, sepia[0]), blend(g, sepia[1]), blend(b, sepia[2]))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\nintensity = {intensity:.2}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像饱和度 App。
pub struct SaturationImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 饱和度系数。
    pub saturation: f32,
}

impl SaturationImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            saturation: 1.0,
        }
    }
}

impl Default for SaturationImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SaturationImageApp {
    fn id(&self) -> &str {
        "builtin.image-saturation"
    }

    fn name(&self) -> &str {
        "Image Saturation"
    }

    fn description(&self) -> &str {
        "图像饱和度调整"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let saturation = self.saturation.clamp(0.0, 3.0);
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let r = f32::from(color.r());
                let g = f32::from(color.g());
                let b = f32::from(color.b());
                let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                let channel =
                    |value: f32| (luma + (value - luma) * saturation).clamp(0.0, 255.0) as u8;
                Color32::from_rgb(channel(r), channel(g), channel(b))
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "{} x {}\nsaturation = {saturation:.2}",
                result.width, result.height
            ),
        );
        context.project.images.push(result);
        Ok(())
    }
}

/// 图像色相旋转 App。
pub struct HueImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 色相旋转角度（度）。
    pub shift_degrees: f32,
}

impl HueImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            shift_degrees: 0.0,
        }
    }
}

impl Default for HueImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for HueImageApp {
    fn id(&self) -> &str {
        "builtin.image-hue"
    }

    fn name(&self) -> &str {
        "Image Hue"
    }

    fn description(&self) -> &str {
        "图像色相旋转"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let shift = self.shift_degrees.clamp(-180.0, 180.0);
        let pixels = image
            .pixels
            .iter()
            .map(|color| {
                let (hue, saturation, value) = rgb_to_hsv(
                    f32::from(color.r()),
                    f32::from(color.g()),
                    f32::from(color.b()),
                );
                let hue = (hue + shift).rem_euclid(360.0);
                let (r, g, b) = hsv_to_rgb(hue, saturation, value);
                Color32::from_rgb(r, g, b)
            })
            .collect::<Vec<_>>();
        let result = ImageData::new(image.width, image.height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\nshift = {shift:.1}", result.width, result.height),
        );
        context.project.images.push(result);
        Ok(())
    }
}

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r = r / 255.0;
    let g = g / 255.0;
    let b = b / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta <= f32::EPSILON {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let hue = hue.rem_euclid(360.0);
    let saturation = if max <= f32::EPSILON {
        0.0
    } else {
        delta / max
    };
    (hue, saturation, max)
}

fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> (u8, u8, u8) {
    let c = value * saturation;
    let x = c * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = value - c;
    let (r, g, b) = match hue {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).clamp(0.0, 255.0) as u8,
    )
}

/// 图像中心裁剪 App。
pub struct CropImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 每侧裁剪比例。
    pub margin: f32,
}

impl CropImageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            margin: 0.1,
        }
    }
}

impl Default for CropImageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CropImageApp {
    fn id(&self) -> &str {
        "builtin.image-crop"
    }

    fn name(&self) -> &str {
        "Image Crop"
    }

    fn description(&self) -> &str {
        "图像中心裁剪"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let image = context
            .project
            .images
            .get(self.image_index)
            .cloned()
            .ok_or("image index out of range")?;
        let margin = self.margin.clamp(0.0, 0.49);
        let width = ((image.width as f32 * (1.0 - 2.0 * margin)).round() as usize).max(1);
        let height = ((image.height as f32 * (1.0 - 2.0 * margin)).round() as usize).max(1);
        let start_x = (image.width - width) / 2;
        let start_y = (image.height - height) / 2;
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                pixels.push(
                    image
                        .pixel(start_x + x, start_y + y)
                        .ok_or("image pixel out of range")?,
                );
            }
        }
        let result = ImageData::new(width, height, pixels);
        context.push_result(
            self.id(),
            self.name(),
            format!("{} x {}\nmargin = {margin:.2}", result.width, result.height),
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

    /// 将批处理结果序列化为 JSON。
    pub fn to_json(&self) -> String {
        let results = self
            .results
            .iter()
            .map(|result| {
                format!(
                    "{{\"app_id\":\"{}\",\"title\":\"{}\",\"text\":\"{}\"}}",
                    escape_json(&result.app_id),
                    escape_json(&result.title),
                    escape_json(&result.text)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let error = match &self.error {
            Some(error) => format!("\"{}\"", escape_json(error)),
            None => "null".to_string(),
        };
        format!(
            "{{\"name\":\"{}\",\"results\":[{}],\"error\":{}}}",
            escape_json(&self.name),
            results,
            error
        )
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

    /// 执行所有任务并将结果写入 CSV 文件。
    pub fn run_to_csv_file(
        &mut self,
        registry: &mut AppRegistry,
        path: impl AsRef<std::path::Path>,
    ) -> Result<(), String> {
        std::fs::write(path, self.run_to_csv(registry)).map_err(|error| error.to_string())
    }

    /// 执行所有任务并导出 JSON。
    pub fn run_to_json(&mut self, registry: &mut AppRegistry) -> String {
        let jobs = self
            .run(registry)
            .iter()
            .map(BatchResult::to_json)
            .collect::<Vec<_>>()
            .join(",");
        format!("[{jobs}]")
    }

    /// 执行所有任务并写入 JSON 文件。
    pub fn run_to_json_file(
        &mut self,
        registry: &mut AppRegistry,
        path: impl AsRef<std::path::Path>,
    ) -> Result<(), String> {
        std::fs::write(path, self.run_to_json(registry)).map_err(|error| error.to_string())
    }
}

fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn escape_json(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character < '\u{20}' => {
                output.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => output.push(character),
        }
    }
    output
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

/// Spearman 秩相关 App。
pub struct SpearmanApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl SpearmanApp {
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

impl Default for SpearmanApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SpearmanApp {
    fn id(&self) -> &str {
        "builtin.spearman"
    }

    fn name(&self) -> &str {
        "Spearman Correlation"
    }

    fn description(&self) -> &str {
        "Spearman 秩相关系数"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x
            .iter()
            .zip(y.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if pairs.len() < 2 {
            return Err("Spearman requires at least two finite pairs".into());
        }
        let left = average_ranks(&pairs.iter().map(|pair| pair.0).collect::<Vec<_>>());
        let right = average_ranks(&pairs.iter().map(|pair| pair.1).collect::<Vec<_>>());
        let rho =
            stats::correlation(&left, &right).ok_or_else(|| "correlation failed".to_string())?;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nrho = {rho:.6}", pairs.len()),
        );
        Ok(())
    }
}

fn average_ranks(values: &[f64]) -> Vec<f64> {
    let mut order = (0..values.len()).collect::<Vec<_>>();
    order.sort_by(|left, right| {
        values[*left]
            .partial_cmp(&values[*right])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut ranks = vec![0.0_f64; values.len()];
    let mut index = 0;
    while index < order.len() {
        let mut end = index + 1;
        while end < order.len() && values[order[end]] == values[order[index]] {
            end += 1;
        }
        let rank = (index + end + 1) as f64 / 2.0;
        for &position in &order[index..end] {
            ranks[position] = rank;
        }
        index = end;
    }
    ranks
}

/// Kendall tau-b 秩相关 App。
pub struct KendallTauApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl KendallTauApp {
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

impl Default for KendallTauApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KendallTauApp {
    fn id(&self) -> &str {
        "builtin.kendall-tau"
    }

    fn name(&self) -> &str {
        "Kendall Tau"
    }

    fn description(&self) -> &str {
        "Kendall tau-b 秩相关"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x
            .iter()
            .zip(y.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if pairs.len() < 2 {
            return Err("Kendall tau requires at least two finite pairs".into());
        }
        let mut concordant = 0_i64;
        let mut discordant = 0_i64;
        let mut ties_x = 0_i64;
        let mut ties_y = 0_i64;
        for left in 0..pairs.len() {
            for right in left + 1..pairs.len() {
                let dx = pairs[right].0 - pairs[left].0;
                let dy = pairs[right].1 - pairs[left].1;
                if dx == 0.0 {
                    ties_x += 1;
                }
                if dy == 0.0 {
                    ties_y += 1;
                }
                if dx != 0.0 && dy != 0.0 {
                    if dx * dy > 0.0 {
                        concordant += 1;
                    } else {
                        discordant += 1;
                    }
                }
            }
        }
        let n0 = (pairs.len() * (pairs.len() - 1)) as f64 / 2.0;
        let denominator = ((n0 - ties_x as f64) * (n0 - ties_y as f64)).sqrt();
        if denominator <= f64::EPSILON {
            return Err("Kendall tau denominator is zero".into());
        }
        let tau = (concordant - discordant) as f64 / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\ntau_b = {tau:.6}", pairs.len()),
        );
        Ok(())
    }
}

/// 偏相关 App。
pub struct PartialCorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
    /// 控制变量列。
    pub control: String,
}

impl PartialCorrelationApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
            control: "Z".into(),
        }
    }
}

impl Default for PartialCorrelationApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PartialCorrelationApp {
    fn id(&self) -> &str {
        "builtin.partial-correlation"
    }

    fn name(&self) -> &str {
        "Partial Correlation"
    }

    fn description(&self) -> &str {
        "控制第三变量的偏相关"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let control = table
            .f64(&self.control)
            .ok_or_else(|| format!("column not found: {}", self.control))?;
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        let mut zs = Vec::new();
        for ((x, y), z) in x.iter().zip(y.iter()).zip(control.iter()) {
            if x.is_finite() && y.is_finite() && z.is_finite() {
                xs.push(*x);
                ys.push(*y);
                zs.push(*z);
            }
        }
        if xs.len() < 3 {
            return Err("partial correlation requires at least three finite rows".into());
        }
        let xy = stats::correlation(&xs, &ys).ok_or_else(|| "correlation failed".to_string())?;
        let xz = stats::correlation(&xs, &zs).ok_or_else(|| "correlation failed".to_string())?;
        let yz = stats::correlation(&ys, &zs).ok_or_else(|| "correlation failed".to_string())?;
        let denominator = ((1.0 - xz * xz) * (1.0 - yz * yz)).sqrt();
        if denominator <= f64::EPSILON {
            return Err("partial correlation denominator is zero".into());
        }
        let partial = (xy - xz * yz) / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nr_xy = {xy:.6}\nr_xy.z = {partial:.6}", xs.len()),
        );
        Ok(())
    }
}

/// 多列 Pearson 相关矩阵 App。
pub struct CorrelationMatrixApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CorrelationMatrixApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for CorrelationMatrixApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CorrelationMatrixApp {
    fn id(&self) -> &str {
        "builtin.correlation-matrix"
    }

    fn name(&self) -> &str {
        "Correlation Matrix"
    }

    fn description(&self) -> &str {
        "多列 Pearson 相关矩阵"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("correlation matrix requires two numeric columns".into());
        }
        let mut text = String::from("correlation matrix\n");
        for (index, (name, _)) in columns.iter().enumerate() {
            text.push_str(&format!("{name}: "));
            for (column_index, (_, values)) in columns.iter().enumerate() {
                let correlation = stats::correlation(&columns[index].1, values)
                    .ok_or_else(|| "correlation failed".to_string())?;
                let separator = if column_index + 1 == columns.len() {
                    "\n"
                } else {
                    ", "
                };
                text.push_str(&format!("{correlation:.4}{separator}"));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 多列协方差矩阵 App。
pub struct CovarianceMatrixApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CovarianceMatrixApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for CovarianceMatrixApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CovarianceMatrixApp {
    fn id(&self) -> &str {
        "builtin.covariance-matrix"
    }

    fn name(&self) -> &str {
        "Covariance Matrix"
    }

    fn description(&self) -> &str {
        "多列协方差矩阵"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("covariance matrix requires two numeric columns".into());
        }
        let mut text = String::from("covariance matrix\n");
        for (index, (name, _)) in columns.iter().enumerate() {
            text.push_str(&format!("{name}: "));
            for (column_index, (_, values)) in columns.iter().enumerate() {
                let covariance = stats::covariance(&columns[index].1, values)
                    .ok_or_else(|| "covariance failed".to_string())?;
                let separator = if column_index + 1 == columns.len() {
                    "\n"
                } else {
                    ", "
                };
                text.push_str(&format!("{covariance:.4}{separator}"));
            }
        }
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

/// Jarque-Bera 正态性检验 App。
pub struct JarqueBeraApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl JarqueBeraApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for JarqueBeraApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for JarqueBeraApp {
    fn id(&self) -> &str {
        "builtin.jarque-bera"
    }

    fn name(&self) -> &str {
        "Jarque-Bera"
    }

    fn description(&self) -> &str {
        "Jarque-Bera 正态性检验"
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
            return Err("Jarque-Bera requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / n as f64;
        if variance <= 0.0 {
            return Err("variance is zero".into());
        }
        let std_dev = variance.sqrt();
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
        let excess = kurtosis - 3.0;
        let statistic = n as f64 / 6.0 * (skewness.powi(2) + excess.powi(2) / 4.0);
        let p_value = (-statistic / 2.0).exp();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nskewness = {skewness:.6}\nkurtosis = {kurtosis:.6}\nJB = {statistic:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Durbin-Watson 统计 App。
pub struct DurbinWatsonApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列（通常为残差）。
    pub column: String,
}

impl DurbinWatsonApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for DurbinWatsonApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for DurbinWatsonApp {
    fn id(&self) -> &str {
        "builtin.durbin-watson"
    }

    fn name(&self) -> &str {
        "Durbin-Watson"
    }

    fn description(&self) -> &str {
        "Durbin-Watson 自相关统计"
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
            return Err("Durbin-Watson requires at least two values".into());
        }
        let numerator = values
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).powi(2))
            .sum::<f64>();
        let denominator = values.iter().map(|value| value.powi(2)).sum::<f64>();
        if denominator <= f64::EPSILON {
            return Err("Durbin-Watson denominator is zero".into());
        }
        let statistic = numerator / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nDW = {statistic:.6}", values.len()),
        );
        Ok(())
    }
}

/// Wald-Wolfowitz 游程检验 App。
pub struct RunsTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl RunsTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for RunsTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for RunsTestApp {
    fn id(&self) -> &str {
        "builtin.runs-test"
    }

    fn name(&self) -> &str {
        "Runs Test"
    }

    fn description(&self) -> &str {
        "Wald-Wolfowitz 游程检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let mut values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if values.len() < 3 {
            return Err("runs test requires at least three values".into());
        }
        let median = if values.len() % 2 == 0 {
            (values[values.len() / 2 - 1] + values[values.len() / 2]) / 2.0
        } else {
            values[values.len() / 2]
        };
        let sequence = values
            .iter()
            .filter(|value| **value != median)
            .map(|value| *value > median)
            .collect::<Vec<_>>();
        if sequence.len() < 2 {
            return Err("runs test requires values on both sides of the median".into());
        }
        let above = sequence.iter().filter(|value| **value).count() as f64;
        let below = sequence.len() as f64 - above;
        let runs = 1 + sequence
            .windows(2)
            .filter(|pair| pair[0] != pair[1])
            .count();
        let total = above + below;
        let mean = 1.0 + 2.0 * above * below / total;
        let variance = 2.0 * above * below * (2.0 * above * below - above - below)
            / (total * total * (total - 1.0));
        let z = if variance > 0.0 {
            (runs as f64 - mean) / variance.sqrt()
        } else {
            0.0
        };
        let p = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nruns = {runs}\nz = {z:.6}\np = {p:.6}",
                sequence.len()
            ),
        );
        Ok(())
    }
}

fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf_approx(z / std::f64::consts::SQRT_2))
}

fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

/// 单样本 Z 检验 App。
pub struct ZTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 假设均值。
    pub mu: f64,
}

impl ZTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            mu: 0.0,
        }
    }
}

impl Default for ZTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ZTestApp {
    fn id(&self) -> &str {
        "builtin.z-test"
    }

    fn name(&self) -> &str {
        "One-Sample Z-Test"
    }

    fn description(&self) -> &str {
        "单样本 Z 检验"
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
            return Err("Z-test requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= 0.0 {
            return Err("variance is zero".into());
        }
        let standard_error = (variance / n as f64).sqrt();
        let z = (mean - self.mu) / standard_error;
        let p = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nmu = {:.6}\nz = {z:.6}\np = {p:.6}",
                self.mu
            ),
        );
        Ok(())
    }
}

/// 均值置信区间 App。
pub struct ConfidenceIntervalApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 置信水平。
    pub confidence: f64,
}

impl ConfidenceIntervalApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            confidence: 0.95,
        }
    }
}

impl Default for ConfidenceIntervalApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ConfidenceIntervalApp {
    fn id(&self) -> &str {
        "builtin.confidence-interval"
    }

    fn name(&self) -> &str {
        "Confidence Interval"
    }

    fn description(&self) -> &str {
        "均值置信区间"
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
            return Err("confidence interval requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance < 0.0 || !variance.is_finite() {
            return Err("invalid variance".into());
        }
        let confidence = self.confidence.clamp(0.5, 0.9999);
        let critical = normal_quantile((1.0 + confidence) / 2.0);
        let margin = critical * (variance / n as f64).sqrt();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nconfidence = {confidence:.4}\nz = {critical:.6}\nlower = {:.6}\nupper = {:.6}",
                mean - margin,
                mean + margin
            ),
        );
        Ok(())
    }
}

fn normal_quantile(probability: f64) -> f64 {
    let probability = probability.clamp(1e-12, 1.0 - 1e-12);
    let mut low = -10.0_f64;
    let mut high = 10.0_f64;
    for _ in 0..100 {
        let middle = (low + high) / 2.0;
        if normal_cdf(middle) < probability {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) * 0.5
}

/// 卡方拟合优度 App。
pub struct ChiSquareApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 观测值列。
    pub observed: String,
    /// 期望值列。
    pub expected: String,
}

impl ChiSquareApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            observed: "Observed".into(),
            expected: "Expected".into(),
        }
    }
}

impl Default for ChiSquareApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ChiSquareApp {
    fn id(&self) -> &str {
        "builtin.chi-square"
    }

    fn name(&self) -> &str {
        "Chi-Square"
    }

    fn description(&self) -> &str {
        "卡方拟合优度检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let observed = table
            .f64(&self.observed)
            .ok_or_else(|| format!("column not found: {}", self.observed))?;
        let expected = table
            .f64(&self.expected)
            .ok_or_else(|| format!("column not found: {}", self.expected))?;
        let mut statistic = 0.0_f64;
        let mut count = 0_usize;
        for (observed, expected) in observed.iter().zip(expected.iter()) {
            if observed.is_finite() && expected.is_finite() && *expected > 0.0 {
                statistic += (observed - expected).powi(2) / expected;
                count += 1;
            }
        }
        if count < 2 {
            return Err("chi-square requires at least two valid pairs".into());
        }
        let degrees = (count - 1) as f64;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {count}\ndf = {:.0}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                degrees
            ),
        );
        Ok(())
    }
}

/// 卡方独立性检验 App。
pub struct ChiSquareIndependenceApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl ChiSquareIndependenceApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for ChiSquareIndependenceApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ChiSquareIndependenceApp {
    fn id(&self) -> &str {
        "builtin.chi-square-independence"
    }

    fn name(&self) -> &str {
        "Chi-Square Independence"
    }

    fn description(&self) -> &str {
        "卡方独立性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        let row_count = row_labels.len();
        let column_count = column_labels.len();
        if row_count < 2 || column_count < 2 {
            return Err("chi-square independence requires at least 2x2 categories".into());
        }
        let mut counts = vec![vec![0.0_f64; column_count]; row_count];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let total = counts.iter().flatten().sum::<f64>();
        let row_totals = counts
            .iter()
            .map(|row| row.iter().sum::<f64>())
            .collect::<Vec<_>>();
        let column_totals = (0..column_count)
            .map(|column| counts.iter().map(|row| row[column]).sum::<f64>())
            .collect::<Vec<_>>();
        let mut statistic = 0.0_f64;
        for row in 0..row_count {
            for column in 0..column_count {
                let expected = row_totals[row] * column_totals[column] / total;
                if expected > 0.0 {
                    statistic += (counts[row][column] - expected).powi(2) / expected;
                }
            }
        }
        let degrees = ((row_count - 1) * (column_count - 1)) as f64;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        let v = (statistic / (total * ((row_count - 1).min(column_count - 1)) as f64))
            .max(0.0)
            .sqrt();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\nrows = {row_count}\ncolumns = {column_count}\ndf = {degrees:.0}\nchi2 = {statistic:.6}\nV = {v:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Friedman 检验 App。
pub struct FriedmanTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl FriedmanTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for FriedmanTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for FriedmanTestApp {
    fn id(&self) -> &str {
        "builtin.friedman"
    }

    fn name(&self) -> &str {
        "Friedman Test"
    }

    fn description(&self) -> &str {
        "Friedman 秩和检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let treatments = columns.len();
        if treatments < 2 {
            return Err("Friedman test requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                blocks.push(values);
            }
        }
        if blocks.len() < 2 {
            return Err("Friedman test requires at least two complete blocks".into());
        }
        let mut rank_sums = vec![0.0_f64; treatments];
        for values in &blocks {
            let mut order = (0..treatments).collect::<Vec<_>>();
            order.sort_by(|left, right| {
                values[*left]
                    .partial_cmp(&values[*right])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut start = 0;
            while start < treatments {
                let mut end = start + 1;
                while end < treatments
                    && (values[order[end]] - values[order[start]]).abs() <= f64::EPSILON
                {
                    end += 1;
                }
                let average_rank = ((start + 1) + end) as f64 / 2.0;
                for index in start..end {
                    rank_sums[order[index]] += average_rank;
                }
                start = end;
            }
        }
        let n = blocks.len() as f64;
        let k = treatments as f64;
        let sum_squares = rank_sums.iter().map(|rank| rank * rank).sum::<f64>();
        let statistic = 12.0 / (n * k * (k + 1.0)) * sum_squares - 3.0 * n * (k + 1.0);
        let degrees = k - 1.0;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nk = {}\ndf = {degrees:.0}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                blocks.len(),
                treatments
            ),
        );
        Ok(())
    }
}

/// Kendall's W 一致性系数 App。
pub struct KendallWApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl KendallWApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for KendallWApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KendallWApp {
    fn id(&self) -> &str {
        "builtin.kendall-w"
    }

    fn name(&self) -> &str {
        "Kendall's W"
    }

    fn description(&self) -> &str {
        "Kendall's W 评分者一致性"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let raters = columns.len();
        if raters < 2 {
            return Err("Kendall's W requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                blocks.push(values);
            }
        }
        if blocks.len() < 2 {
            return Err("Kendall's W requires at least two complete blocks".into());
        }
        let mut rank_sums = vec![0.0_f64; raters];
        for values in &blocks {
            let mut order = (0..raters).collect::<Vec<_>>();
            order.sort_by(|left, right| {
                values[*left]
                    .partial_cmp(&values[*right])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut start = 0;
            while start < raters {
                let mut end = start + 1;
                while end < raters
                    && (values[order[end]] - values[order[start]]).abs() <= f64::EPSILON
                {
                    end += 1;
                }
                let average_rank = ((start + 1) + end) as f64 / 2.0;
                for index in start..end {
                    rank_sums[order[index]] += average_rank;
                }
                start = end;
            }
        }
        let n = blocks.len() as f64;
        let k = raters as f64;
        let mean_rank = n * (k + 1.0) / 2.0;
        let dispersion = rank_sums
            .iter()
            .map(|rank| (rank - mean_rank).powi(2))
            .sum::<f64>();
        let w = 12.0 * dispersion / (n * n * k * (k * k - 1.0));
        let statistic = n * (k - 1.0) * w;
        let degrees = k - 1.0;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nk = {}\ndf = {degrees:.0}\nW = {w:.6}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                blocks.len(),
                raters
            ),
        );
        Ok(())
    }
}

/// Cochran's Q 检验 App。
pub struct CochranQApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CochranQApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for CochranQApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CochranQApp {
    fn id(&self) -> &str {
        "builtin.cochran-q"
    }

    fn name(&self) -> &str {
        "Cochran's Q"
    }

    fn description(&self) -> &str {
        "Cochran's Q 二元重复测量检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let treatments = columns.len();
        if treatments < 2 {
            return Err("Cochran's Q requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut blocks = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                if values.iter().any(|value| {
                    (*value - 0.0).abs() > f64::EPSILON && (*value - 1.0).abs() > f64::EPSILON
                }) {
                    return Err("Cochran's Q requires binary 0/1 values".into());
                }
                blocks.push(values);
            }
        }
        if blocks.len() < 2 {
            return Err("Cochran's Q requires at least two complete blocks".into());
        }
        let mut column_totals = vec![0.0_f64; treatments];
        let mut row_totals = Vec::with_capacity(blocks.len());
        for values in &blocks {
            let row_total = values.iter().sum::<f64>();
            row_totals.push(row_total);
            for (index, value) in values.iter().enumerate() {
                column_totals[index] += *value;
            }
        }
        let k = treatments as f64;
        let column_sum = column_totals.iter().sum::<f64>();
        let column_squares = column_totals.iter().map(|value| value * value).sum::<f64>();
        let row_sum = row_totals.iter().sum::<f64>();
        let row_squares = row_totals.iter().map(|value| value * value).sum::<f64>();
        let denominator = k * row_sum - row_squares;
        if denominator <= f64::EPSILON {
            return Err("Cochran's Q requires variation in row totals".into());
        }
        let q = (k - 1.0) * (k * column_squares - column_sum * column_sum) / denominator;
        let degrees = k - 1.0;
        let p_value = regularized_gamma_q(degrees / 2.0, q / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nk = {}\ndf = {degrees:.0}\nQ = {q:.6}\np = {p_value:.6}",
                blocks.len(),
                treatments
            ),
        );
        Ok(())
    }
}

/// McNemar 配对二元检验 App。
pub struct McNemarApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl McNemarApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for McNemarApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for McNemarApp {
    fn id(&self) -> &str {
        "builtin.mcnemar"
    }

    fn name(&self) -> &str {
        "McNemar"
    }

    fn description(&self) -> &str {
        "McNemar 配对二元检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .take(2)
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("McNemar requires two Y columns".into());
        }
        let rows = columns[0].len().min(columns[1].len());
        let (mut b, mut c) = (0.0_f64, 0.0_f64);
        for row in 0..rows {
            let x = columns[0][row];
            let y = columns[1][row];
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let is_binary = |value: f64| {
                (value - 0.0).abs() <= f64::EPSILON || (value - 1.0).abs() <= f64::EPSILON
            };
            if !is_binary(x) || !is_binary(y) {
                return Err("McNemar requires binary 0/1 values".into());
            }
            if (x - 1.0).abs() <= f64::EPSILON && y.abs() <= f64::EPSILON {
                b += 1.0;
            } else if x.abs() <= f64::EPSILON && (y - 1.0).abs() <= f64::EPSILON {
                c += 1.0;
            }
        }
        let discordant = b + c;
        if discordant <= f64::EPSILON {
            return Err("McNemar requires at least one discordant pair".into());
        }
        let statistic = (b - c).abs() - 1.0;
        let statistic = statistic * statistic / discordant;
        let p_value = regularized_gamma_q(0.5, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {rows}\nb = {b:.0}\nc = {c:.0}\nchi2 = {statistic:.6}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// Cronbach's Alpha 信度系数 App。
pub struct CronbachAlphaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl CronbachAlphaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for CronbachAlphaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CronbachAlphaApp {
    fn id(&self) -> &str {
        "builtin.cronbach-alpha"
    }

    fn name(&self) -> &str {
        "Cronbach's Alpha"
    }

    fn description(&self) -> &str {
        "Cronbach's Alpha 信度系数"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y)
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        let items = columns.len();
        if items < 2 {
            return Err("Cronbach's alpha requires at least two Y columns".into());
        }
        let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
        let mut totals = Vec::new();
        for row in 0..rows {
            let values = columns.iter().map(|values| values[row]).collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                totals.push(values.iter().sum::<f64>());
            }
        }
        if totals.len() < 2 {
            return Err("Cronbach's alpha requires at least two complete rows".into());
        }
        let variance = |values: &[f64]| {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / values.len() as f64
        };
        let mut item_variance = 0.0_f64;
        for column in 0..items {
            let values = (0..rows)
                .filter(|row| columns.iter().all(|column| column[*row].is_finite()))
                .map(|row| columns[column][row])
                .collect::<Vec<_>>();
            item_variance += variance(&values);
        }
        let total_variance = variance(&totals);
        if total_variance <= f64::EPSILON {
            return Err("Cronbach's alpha requires total score variance".into());
        }
        let k = items as f64;
        let alpha = k / (k - 1.0) * (1.0 - item_variance / total_variance);
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nk = {items}\nalpha = {alpha:.6}", totals.len()),
        );
        Ok(())
    }
}

/// Fisher 精确检验 App。
pub struct FisherExactApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl FisherExactApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for FisherExactApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for FisherExactApp {
    fn id(&self) -> &str {
        "builtin.fisher-exact"
    }

    fn name(&self) -> &str {
        "Fisher Exact"
    }

    fn description(&self) -> &str {
        "Fisher 精确检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        if row_labels.len() != 2 || column_labels.len() != 2 {
            return Err("Fisher exact requires exactly 2x2 categories".into());
        }
        let mut table_2x2 = [[0.0_f64; 2]; 2];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            table_2x2[row_index][column_index] += 1.0;
        }
        let a = table_2x2[0][0];
        let b = table_2x2[0][1];
        let c = table_2x2[1][0];
        let d = table_2x2[1][1];
        let row_1 = a + b;
        let row_2 = c + d;
        let column_1 = a + c;
        let total = row_1 + row_2;
        let log_choose =
            |n: f64, k: f64| ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0);
        let probability = |value: f64| {
            (log_choose(row_1, value) + log_choose(row_2, column_1 - value)
                - log_choose(total, column_1))
            .exp()
        };
        let observed = probability(a);
        let start = (0.0_f64).max(column_1 - row_2);
        let end = row_1.min(column_1);
        let mut p_value = 0.0_f64;
        let mut value = start;
        while value <= end + 1e-9 {
            let current = probability(value);
            if current <= observed * (1.0 + 1e-12) {
                p_value += current;
            }
            value += 1.0;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\na = {a:.0}\nb = {b:.0}\nc = {c:.0}\nd = {d:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Cohen's Kappa 一致性系数 App。
pub struct CohenKappaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 评分者 1 列。
    pub row: String,
    /// 评分者 2 列。
    pub column: String,
}

impl CohenKappaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Rater1".into(),
            column: "Rater2".into(),
        }
    }
}

impl Default for CohenKappaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CohenKappaApp {
    fn id(&self) -> &str {
        "builtin.cohen-kappa"
    }

    fn name(&self) -> &str {
        "Cohen's Kappa"
    }

    fn description(&self) -> &str {
        "Cohen's Kappa 评分者一致性"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut pairs = Vec::new();
        for index in 0..length {
            if rows[index].is_empty() || columns[index].is_empty() {
                continue;
            }
            pairs.push((rows[index].clone(), columns[index].clone()));
        }
        if pairs.len() < 2 {
            return Err("Cohen's kappa requires at least two rated pairs".into());
        }
        let mut labels: Vec<String> = Vec::new();
        for (first, second) in &pairs {
            if !labels.contains(first) {
                labels.push(first.clone());
            }
            if !labels.contains(second) {
                labels.push(second.clone());
            }
        }
        let categories = labels.len();
        if categories < 2 {
            return Err("Cohen's kappa requires at least two categories".into());
        }
        let mut counts = vec![vec![0.0_f64; categories]; categories];
        for (first, second) in &pairs {
            let row = labels.iter().position(|label| label == first).unwrap();
            let column = labels.iter().position(|label| label == second).unwrap();
            counts[row][column] += 1.0;
        }
        let total = pairs.len() as f64;
        let agreement = (0..categories)
            .map(|index| counts[index][index])
            .sum::<f64>()
            / total;
        let row_totals = counts
            .iter()
            .map(|row| row.iter().sum::<f64>())
            .collect::<Vec<_>>();
        let column_totals = (0..categories)
            .map(|column| counts.iter().map(|row| row[column]).sum::<f64>())
            .collect::<Vec<_>>();
        let expected = (0..categories)
            .map(|index| row_totals[index] * column_totals[index])
            .sum::<f64>()
            / (total * total);
        if (1.0 - expected).abs() <= f64::EPSILON {
            return Err("Cohen's kappa is undefined when expected agreement is 1".into());
        }
        let kappa = (agreement - expected) / (1.0 - expected);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\ncategories = {categories}\npo = {agreement:.6}\npe = {expected:.6}\nkappa = {kappa:.6}"
            ),
        );
        Ok(())
    }
}

/// 2x2 表的 Odds Ratio / Relative Risk App。
pub struct OddsRatioApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl OddsRatioApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for OddsRatioApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for OddsRatioApp {
    fn id(&self) -> &str {
        "builtin.odds-ratio"
    }

    fn name(&self) -> &str {
        "Odds Ratio"
    }

    fn description(&self) -> &str {
        "Odds Ratio / Relative Risk / 95% CI"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        if row_labels.len() != 2 || column_labels.len() != 2 {
            return Err("odds ratio requires exactly 2x2 categories".into());
        }
        let mut counts = [[0.0_f64; 2]; 2];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let (mut a, mut b, mut c, mut d) = (counts[0][0], counts[0][1], counts[1][0], counts[1][1]);
        if a == 0.0 || b == 0.0 || c == 0.0 || d == 0.0 {
            a += 0.5;
            b += 0.5;
            c += 0.5;
            d += 0.5;
        }
        let odds_ratio = (a * d) / (b * c);
        let risk_ratio = (a / (a + b)) / (c / (c + d));
        let log_or = odds_ratio.ln();
        let standard_error = (1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d).sqrt();
        let lower = (log_or - 1.96 * standard_error).exp();
        let upper = (log_or + 1.96 * standard_error).exp();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "a = {a:.1}\nb = {b:.1}\nc = {c:.1}\nd = {d:.1}\nOR = {odds_ratio:.6}\nRR = {risk_ratio:.6}\nCI_low = {lower:.6}\nCI_high = {upper:.6}"
            ),
        );
        Ok(())
    }
}

/// Theil-Sen 稳健回归 App。
pub struct TheilSenApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl TheilSenApp {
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

impl Default for TheilSenApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for TheilSenApp {
    fn id(&self) -> &str {
        "builtin.theil-sen"
    }

    fn name(&self) -> &str {
        "Theil-Sen"
    }

    fn description(&self) -> &str {
        "Theil-Sen 稳健线性回归"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x_values = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y_values = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let points = x_values
            .iter()
            .zip(y_values.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Err("Theil-Sen requires at least two finite points".into());
        }
        let mut slopes = Vec::new();
        for left in 0..points.len() {
            for right in (left + 1)..points.len() {
                let dx = points[right].0 - points[left].0;
                if dx.abs() > f64::EPSILON {
                    slopes.push((points[right].1 - points[left].1) / dx);
                }
            }
        }
        let slope = median_value(slopes).ok_or("Theil-Sen requires distinct X values")?;
        let intercepts = points
            .iter()
            .map(|(x, y)| y - slope * x)
            .collect::<Vec<_>>();
        let intercept = median_value(intercepts).unwrap_or(0.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nslope = {slope:.6}\nintercept = {intercept:.6}",
                points.len()
            ),
        );
        Ok(())
    }
}

fn median_value(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[middle])
    } else {
        Some((values[middle - 1] + values[middle]) / 2.0)
    }
}

/// Anderson-Darling 正态性检验 App。
pub struct AndersonDarlingApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl AndersonDarlingApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for AndersonDarlingApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for AndersonDarlingApp {
    fn id(&self) -> &str {
        "builtin.anderson-darling"
    }

    fn name(&self) -> &str {
        "Anderson-Darling"
    }

    fn description(&self) -> &str {
        "Anderson-Darling 正态性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let mut values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = values.len();
        if n < 3 {
            return Err("Anderson-Darling requires at least three values".into());
        }
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= f64::EPSILON {
            return Err("Anderson-Darling requires nonzero variance".into());
        }
        let standard_deviation = variance.sqrt();
        let mut sum = 0.0_f64;
        for index in 0..n {
            let lower =
                normal_cdf((values[index] - mean) / standard_deviation).clamp(1e-15, 1.0 - 1e-15);
            let upper = normal_cdf((values[n - 1 - index] - mean) / standard_deviation)
                .clamp(1e-15, 1.0 - 1e-15);
            let coefficient = (2 * (index + 1) - 1) as f64;
            sum += coefficient * (lower.ln() + (1.0 - upper).ln());
        }
        let statistic = -(n as f64) - sum / n as f64;
        let adjusted = statistic * (1.0 + 0.75 / n as f64 + 2.25 / (n * n) as f64);
        let p_value = if adjusted >= 0.6 {
            (1.2937 - 5.709 * adjusted + 0.0186 * adjusted * adjusted).exp()
        } else if adjusted > 0.34 {
            (0.9177 - 4.279 * adjusted - 1.38 * adjusted * adjusted).exp()
        } else if adjusted > 0.2 {
            1.0 - (-8.318 + 42.796 * adjusted - 59.938 * adjusted * adjusted).exp()
        } else {
            1.0 - (-13.436 + 101.14 * adjusted - 223.73 * adjusted * adjusted).exp()
        }
        .clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nsd = {standard_deviation:.6}\nA2 = {statistic:.6}\nA2_adj = {adjusted:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Pettitt 变点检验 App。
pub struct PettittApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl PettittApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for PettittApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PettittApp {
    fn id(&self) -> &str {
        "builtin.pettitt"
    }

    fn name(&self) -> &str {
        "Pettitt"
    }

    fn description(&self) -> &str {
        "Pettitt 非参数变点检验"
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
        if n < 3 {
            return Err("Pettitt requires at least three values".into());
        }
        let mut best_index = 0usize;
        let mut best_statistic = 0.0_f64;
        for split in 1..n {
            let mut statistic = 0.0_f64;
            for left in 0..split {
                for right in split..n {
                    let difference = values[right] - values[left];
                    if difference > 0.0 {
                        statistic += 1.0;
                    } else if difference < 0.0 {
                        statistic -= 1.0;
                    }
                }
            }
            if statistic.abs() > best_statistic {
                best_statistic = statistic.abs();
                best_index = split;
            }
        }
        let n = n as f64;
        let p_value = (2.0 * (-6.0 * best_statistic * best_statistic / (n * n * n + n * n)).exp())
            .clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n:.0}\nchange_index = {best_index}\nK = {best_statistic:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// 双比例 Z 检验 App。
pub struct TwoProportionZTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl TwoProportionZTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for TwoProportionZTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for TwoProportionZTestApp {
    fn id(&self) -> &str {
        "builtin.two-proportion-z"
    }

    fn name(&self) -> &str {
        "Two-Proportion Z-Test"
    }

    fn description(&self) -> &str {
        "双比例 Z 检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        if row_labels.len() != 2 || column_labels.len() != 2 {
            return Err("two-proportion z-test requires exactly 2x2 categories".into());
        }
        let mut counts = [[0.0_f64; 2]; 2];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let a = counts[0][0];
        let b = counts[0][1];
        let c = counts[1][0];
        let d = counts[1][1];
        let first_n = a + b;
        let second_n = c + d;
        if first_n <= 0.0 || second_n <= 0.0 {
            return Err("two-proportion z-test requires non-empty groups".into());
        }
        let first_p = a / first_n;
        let second_p = c / second_n;
        let pooled = (a + c) / (first_n + second_n);
        let standard_error = (pooled * (1.0 - pooled) * (1.0 / first_n + 1.0 / second_n)).sqrt();
        if standard_error <= f64::EPSILON {
            return Err("two-proportion z-test is undefined with zero variance".into());
        }
        let z = (first_p - second_p) / standard_error;
        let p_value = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "a = {a:.0}\nb = {b:.0}\nc = {c:.0}\nd = {d:.0}\np1 = {first_p:.6}\np2 = {second_p:.6}\nz = {z:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// 风险差 / NNT App。
pub struct RiskDifferenceApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 行分类列。
    pub row: String,
    /// 列分类列。
    pub column: String,
}

impl RiskDifferenceApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            row: "Group".into(),
            column: "Outcome".into(),
        }
    }
}

impl Default for RiskDifferenceApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for RiskDifferenceApp {
    fn id(&self) -> &str {
        "builtin.risk-difference"
    }

    fn name(&self) -> &str {
        "Risk Difference"
    }

    fn description(&self) -> &str {
        "Risk Difference / NNT"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let rows = table
            .column(&self.row)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.row))?;
        let columns = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let length = rows.len().min(columns.len());
        let mut row_labels: Vec<String> = Vec::new();
        let mut column_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            if !row_labels.contains(row) {
                row_labels.push(row.clone());
            }
            if !column_labels.contains(column) {
                column_labels.push(column.clone());
            }
        }
        if row_labels.len() != 2 || column_labels.len() != 2 {
            return Err("risk difference requires exactly 2x2 categories".into());
        }
        let mut counts = [[0.0_f64; 2]; 2];
        for index in 0..length {
            let row = &rows[index];
            let column = &columns[index];
            if row.is_empty() || column.is_empty() {
                continue;
            }
            let row_index = row_labels.iter().position(|value| value == row).unwrap();
            let column_index = column_labels
                .iter()
                .position(|value| value == column)
                .unwrap();
            counts[row_index][column_index] += 1.0;
        }
        let a = counts[0][0];
        let b = counts[0][1];
        let c = counts[1][0];
        let d = counts[1][1];
        let first_n = a + b;
        let second_n = c + d;
        if first_n <= 0.0 || second_n <= 0.0 {
            return Err("risk difference requires non-empty groups".into());
        }
        let first_p = a / first_n;
        let second_p = c / second_n;
        let difference = first_p - second_p;
        let standard_error =
            (first_p * (1.0 - first_p) / first_n + second_p * (1.0 - second_p) / second_n).sqrt();
        let lower = difference - 1.96 * standard_error;
        let upper = difference + 1.96 * standard_error;
        let nnt = if difference.abs() <= f64::EPSILON {
            "inf".to_string()
        } else {
            format!("{:.4}", 1.0 / difference.abs())
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "a = {a:.0}\nb = {b:.0}\nc = {c:.0}\nd = {d:.0}\np1 = {first_p:.6}\np2 = {second_p:.6}\nRD = {difference:.6}\nCI_low = {lower:.6}\nCI_high = {upper:.6}\nNNT = {nnt}"
            ),
        );
        Ok(())
    }
}

/// ROC AUC App。
pub struct RocAucApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 二分类结果列。
    pub outcome: String,
    /// 得分列。
    pub score: String,
}

impl RocAucApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            outcome: "Outcome".into(),
            score: "Y".into(),
        }
    }
}

impl Default for RocAucApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for RocAucApp {
    fn id(&self) -> &str {
        "builtin.roc-auc"
    }

    fn name(&self) -> &str {
        "ROC AUC"
    }

    fn description(&self) -> &str {
        "ROC 曲线下面积"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let scores = table
            .f64(&self.score)
            .ok_or_else(|| format!("column not found: {}", self.score))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (outcome, score) in outcomes
            .iter()
            .zip(scores.iter())
            .take(outcomes.len().min(scores.len()))
        {
            if outcome.is_empty() || !score.is_finite() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
            pairs.push((outcome.clone(), *score));
        }
        if labels.len() != 2 {
            return Err("ROC AUC requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let negatives = pairs
            .iter()
            .filter(|(label, _)| label != positive)
            .map(|(_, score)| *score)
            .collect::<Vec<_>>();
        let positives = pairs
            .iter()
            .filter(|(label, _)| label == positive)
            .map(|(_, score)| *score)
            .collect::<Vec<_>>();
        if positives.is_empty() || negatives.is_empty() {
            return Err("ROC AUC requires both positive and negative samples".into());
        }
        let mut auc = 0.0_f64;
        for positive_score in &positives {
            for negative_score in &negatives {
                if positive_score > negative_score {
                    auc += 1.0;
                } else if positive_score == negative_score {
                    auc += 0.5;
                }
            }
        }
        auc /= (positives.len() * negatives.len()) as f64;
        let mut sorted_pairs = pairs;
        sorted_pairs.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let total_positives = positives.len() as f64;
        let mut true_positives = 0.0_f64;
        let mut false_positives = 0.0_f64;
        let mut previous_recall = 0.0_f64;
        let mut average_precision = 0.0_f64;
        let mut index = 0;
        while index < sorted_pairs.len() {
            let score = sorted_pairs[index].1;
            let mut positives_here = 0.0_f64;
            let mut negatives_here = 0.0_f64;
            while index < sorted_pairs.len() && (sorted_pairs[index].1 - score).abs() < 1e-12 {
                if &sorted_pairs[index].0 == positive {
                    positives_here += 1.0;
                } else {
                    negatives_here += 1.0;
                }
                index += 1;
            }
            true_positives += positives_here;
            false_positives += negatives_here;
            let precision = true_positives / (true_positives + false_positives);
            let recall = true_positives / total_positives;
            average_precision += (recall - previous_recall) * precision;
            previous_recall = recall;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "positive = {positive}\nn_positive = {}\nn_negative = {}\nAUC = {auc:.6}\nAP = {average_precision:.6}",
                positives.len(),
                negatives.len()
            ),
        );
        Ok(())
    }
}

/// Bland-Altman 一致性分析 App。
pub struct BlandAltmanApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl BlandAltmanApp {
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

impl Default for BlandAltmanApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BlandAltmanApp {
    fn id(&self) -> &str {
        "builtin.bland-altman"
    }

    fn name(&self) -> &str {
        "Bland-Altman"
    }

    fn description(&self) -> &str {
        "Bland-Altman 一致性分析"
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
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| left - right)
            .collect::<Vec<_>>();
        let n = differences.len();
        if n < 2 {
            return Err("Bland-Altman requires at least two finite pairs".into());
        }
        let mean_difference = differences.iter().sum::<f64>() / n as f64;
        let variance = differences
            .iter()
            .map(|difference| (difference - mean_difference).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        let standard_deviation = variance.sqrt();
        let lower = mean_difference - 1.96 * standard_deviation;
        let upper = mean_difference + 1.96 * standard_deviation;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean_diff = {mean_difference:.6}\nsd_diff = {standard_deviation:.6}\nlower = {lower:.6}\nupper = {upper:.6}"
            ),
        );
        Ok(())
    }
}

/// Lin 一致性相关系数 App。
pub struct LinCccApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl LinCccApp {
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

impl Default for LinCccApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LinCccApp {
    fn id(&self) -> &str {
        "builtin.lin-ccc"
    }

    fn name(&self) -> &str {
        "Lin's CCC"
    }

    fn description(&self) -> &str {
        "Lin 一致性相关系数"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x_values = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y_values = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x_values
            .iter()
            .zip(y_values.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if pairs.len() < 2 {
            return Err("Lin's CCC requires at least two finite pairs".into());
        }
        let n = pairs.len() as f64;
        let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / n;
        let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / n;
        let var_x = pairs.iter().map(|(x, _)| (x - mean_x).powi(2)).sum::<f64>() / n;
        let var_y = pairs.iter().map(|(_, y)| (y - mean_y).powi(2)).sum::<f64>() / n;
        let covariance = pairs
            .iter()
            .map(|(x, y)| (x - mean_x) * (y - mean_y))
            .sum::<f64>()
            / n;
        let denominator = var_x + var_y + (mean_x - mean_y).powi(2);
        if denominator <= f64::EPSILON {
            return Err("Lin's CCC is undefined with zero variance".into());
        }
        let ccc = 2.0 * covariance / denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {n:.0}\nmean_x = {mean_x:.6}\nmean_y = {mean_y:.6}\nCCC = {ccc:.6}"),
        );
        Ok(())
    }
}

/// Breusch-Pagan 异方差检验 App。
pub struct BreuschPaganApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl BreuschPaganApp {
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

impl Default for BreuschPaganApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BreuschPaganApp {
    fn id(&self) -> &str {
        "builtin.breusch-pagan"
    }

    fn name(&self) -> &str {
        "Breusch-Pagan"
    }

    fn description(&self) -> &str {
        "Breusch-Pagan 异方差检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x_values = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y_values = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x_values
            .iter()
            .zip(y_values.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if pairs.len() < 3 {
            return Err("Breusch-Pagan requires at least three finite pairs".into());
        }
        let n = pairs.len() as f64;
        let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / n;
        let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / n;
        let var_x = pairs.iter().map(|(x, _)| (x - mean_x).powi(2)).sum::<f64>();
        if var_x <= f64::EPSILON {
            return Err("Breusch-Pagan requires varying X values".into());
        }
        let covariance = pairs
            .iter()
            .map(|(x, y)| (x - mean_x) * (y - mean_y))
            .sum::<f64>();
        let slope = covariance / var_x;
        let intercept = mean_y - slope * mean_x;
        let squared_residuals = pairs
            .iter()
            .map(|(x, y)| {
                let residual = y - (intercept + slope * x);
                residual * residual
            })
            .collect::<Vec<_>>();
        let mean_squared = squared_residuals.iter().sum::<f64>() / n;
        let auxiliary_covariance = pairs
            .iter()
            .zip(squared_residuals.iter())
            .map(|((x, _), squared)| (x - mean_x) * (squared - mean_squared))
            .sum::<f64>();
        let auxiliary_slope = auxiliary_covariance / var_x;
        let auxiliary_intercept = mean_squared - auxiliary_slope * mean_x;
        let mut sst = 0.0_f64;
        let mut sse = 0.0_f64;
        for ((x, _), squared) in pairs.iter().zip(squared_residuals.iter()) {
            let fitted = auxiliary_intercept + auxiliary_slope * x;
            sst += (squared - mean_squared).powi(2);
            sse += (squared - fitted).powi(2);
        }
        if sst <= f64::EPSILON {
            return Err("Breusch-Pagan is undefined with constant squared residuals".into());
        }
        let r_squared = 1.0 - sse / sst;
        let lm = n * r_squared;
        let p_value = 2.0 * (1.0 - normal_cdf((lm / 2.0).max(0.0).sqrt()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n:.0}\nslope = {slope:.6}\nintercept = {intercept:.6}\nLM = {lm:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// 主成分分析 App。
pub struct PcaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 是否对列做标准化。
    pub standardize: bool,
}

impl PcaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            standardize: false,
        }
    }
}

impl Default for PcaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PcaApp {
    fn id(&self) -> &str {
        "builtin.pca"
    }

    fn name(&self) -> &str {
        "PCA"
    }

    fn description(&self) -> &str {
        "主成分分析"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("PCA requires at least two numeric columns".into());
        }
        let rows = columns
            .iter()
            .map(|(_, values)| values.len())
            .min()
            .unwrap_or(0);
        let mut data = Vec::new();
        for row in 0..rows {
            let mut values = Vec::with_capacity(columns.len());
            let mut valid = true;
            for (_, column) in &columns {
                let value = column[row];
                if !value.is_finite() {
                    valid = false;
                    break;
                }
                values.push(value);
            }
            if valid {
                data.push(values);
            }
        }
        if data.len() < 2 {
            return Err("PCA requires at least two complete rows".into());
        }
        let n = data.len();
        let p = columns.len();
        let means = (0..p)
            .map(|column| data.iter().map(|row| row[column]).sum::<f64>() / n as f64)
            .collect::<Vec<_>>();
        let mut centered = data;
        for row in &mut centered {
            for (column, mean) in row.iter_mut().zip(means.iter()) {
                *column -= mean;
            }
        }
        if self.standardize {
            for column in 0..p {
                let variance =
                    centered.iter().map(|row| row[column].powi(2)).sum::<f64>() / (n - 1) as f64;
                if variance <= f64::EPSILON {
                    return Err("PCA cannot standardize a constant column".into());
                }
                let standard_deviation = variance.sqrt();
                for row in &mut centered {
                    row[column] /= standard_deviation;
                }
            }
        }
        let mut covariance = vec![vec![0.0_f64; p]; p];
        for row in &centered {
            for left in 0..p {
                for right in left..p {
                    covariance[left][right] += row[left] * row[right];
                }
            }
        }
        for left in 0..p {
            for right in left..p {
                let value = covariance[left][right] / n as f64;
                covariance[left][right] = value;
                covariance[right][left] = value;
            }
        }
        let components = jacobi_eigen(covariance);
        let total = components
            .iter()
            .map(|(value, _)| value.max(0.0))
            .sum::<f64>();
        if total <= f64::EPSILON {
            return Err("PCA requires nonzero variance".into());
        }
        let mut text = String::from("PCA\n");
        let mut cumulative = 0.0_f64;
        for (index, (value, loadings)) in components.iter().take(p.min(5)).enumerate() {
            let proportion = value.max(0.0) / total;
            cumulative += proportion;
            let loadings = columns
                .iter()
                .zip(loadings.iter())
                .map(|((name, _), loading)| format!("{name}={loading:.6}"))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!(
                "PC{}: eigenvalue = {:.6}, variance = {:.6}, cumulative = {:.6}\n  loadings: {loadings}\n",
                index + 1,
                value,
                proportion,
                cumulative
            ));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// K-Means 聚类 App。
pub struct KMeansApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 聚类数。
    pub k: usize,
}

impl KMeansApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            k: 3,
        }
    }
}

impl Default for KMeansApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KMeansApp {
    fn id(&self) -> &str {
        "builtin.k-means"
    }

    fn name(&self) -> &str {
        "K-Means"
    }

    fn description(&self) -> &str {
        "K-Means 聚类"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.is_empty() {
            return Err("K-Means requires numeric columns".into());
        }
        let rows = columns
            .iter()
            .map(|(_, values)| values.len())
            .min()
            .unwrap_or(0);
        let mut data = Vec::new();
        for row in 0..rows {
            let mut values = Vec::with_capacity(columns.len());
            let mut valid = true;
            for (_, column) in &columns {
                let value = column[row];
                if !value.is_finite() {
                    valid = false;
                    break;
                }
                values.push(value);
            }
            if valid {
                data.push(values);
            }
        }
        if self.k == 0 || self.k > data.len() {
            return Err("K-Means requires 1 <= k <= number of rows".into());
        }
        let k = self.k;
        let mut centroids = Vec::with_capacity(k);
        centroids.push(data[0].clone());
        while centroids.len() < k {
            let mut best_index = 0;
            let mut best_distance = 0.0_f64;
            for (index, point) in data.iter().enumerate() {
                let minimum = centroids
                    .iter()
                    .map(|centroid| squared_distance(point, centroid))
                    .fold(f64::INFINITY, f64::min);
                if minimum > best_distance {
                    best_distance = minimum;
                    best_index = index;
                }
            }
            if best_distance <= f64::EPSILON {
                return Err("K-Means requires at least k distinct points".into());
            }
            centroids.push(data[best_index].clone());
        }
        let mut iterations = 0;
        for _ in 0..100 {
            iterations += 1;
            let mut assignments = Vec::with_capacity(data.len());
            for point in &data {
                let mut best = 0;
                let mut best_distance = f64::INFINITY;
                for (index, centroid) in centroids.iter().enumerate() {
                    let distance = squared_distance(point, centroid);
                    if distance < best_distance {
                        best_distance = distance;
                        best = index;
                    }
                }
                assignments.push(best);
            }
            let mut sums = vec![vec![0.0_f64; columns.len()]; k];
            let mut counts = vec![0usize; k];
            for (point, assignment) in data.iter().zip(assignments.iter()) {
                counts[*assignment] += 1;
                for (sum, value) in sums[*assignment].iter_mut().zip(point.iter()) {
                    *sum += value;
                }
            }
            let mut changed = false;
            for index in 0..k {
                if counts[index] == 0 {
                    continue;
                }
                let count = counts[index] as f64;
                for (centroid, sum) in centroids[index].iter_mut().zip(sums[index].iter()) {
                    let value = *sum / count;
                    if (*centroid - value).abs() > 1e-9 {
                        changed = true;
                    }
                    *centroid = value;
                }
            }
            if !changed {
                break;
            }
        }
        let assignments = data
            .iter()
            .map(|point| {
                centroids
                    .iter()
                    .enumerate()
                    .min_by(|left, right| {
                        squared_distance(point, left.1)
                            .partial_cmp(&squared_distance(point, right.1))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(index, _)| index)
                    .unwrap_or(0)
            })
            .collect::<Vec<_>>();
        let inertia = data
            .iter()
            .zip(assignments.iter())
            .map(|(point, assignment)| squared_distance(point, &centroids[*assignment]))
            .sum::<f64>();
        let mut counts = vec![0usize; k];
        for assignment in &assignments {
            counts[*assignment] += 1;
        }
        let silhouette = if k < 2 {
            0.0
        } else {
            let mut total = 0.0_f64;
            for (index, point) in data.iter().enumerate() {
                let cluster = assignments[index];
                let same_count = counts[cluster];
                let within = if same_count > 1 {
                    data.iter()
                        .enumerate()
                        .filter(|(other, _)| *other != index && assignments[*other] == cluster)
                        .map(|(_, other_point)| squared_distance(point, other_point).sqrt())
                        .sum::<f64>()
                        / (same_count - 1) as f64
                } else {
                    0.0
                };
                let mut nearest = f64::INFINITY;
                for other_cluster in 0..k {
                    if other_cluster == cluster || counts[other_cluster] == 0 {
                        continue;
                    }
                    let mean = data
                        .iter()
                        .enumerate()
                        .filter(|(other, _)| assignments[*other] == other_cluster)
                        .map(|(_, other_point)| squared_distance(point, other_point).sqrt())
                        .sum::<f64>()
                        / counts[other_cluster] as f64;
                    nearest = nearest.min(mean);
                }
                if nearest.is_finite() {
                    let denominator = within.max(nearest);
                    if denominator > 0.0 {
                        total += (nearest - within) / denominator;
                    }
                }
            }
            total / data.len() as f64
        };
        let mut text = format!(
            "k = {k}\niterations = {iterations}\ninertia = {inertia:.6}\nsilhouette = {silhouette:.6}\nassignments = {assignments:?}\n"
        );
        for (index, centroid) in centroids.iter().enumerate() {
            let count = counts[index];
            let center = centroid
                .iter()
                .map(|value| format!("{value:.4}"))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!(
                "Cluster {index}: count = {count}, center = [{center}]\n"
            ));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

fn squared_distance(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .zip(right.iter())
        .map(|(left, right)| (left - right).powi(2))
        .sum()
}

fn jacobi_eigen(mut matrix: Vec<Vec<f64>>) -> Vec<(f64, Vec<f64>)> {
    let n = matrix.len();
    let mut vectors = vec![vec![0.0_f64; n]; n];
    for (index, row) in vectors.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for _ in 0..100 * n * n {
        let mut p = 0;
        let mut q = 1;
        let mut maximum = 0.0_f64;
        for (row, values) in matrix.iter().enumerate() {
            for (column, value) in values.iter().enumerate().skip(row + 1) {
                if value.abs() > maximum {
                    maximum = value.abs();
                    p = row;
                    q = column;
                }
            }
        }
        if maximum <= 1e-12 {
            break;
        }
        let entry = matrix[p][q];
        let theta = (matrix[q][q] - matrix[p][p]) / (2.0 * entry);
        let sign = if theta >= 0.0 { 1.0 } else { -1.0 };
        let tangent = sign / (theta.abs() + (theta * theta + 1.0).sqrt());
        let cosine = 1.0 / (tangent * tangent + 1.0).sqrt();
        let sine = tangent * cosine;
        let diagonal_p = matrix[p][p];
        let diagonal_q = matrix[q][q];
        matrix[p][p] = diagonal_p - tangent * entry;
        matrix[q][q] = diagonal_q + tangent * entry;
        matrix[p][q] = 0.0;
        matrix[q][p] = 0.0;
        for index in 0..n {
            if index == p || index == q {
                continue;
            }
            let value_p = matrix[index][p];
            let value_q = matrix[index][q];
            let new_p = cosine * value_p - sine * value_q;
            let new_q = sine * value_p + cosine * value_q;
            matrix[index][p] = new_p;
            matrix[p][index] = new_p;
            matrix[index][q] = new_q;
            matrix[q][index] = new_q;
        }
        for row in &mut vectors {
            let value_p = row[p];
            let value_q = row[q];
            row[p] = cosine * value_p - sine * value_q;
            row[q] = sine * value_p + cosine * value_q;
        }
    }
    let mut result = (0..n)
        .map(|column| {
            let vector = (0..n).map(|row| vectors[row][column]).collect::<Vec<_>>();
            (matrix[column][column], vector)
        })
        .collect::<Vec<_>>();
    result.sort_by(|left, right| {
        right
            .0
            .partial_cmp(&left.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (_, vector) in &mut result {
        let largest = vector
            .iter()
            .copied()
            .max_by(|left, right| {
                left.abs()
                    .partial_cmp(&right.abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0.0);
        if largest < 0.0 {
            for value in vector.iter_mut() {
                *value = -*value;
            }
        }
    }
    result
}

/// Mood 中位数检验 App。
pub struct MoodMedianApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl MoodMedianApp {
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

impl Default for MoodMedianApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for MoodMedianApp {
    fn id(&self) -> &str {
        "builtin.mood-median"
    }

    fn name(&self) -> &str {
        "Mood's Median"
    }

    fn description(&self) -> &str {
        "Mood 中位数检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (label, value) in groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
        {
            if label.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(label) {
                labels.push(label.clone());
            }
            pairs.push((label.clone(), *value));
        }
        if labels.len() < 2 {
            return Err("Mood median test requires at least two groups".into());
        }
        let median = median_value(pairs.iter().map(|(_, value)| *value).collect())
            .ok_or("Mood median test requires values")?;
        let mut above = vec![0.0_f64; labels.len()];
        let mut not_above = vec![0.0_f64; labels.len()];
        for (label, value) in &pairs {
            let index = labels
                .iter()
                .position(|candidate| candidate == label)
                .unwrap();
            if *value > median {
                above[index] += 1.0;
            } else {
                not_above[index] += 1.0;
            }
        }
        let total_above = above.iter().sum::<f64>();
        let total_not_above = not_above.iter().sum::<f64>();
        let total = total_above + total_not_above;
        if total_above <= 0.0 || total_not_above <= 0.0 {
            return Err("Mood median test requires values above and below the median".into());
        }
        let mut statistic = 0.0_f64;
        for index in 0..labels.len() {
            let group_total = above[index] + not_above[index];
            let expected_above = group_total * total_above / total;
            let expected_not_above = group_total * total_not_above / total;
            if expected_above <= f64::EPSILON || expected_not_above <= f64::EPSILON {
                continue;
            }
            statistic += (above[index] - expected_above).powi(2) / expected_above;
            statistic += (not_above[index] - expected_not_above).powi(2) / expected_not_above;
        }
        let degrees = (labels.len() - 1) as f64;
        let p_value = regularized_gamma_q(degrees / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nmedian = {median:.6}\nchi2 = {statistic:.6}\ndf = {degrees:.0}\np = {p_value:.6}",
                labels.len()
            ),
        );
        Ok(())
    }
}

/// Kuiper 正态性检验 App。
pub struct KuiperApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl KuiperApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for KuiperApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KuiperApp {
    fn id(&self) -> &str {
        "builtin.kuiper"
    }

    fn name(&self) -> &str {
        "Kuiper"
    }

    fn description(&self) -> &str {
        "Kuiper 正态性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let mut values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let n = values.len();
        if n < 3 {
            return Err("Kuiper requires at least three values".into());
        }
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= f64::EPSILON {
            return Err("Kuiper requires nonzero variance".into());
        }
        let standard_deviation = variance.sqrt();
        let mut d_plus = 0.0_f64;
        let mut d_minus = 0.0_f64;
        for (index, value) in values.iter().enumerate() {
            let cdf = normal_cdf((value - mean) / standard_deviation);
            let position = (index + 1) as f64 / n as f64;
            d_plus = d_plus.max(position - cdf);
            d_minus = d_minus.max(cdf - index as f64 / n as f64);
        }
        let statistic = d_plus + d_minus;
        let lambda = statistic * ((n as f64).sqrt() + 0.155 + 0.24 / (n as f64).sqrt());
        let mut p_value = 0.0_f64;
        for index in 1..=100 {
            let j = index as f64;
            let term =
                (4.0 * j * j * lambda * lambda - 1.0) * (-2.0 * j * j * lambda * lambda).exp();
            p_value += term;
            if term.abs() < 1e-15 {
                break;
            }
        }
        p_value = (2.0 * p_value).clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nD_plus = {d_plus:.6}\nD_minus = {d_minus:.6}\nV = {statistic:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Cochran-Armitage 趋势检验 App。
pub struct CochranArmitageApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 二分类结果列。
    pub outcome: String,
}

impl CochranArmitageApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            outcome: "Outcome".into(),
        }
    }
}

impl Default for CochranArmitageApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CochranArmitageApp {
    fn id(&self) -> &str {
        "builtin.cochran-armitage"
    }

    fn name(&self) -> &str {
        "Cochran-Armitage"
    }

    fn description(&self) -> &str {
        "Cochran-Armitage 趋势检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let length = groups.len().min(outcomes.len());
        let mut group_labels: Vec<String> = Vec::new();
        let mut outcome_labels: Vec<String> = Vec::new();
        for index in 0..length {
            let group = &groups[index];
            let outcome = &outcomes[index];
            if group.is_empty() || outcome.is_empty() {
                continue;
            }
            if !group_labels.contains(group) {
                group_labels.push(group.clone());
            }
            if !outcome_labels.contains(outcome) {
                outcome_labels.push(outcome.clone());
            }
        }
        if group_labels.len() < 2 || outcome_labels.len() != 2 {
            return Err(
                "Cochran-Armitage requires at least two groups and exactly two outcomes".into(),
            );
        }
        group_labels.sort();
        outcome_labels.sort();
        let positive = &outcome_labels[1];
        let mut totals = vec![0.0_f64; group_labels.len()];
        let mut positives = vec![0.0_f64; group_labels.len()];
        for index in 0..length {
            let group = &groups[index];
            let outcome = &outcomes[index];
            if group.is_empty() || outcome.is_empty() {
                continue;
            }
            let group_index = group_labels
                .iter()
                .position(|value| value == group)
                .unwrap();
            totals[group_index] += 1.0;
            if outcome == positive {
                positives[group_index] += 1.0;
            }
        }
        let total_n = totals.iter().sum::<f64>();
        let total_positive = positives.iter().sum::<f64>();
        if total_n <= 0.0 || total_positive <= 0.0 || total_positive >= total_n {
            return Err("Cochran-Armitage requires both outcome classes".into());
        }
        let proportion = total_positive / total_n;
        let mut numerator = 0.0_f64;
        let mut score_sum = 0.0_f64;
        let mut weighted_score_sum = 0.0_f64;
        let mut weighted_score_square_sum = 0.0_f64;
        for (index, total) in totals.iter().enumerate() {
            let score = (index + 1) as f64;
            numerator += (positives[index] - total * proportion) * score;
            score_sum += total * score;
            weighted_score_sum += total * score;
            weighted_score_square_sum += total * score * score;
        }
        let variance = proportion
            * (1.0 - proportion)
            * (weighted_score_square_sum - score_sum * weighted_score_sum / total_n);
        if variance <= f64::EPSILON {
            return Err("Cochran-Armitage is undefined with zero variance".into());
        }
        let z = numerator / variance.sqrt();
        let p_value = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\npositive = {positive}\nz = {z:.6}\np = {p_value:.6}",
                group_labels.len()
            ),
        );
        Ok(())
    }
}

/// 二项检验 App。
pub struct BinomialTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 二分类结果列。
    pub column: String,
    /// 零假设比例。
    pub p: f64,
}

impl BinomialTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Outcome".into(),
            p: 0.5,
        }
    }
}

impl Default for BinomialTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BinomialTestApp {
    fn id(&self) -> &str {
        "builtin.binomial-test"
    }

    fn name(&self) -> &str {
        "Binomial Test"
    }

    fn description(&self) -> &str {
        "精确二项检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        if self.p <= 0.0 || self.p >= 1.0 {
            return Err("binomial test requires 0 < p < 1".into());
        }
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.column)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.column))?;
        let mut labels = Vec::new();
        for outcome in outcomes {
            if outcome.is_empty() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
        }
        if labels.len() != 2 {
            return Err("binomial test requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let total = outcomes.iter().filter(|value| !value.is_empty()).count();
        let successes = outcomes.iter().filter(|value| *value == positive).count();
        if total == 0 {
            return Err("binomial test requires observations".into());
        }
        let observed_probability = binomial_pmf(total, successes, self.p);
        let mut p_value = 0.0_f64;
        for count in 0..=total {
            let probability = binomial_pmf(total, count, self.p);
            if probability <= observed_probability + 1e-12 {
                p_value += probability;
            }
        }
        let p_value = p_value.clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total}\nsuccesses = {successes}\np0 = {:.6}\np_hat = {:.6}\np = {p_value:.6}",
                self.p,
                successes as f64 / total as f64
            ),
        );
        Ok(())
    }
}

fn binomial_pmf(n: usize, k: usize, p: f64) -> f64 {
    let n = n as f64;
    let k = k as f64;
    let log_combination = ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0);
    (log_combination + k * p.ln() + (n - k) * (1.0 - p).ln()).exp()
}

/// 符号检验 App。
pub struct SignTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一列。
    pub first: String,
    /// 第二列。
    pub second: String,
}

impl SignTestApp {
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

impl Default for SignTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SignTestApp {
    fn id(&self) -> &str {
        "builtin.sign-test"
    }

    fn name(&self) -> &str {
        "Sign Test"
    }

    fn description(&self) -> &str {
        "配对符号检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.first)
            .ok_or_else(|| format!("column not found: {}", self.first))?;
        let second = table
            .f64(&self.second)
            .ok_or_else(|| format!("column not found: {}", self.second))?;
        let mut positive = 0usize;
        let mut negative = 0usize;
        for (left, right) in first.iter().zip(second.iter()) {
            if !left.is_finite() || !right.is_finite() {
                continue;
            }
            if left > right {
                positive += 1;
            } else if left < right {
                negative += 1;
            }
        }
        let n = positive + negative;
        if n == 0 {
            return Err("sign test requires at least one nonzero difference".into());
        }
        let observed = binomial_pmf(n, positive, 0.5);
        let mut p_value = 0.0_f64;
        for count in 0..=n {
            let probability = binomial_pmf(n, count, 0.5);
            if probability <= observed + 1e-12 {
                p_value += probability;
            }
        }
        let p_value = p_value.clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {n}\npositive = {positive}\nnegative = {negative}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// 点二列相关 App。
pub struct PointBiserialApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 二分类分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl PointBiserialApp {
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

impl Default for PointBiserialApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PointBiserialApp {
    fn id(&self) -> &str {
        "builtin.point-biserial"
    }

    fn name(&self) -> &str {
        "Point-Biserial"
    }

    fn description(&self) -> &str {
        "点二列相关"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (label, value) in groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
        {
            if label.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(label) {
                labels.push(label.clone());
            }
            pairs.push((label.clone(), *value));
        }
        if labels.len() != 2 {
            return Err("point-biserial correlation requires exactly two groups".into());
        }
        labels.sort();
        let first = pairs
            .iter()
            .filter(|(label, _)| label == &labels[0])
            .map(|(_, value)| *value)
            .collect::<Vec<_>>();
        let second = pairs
            .iter()
            .filter(|(label, _)| label == &labels[1])
            .map(|(_, value)| *value)
            .collect::<Vec<_>>();
        if first.is_empty() || second.is_empty() {
            return Err("point-biserial correlation requires both groups".into());
        }
        let n = (first.len() + second.len()) as f64;
        let mean_first = first.iter().sum::<f64>() / first.len() as f64;
        let mean_second = second.iter().sum::<f64>() / second.len() as f64;
        let overall_mean = (first.iter().sum::<f64>() + second.iter().sum::<f64>()) / n;
        let variance = first
            .iter()
            .chain(second.iter())
            .map(|value| (value - overall_mean).powi(2))
            .sum::<f64>()
            / n;
        if variance <= f64::EPSILON {
            return Err("point-biserial correlation is undefined with zero variance".into());
        }
        let r = (mean_second - mean_first) / variance.sqrt()
            * (first.len() as f64 * second.len() as f64).sqrt()
            / n;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n:.0}\nn_{} = {}\nn_{} = {}\nmean_{} = {mean_first:.6}\nmean_{} = {mean_second:.6}\nr = {r:.6}",
                labels[0],
                first.len(),
                labels[1],
                second.len(),
                labels[0],
                labels[1]
            ),
        );
        Ok(())
    }
}

/// D'Agostino-Pearson 正态性检验 App。
pub struct DagostinoPearsonApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl DagostinoPearsonApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for DagostinoPearsonApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for DagostinoPearsonApp {
    fn id(&self) -> &str {
        "builtin.dagostino-pearson"
    }

    fn name(&self) -> &str {
        "D'Agostino-Pearson"
    }

    fn description(&self) -> &str {
        "D'Agostino-Pearson K2 正态性检验"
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
        if n < 10 {
            return Err("D'Agostino-Pearson requires at least ten values".into());
        }
        let nf = n as f64;
        let mean = values.iter().sum::<f64>() / nf;
        let m2 = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / nf;
        let m3 = values
            .iter()
            .map(|value| (value - mean).powi(3))
            .sum::<f64>()
            / nf;
        let m4 = values
            .iter()
            .map(|value| (value - mean).powi(4))
            .sum::<f64>()
            / nf;
        if m2 <= f64::EPSILON {
            return Err("D'Agostino-Pearson requires nonzero variance".into());
        }
        let skewness = m3 / m2.powf(1.5);
        let kurtosis = m4 / m2.powi(2);
        let beta2 = 3.0 * (nf * nf + 27.0 * nf - 70.0) * (nf + 1.0) * (nf + 3.0)
            / ((nf - 2.0) * (nf - 5.0) * (nf - 7.0) * (nf - 9.0));
        let w2 = -1.0 + (2.0 * (beta2 - 1.0)).sqrt();
        if w2 <= 0.0 {
            return Err("D'Agostino skewness correction is undefined".into());
        }
        let delta = 1.0 / (0.5 * w2.ln()).sqrt();
        let alpha = (2.0 / (w2 - 1.0)).sqrt();
        let y = skewness * ((nf + 1.0) * (nf + 3.0) / (6.0 * (nf - 2.0))).sqrt();
        let ratio = y / alpha;
        let z_skewness = delta * (ratio + (ratio * ratio + 1.0).sqrt()).ln();
        let expected_kurtosis = 3.0 * (nf - 1.0) / (nf + 1.0);
        let kurtosis_variance =
            24.0 * nf * (nf - 2.0) * (nf - 3.0) / ((nf + 1.0).powi(2) * (nf + 3.0) * (nf + 5.0));
        let x = (kurtosis - expected_kurtosis) / kurtosis_variance.sqrt();
        let sqrt_beta1 = 6.0 * (nf * nf - 5.0 * nf + 2.0) / ((nf + 7.0) * (nf + 9.0))
            * (6.0 * (nf + 3.0) * (nf + 5.0) / (nf * (nf - 2.0) * (nf - 3.0))).sqrt();
        let a = 6.0
            + 8.0 / sqrt_beta1
                * (2.0 / sqrt_beta1 + (1.0 + 4.0 / (sqrt_beta1 * sqrt_beta1)).sqrt());
        let z_kurtosis = ((1.0 - 2.0 / (9.0 * a))
            - ((1.0 - 2.0 / a) / (1.0 + x * (2.0 / (a - 4.0)).sqrt())).cbrt())
            / (2.0 / (9.0 * a)).sqrt();
        let k2 = z_skewness * z_skewness + z_kurtosis * z_kurtosis;
        let p_value = (-k2 / 2.0).exp();
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nskewness = {skewness:.6}\nkurtosis = {kurtosis:.6}\nZ_skew = {z_skewness:.6}\nZ_kurt = {z_kurtosis:.6}\nK2 = {k2:.6}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Kaplan-Meier 生存分析 App。
pub struct KaplanMeierApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 时间列。
    pub time: String,
    /// 事件列。
    pub event: String,
}

impl KaplanMeierApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            time: "Time".into(),
            event: "Event".into(),
        }
    }
}

impl Default for KaplanMeierApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KaplanMeierApp {
    fn id(&self) -> &str {
        "builtin.kaplan-meier"
    }

    fn name(&self) -> &str {
        "Kaplan-Meier"
    }

    fn description(&self) -> &str {
        "Kaplan-Meier 生存曲线"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let times = table
            .f64(&self.time)
            .ok_or_else(|| format!("column not found: {}", self.time))?;
        let events = table
            .f64(&self.event)
            .ok_or_else(|| format!("column not found: {}", self.event))?;
        let mut observations = times
            .iter()
            .zip(events.iter())
            .filter(|(time, event)| time.is_finite() && event.is_finite())
            .map(|(time, event)| (*time, *event > 0.5))
            .collect::<Vec<_>>();
        if observations.is_empty() {
            return Err("Kaplan-Meier requires observations".into());
        }
        observations.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let total = observations.len();
        let mut survival = 1.0_f64;
        let mut at_risk = total;
        let mut index = 0;
        let mut text = format!("n = {total}\n");
        let mut median_survival = None;
        let mut last_time = 0.0_f64;
        let mut restricted_mean_survival = 0.0_f64;
        while index < observations.len() {
            let time = observations[index].0;
            let mut events_here = 0;
            let mut censored_here = 0;
            while index < observations.len() && (observations[index].0 - time).abs() < 1e-12 {
                if observations[index].1 {
                    events_here += 1;
                } else {
                    censored_here += 1;
                }
                index += 1;
            }
            if events_here > 0 {
                restricted_mean_survival += survival * (time - last_time);
                last_time = time;
                survival *= 1.0 - events_here as f64 / at_risk as f64;
                if median_survival.is_none() && survival <= 0.5 {
                    median_survival = Some(time);
                }
                text.push_str(&format!(
                    "t = {time:.6}, at_risk = {at_risk}, events = {events_here}, survival = {survival:.6}\n"
                ));
            }
            if events_here == 0 {
                restricted_mean_survival += survival * (time - last_time);
                last_time = time;
            }
            at_risk -= events_here + censored_here;
        }
        if let Some(median) = median_survival {
            text.push_str(&format!("median_survival = {median:.6}\n"));
        } else {
            text.push_str("median_survival = inf\n");
        }
        text.push_str(&format!("rmst = {restricted_mean_survival:.6}\n"));
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Log-rank 生存曲线比较 App。
pub struct LogRankApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 时间列。
    pub time: String,
    /// 事件列。
    pub event: String,
    /// 分组列。
    pub group: String,
}

impl LogRankApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            time: "Time".into(),
            event: "Event".into(),
            group: "Group".into(),
        }
    }
}

impl Default for LogRankApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LogRankApp {
    fn id(&self) -> &str {
        "builtin.log-rank"
    }

    fn name(&self) -> &str {
        "Log-Rank"
    }

    fn description(&self) -> &str {
        "Log-Rank 生存曲线比较"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let times = table
            .f64(&self.time)
            .ok_or_else(|| format!("column not found: {}", self.time))?;
        let events = table
            .f64(&self.event)
            .ok_or_else(|| format!("column not found: {}", self.event))?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let length = times.len().min(events.len()).min(groups.len());
        let mut labels = Vec::new();
        for group in groups.iter().take(length) {
            if !group.is_empty() && !labels.contains(group) {
                labels.push(group.clone());
            }
        }
        if labels.len() != 2 {
            return Err("log-rank test requires exactly two groups".into());
        }
        labels.sort();
        let mut observations = Vec::new();
        for index in 0..length {
            let time = times[index];
            let event = events[index];
            let group = &groups[index];
            if !time.is_finite() || !event.is_finite() || group.is_empty() {
                continue;
            }
            let group_index = labels.iter().position(|value| value == group).unwrap();
            observations.push((time, event > 0.5, group_index));
        }
        if observations.is_empty() {
            return Err("log-rank test requires observations".into());
        }
        observations.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut risk = [0usize; 2];
        for (_, _, group) in &observations {
            risk[*group] += 1;
        }
        let mut observed_first = 0.0_f64;
        let mut expected_first = 0.0_f64;
        let mut variance = 0.0_f64;
        let mut index = 0;
        while index < observations.len() {
            let time = observations[index].0;
            let mut events_here = [0usize; 2];
            let mut censored_here = [0usize; 2];
            while index < observations.len() && (observations[index].0 - time).abs() < 1e-12 {
                let (_, event, group) = observations[index];
                if event {
                    events_here[group] += 1;
                } else {
                    censored_here[group] += 1;
                }
                index += 1;
            }
            let total_risk = risk[0] + risk[1];
            let total_events = events_here[0] + events_here[1];
            if total_events > 0 && total_risk > 1 {
                let n1 = risk[0] as f64;
                let n2 = risk[1] as f64;
                let d = total_events as f64;
                let n = total_risk as f64;
                observed_first += events_here[0] as f64;
                expected_first += n1 * d / n;
                variance += n1 * n2 * d * (n - d) / (n * n * (n - 1.0));
            }
            risk[0] -= events_here[0] + censored_here[0];
            risk[1] -= events_here[1] + censored_here[1];
        }
        if variance <= f64::EPSILON {
            return Err("log-rank test is undefined with zero variance".into());
        }
        let statistic = (observed_first - expected_first).powi(2) / variance;
        let p_value = regularized_gamma_q(0.5, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "groups = {}\nobserved = {observed_first:.6}\nexpected = {expected_first:.6}\nchi2 = {statistic:.6}\np = {p_value:.6}",
                labels.len()
            ),
        );
        Ok(())
    }
}

/// Cohen's d / Hedges' g 效应量 App。
pub struct CohensDApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
}

impl CohensDApp {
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

impl Default for CohensDApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CohensDApp {
    fn id(&self) -> &str {
        "builtin.cohens-d"
    }

    fn name(&self) -> &str {
        "Cohen's d"
    }

    fn description(&self) -> &str {
        "Cohen's d / Hedges' g 效应量"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut labels = Vec::new();
        let mut pairs = Vec::new();
        for (label, value) in groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
        {
            if label.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(label) {
                labels.push(label.clone());
            }
            pairs.push((label.clone(), *value));
        }
        if labels.len() != 2 {
            return Err("Cohen's d requires exactly two groups".into());
        }
        labels.sort();
        let first = pairs
            .iter()
            .filter(|(label, _)| label == &labels[0])
            .map(|(_, value)| *value)
            .collect::<Vec<_>>();
        let second = pairs
            .iter()
            .filter(|(label, _)| label == &labels[1])
            .map(|(_, value)| *value)
            .collect::<Vec<_>>();
        if first.len() < 2 || second.len() < 2 {
            return Err("Cohen's d requires at least two values per group".into());
        }
        let mean_first = first.iter().sum::<f64>() / first.len() as f64;
        let mean_second = second.iter().sum::<f64>() / second.len() as f64;
        let variance_first = first
            .iter()
            .map(|value| (value - mean_first).powi(2))
            .sum::<f64>()
            / (first.len() - 1) as f64;
        let variance_second = second
            .iter()
            .map(|value| (value - mean_second).powi(2))
            .sum::<f64>()
            / (second.len() - 1) as f64;
        let degrees = (first.len() + second.len() - 2) as f64;
        let pooled_variance = ((first.len() - 1) as f64 * variance_first
            + (second.len() - 1) as f64 * variance_second)
            / degrees;
        if pooled_variance <= f64::EPSILON {
            return Err("Cohen's d is undefined with zero pooled variance".into());
        }
        let pooled_deviation = pooled_variance.sqrt();
        let d = (mean_second - mean_first) / pooled_deviation;
        let total = (first.len() + second.len()) as f64;
        let correction = if total > 3.0 {
            1.0 - 3.0 / (4.0 * total - 9.0)
        } else {
            1.0
        };
        let g = d * correction;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "mean_{} = {mean_first:.6}\nmean_{} = {mean_second:.6}\npooled_sd = {pooled_deviation:.6}\nd = {d:.6}\ng = {g:.6}",
                labels[0], labels[1]
            ),
        );
        Ok(())
    }
}

/// 方差膨胀因子 App。
pub struct VifApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl VifApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for VifApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for VifApp {
    fn id(&self) -> &str {
        "builtin.vif"
    }

    fn name(&self) -> &str {
        "VIF"
    }

    fn description(&self) -> &str {
        "方差膨胀因子"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let columns = table
            .columns
            .iter()
            .filter(|column| {
                matches!(column.role, ColumnRole::X | ColumnRole::Y) && !column.values.is_empty()
            })
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if columns.len() < 2 {
            return Err("VIF requires at least two numeric X/Y columns".into());
        }
        let rows = columns
            .iter()
            .map(|(_, values)| values.len())
            .min()
            .unwrap_or(0);
        let mut data = Vec::new();
        for row in 0..rows {
            let values = columns
                .iter()
                .map(|(_, column)| column[row])
                .collect::<Vec<_>>();
            if values.iter().all(|value| value.is_finite()) {
                data.push(values);
            }
        }
        if data.len() < 3 {
            return Err("VIF requires at least three complete rows".into());
        }
        let means = (0..columns.len())
            .map(|column| data.iter().map(|row| row[column]).sum::<f64>() / data.len() as f64)
            .collect::<Vec<_>>();
        let mut text = String::from("VIF\n");
        for target in 0..columns.len() {
            let predictor_indices = (0..columns.len())
                .filter(|index| *index != target)
                .collect::<Vec<_>>();
            let p = predictor_indices.len();
            let mut ata = vec![vec![0.0_f64; p]; p];
            let mut aty = vec![0.0_f64; p];
            let mut sst = 0.0_f64;
            for row in &data {
                let y = row[target] - means[target];
                sst += y * y;
                for (left, left_index) in predictor_indices.iter().enumerate() {
                    let x_left = row[*left_index] - means[*left_index];
                    aty[left] += x_left * y;
                    for (right, right_index) in predictor_indices.iter().enumerate() {
                        let x_right = row[*right_index] - means[*right_index];
                        ata[left][right] += x_left * x_right;
                    }
                }
            }
            let coefficients = solve_linear(&mut ata, &mut aty);
            let r_squared = if let Some(coefficients) = coefficients {
                let mut sse = 0.0_f64;
                for row in &data {
                    let y = row[target] - means[target];
                    let fitted = predictor_indices
                        .iter()
                        .zip(coefficients.iter())
                        .map(|(index, coefficient)| (row[*index] - means[*index]) * coefficient)
                        .sum::<f64>();
                    sse += (y - fitted).powi(2);
                }
                if sst <= f64::EPSILON {
                    return Err("VIF is undefined for a constant column".into());
                }
                1.0 - sse / sst
            } else {
                1.0
            };
            let vif = if 1.0 - r_squared <= 1e-12 {
                f64::INFINITY
            } else {
                1.0 / (1.0 - r_squared)
            };
            if vif.is_finite() {
                text.push_str(&format!("{}: VIF = {vif:.6}\n", columns[target].0));
            } else {
                text.push_str(&format!("{}: VIF = inf\n", columns[target].0));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 逻辑回归 App（单数值预测变量）。
pub struct LogisticRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 预测变量列。
    pub x: String,
    /// 二分类结果列。
    pub outcome: String,
}

impl LogisticRegressionApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            outcome: "Outcome".into(),
        }
    }
}

impl Default for LogisticRegressionApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LogisticRegressionApp {
    fn id(&self) -> &str {
        "builtin.logistic-regression"
    }

    fn name(&self) -> &str {
        "Logistic Regression"
    }

    fn description(&self) -> &str {
        "逻辑回归（单数值预测变量）"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let predictor = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let mut labels = Vec::new();
        let mut observations = Vec::new();
        for (outcome, value) in outcomes
            .iter()
            .zip(predictor.iter())
            .take(outcomes.len().min(predictor.len()))
        {
            if outcome.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
            observations.push((*value, outcome.clone()));
        }
        if labels.len() != 2 {
            return Err("Logistic regression requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let positive_count = observations
            .iter()
            .filter(|(_, label)| label == positive)
            .count();
        let negative_count = observations.len() - positive_count;
        if positive_count == 0 || negative_count == 0 {
            return Err("Logistic regression requires both outcome classes".into());
        }
        let mut intercept = ((positive_count as f64 + 0.5) / (negative_count as f64 + 0.5)).ln();
        let mut slope = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let mut gradient_intercept = 0.0_f64;
            let mut gradient_slope = 0.0_f64;
            let mut hessian_intercept = 0.0_f64;
            let mut hessian_cross = 0.0_f64;
            let mut hessian_slope = 0.0_f64;
            for (value, label) in &observations {
                let target = if label == positive { 1.0 } else { 0.0 };
                let linear = (intercept + slope * value).clamp(-30.0, 30.0);
                let probability = 1.0 / (1.0 + (-linear).exp());
                let residual = target - probability;
                let weight = probability * (1.0 - probability);
                gradient_intercept += residual;
                gradient_slope += value * residual;
                hessian_intercept += weight;
                hessian_cross += value * weight;
                hessian_slope += value * value * weight;
            }
            let determinant = hessian_intercept * hessian_slope - hessian_cross * hessian_cross;
            if determinant.abs() <= 1e-12 {
                break;
            }
            let delta_intercept =
                (hessian_slope * gradient_intercept - hessian_cross * gradient_slope) / determinant;
            let delta_slope = (hessian_intercept * gradient_slope
                - hessian_cross * gradient_intercept)
                / determinant;
            intercept -= delta_intercept;
            slope -= delta_slope;
            if delta_intercept.abs().max(delta_slope.abs()) <= 1e-8 {
                converged = true;
                break;
            }
        }
        let mut log_likelihood = 0.0_f64;
        for (value, label) in &observations {
            let target = if label == positive { 1.0 } else { 0.0 };
            let linear = (intercept + slope * value).clamp(-30.0, 30.0);
            let probability = (1.0 / (1.0 + (-linear).exp())).clamp(1e-12, 1.0 - 1e-12);
            log_likelihood += target * probability.ln() + (1.0 - target) * (1.0 - probability).ln();
        }
        let baseline_probability = positive_count as f64 / observations.len() as f64;
        let null_log_likelihood = positive_count as f64 * baseline_probability.ln()
            + negative_count as f64 * (1.0 - baseline_probability).ln();
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 4.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "positive = {positive}\nn = {}\nn_positive = {positive_count}\nn_negative = {negative_count}\niterations = {iterations}\nconverged = {converged}\nintercept = {intercept:.6}\nslope = {slope:.6}\nOR = {:.6}\nlog_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nAIC = {aic:.6}",
                observations.len(),
                slope.exp()
            ),
        );
        Ok(())
    }
}

/// Poisson 回归 App（单数值预测变量、log 链接）。
pub struct PoissonRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 预测变量列。
    pub x: String,
    /// 计数结果列。
    pub count: String,
}

impl PoissonRegressionApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            count: "Y".into(),
        }
    }
}

impl Default for PoissonRegressionApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for PoissonRegressionApp {
    fn id(&self) -> &str {
        "builtin.poisson-regression"
    }

    fn name(&self) -> &str {
        "Poisson Regression"
    }

    fn description(&self) -> &str {
        "Poisson 回归（单数值预测变量）"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let predictor = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let counts = table
            .f64(&self.count)
            .ok_or_else(|| format!("column not found: {}", self.count))?;
        let observations = predictor
            .iter()
            .zip(counts.iter())
            .take(predictor.len().min(counts.len()))
            .filter(|(value, count)| value.is_finite() && count.is_finite() && **count >= 0.0)
            .map(|(value, count)| (*value, *count))
            .collect::<Vec<_>>();
        if observations.len() < 2 {
            return Err("Poisson regression requires at least two observations".into());
        }
        let mean =
            observations.iter().map(|(_, count)| *count).sum::<f64>() / observations.len() as f64;
        if mean <= 0.0 {
            return Err("Poisson regression requires positive counts".into());
        }
        let mut intercept = mean.ln();
        let mut slope = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let mut gradient_intercept = 0.0_f64;
            let mut gradient_slope = 0.0_f64;
            let mut hessian_intercept = 0.0_f64;
            let mut hessian_cross = 0.0_f64;
            let mut hessian_slope = 0.0_f64;
            for (value, count) in &observations {
                let linear = (intercept + slope * value).clamp(-30.0, 30.0);
                let mean_value = linear.exp();
                let residual = count - mean_value;
                gradient_intercept += residual;
                gradient_slope += value * residual;
                hessian_intercept += mean_value;
                hessian_cross += value * mean_value;
                hessian_slope += value * value * mean_value;
            }
            let determinant = hessian_intercept * hessian_slope - hessian_cross * hessian_cross;
            if determinant.abs() <= 1e-12 {
                break;
            }
            let delta_intercept =
                (hessian_slope * gradient_intercept - hessian_cross * gradient_slope) / determinant;
            let delta_slope = (hessian_intercept * gradient_slope
                - hessian_cross * gradient_intercept)
                / determinant;
            intercept -= delta_intercept;
            slope -= delta_slope;
            if delta_intercept.abs().max(delta_slope.abs()) <= 1e-8 {
                converged = true;
                break;
            }
        }
        let mut log_likelihood = 0.0_f64;
        for (value, count) in &observations {
            let linear = (intercept + slope * value).clamp(-30.0, 30.0);
            let mean_value = linear.exp();
            log_likelihood += count * mean_value.ln() - mean_value - ln_gamma(count + 1.0);
        }
        let mean_count =
            observations.iter().map(|(_, count)| *count).sum::<f64>() / observations.len() as f64;
        let null_log_likelihood = observations
            .iter()
            .map(|(_, count)| count * mean_count.ln() - mean_count - ln_gamma(count + 1.0))
            .sum::<f64>();
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 4.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\niterations = {iterations}\nconverged = {converged}\nintercept = {intercept:.6}\nslope = {slope:.6}\nIRR = {:.6}\nlog_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nAIC = {aic:.6}",
                observations.len(),
                slope.exp()
            ),
        );
        Ok(())
    }
}

/// Goodman-Kruskal Gamma 有序关联 App。
pub struct GoodmanKruskalGammaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一数值列。
    pub x: String,
    /// 第二数值列。
    pub y: String,
}

impl GoodmanKruskalGammaApp {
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

impl Default for GoodmanKruskalGammaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for GoodmanKruskalGammaApp {
    fn id(&self) -> &str {
        "builtin.goodman-kruskal-gamma"
    }

    fn name(&self) -> &str {
        "Goodman-Kruskal Gamma"
    }

    fn description(&self) -> &str {
        "Goodman-Kruskal Gamma 有序关联"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let second = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let observations = first
            .iter()
            .zip(second.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if observations.len() < 2 {
            return Err("Goodman-Kruskal Gamma requires at least two pairs".into());
        }
        let mut concordant = 0usize;
        let mut discordant = 0usize;
        for left in 0..observations.len() {
            for right in left + 1..observations.len() {
                let dx = observations[left].0 - observations[right].0;
                let dy = observations[left].1 - observations[right].1;
                if dx == 0.0 || dy == 0.0 {
                    continue;
                }
                if (dx > 0.0 && dy > 0.0) || (dx < 0.0 && dy < 0.0) {
                    concordant += 1;
                } else {
                    discordant += 1;
                }
            }
        }
        if concordant + discordant == 0 {
            return Err("Goodman-Kruskal Gamma is undefined without ranked pairs".into());
        }
        let gamma = (concordant as f64 - discordant as f64) / (concordant + discordant) as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nconcordant = {concordant}\ndiscordant = {discordant}\ngamma = {gamma:.6}",
                observations.len()
            ),
        );
        Ok(())
    }
}

/// Somers' D 有序关联 App。
pub struct SomersDApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一数值列。
    pub x: String,
    /// 第二数值列。
    pub y: String,
}

impl SomersDApp {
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

impl Default for SomersDApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for SomersDApp {
    fn id(&self) -> &str {
        "builtin.somers-d"
    }

    fn name(&self) -> &str {
        "Somers' D"
    }

    fn description(&self) -> &str {
        "Somers' D 有序关联"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let second = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let observations = first
            .iter()
            .zip(second.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if observations.len() < 2 {
            return Err("Somers' D requires at least two pairs".into());
        }
        let mut concordant = 0usize;
        let mut discordant = 0usize;
        let mut ties_x = 0usize;
        let mut ties_y = 0usize;
        for left in 0..observations.len() {
            for right in left + 1..observations.len() {
                let dx = observations[left].0 - observations[right].0;
                let dy = observations[left].1 - observations[right].1;
                if dx == 0.0 && dy == 0.0 {
                    continue;
                }
                if dx == 0.0 {
                    ties_x += 1;
                } else if dy == 0.0 {
                    ties_y += 1;
                } else if (dx > 0.0 && dy > 0.0) || (dx < 0.0 && dy < 0.0) {
                    concordant += 1;
                } else {
                    discordant += 1;
                }
            }
        }
        let dependent_denominator = concordant + discordant + ties_y;
        let independent_denominator = concordant + discordant + ties_x;
        if dependent_denominator == 0 || independent_denominator == 0 {
            return Err("Somers' D is undefined without comparable pairs".into());
        }
        let d_yx = (concordant as f64 - discordant as f64) / dependent_denominator as f64;
        let d_xy = (concordant as f64 - discordant as f64) / independent_denominator as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nconcordant = {concordant}\ndiscordant = {discordant}\nties_x = {ties_x}\nties_y = {ties_y}\nd_yx = {d_yx:.6}\nd_xy = {d_xy:.6}",
                observations.len()
            ),
        );
        Ok(())
    }
}

/// Yule's Q / Phi 2×2 分类关联 App。
pub struct YulesQApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一分类列。
    pub x: String,
    /// 第二分类列。
    pub y: String,
}

impl YulesQApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "Group".into(),
            y: "Outcome".into(),
        }
    }
}

impl Default for YulesQApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for YulesQApp {
    fn id(&self) -> &str {
        "builtin.yules-q"
    }

    fn name(&self) -> &str {
        "Yule's Q"
    }

    fn description(&self) -> &str {
        "Yule's Q 与 Phi 2×2 关联"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let first = table
            .column(&self.x)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.x))?;
        let second = table
            .column(&self.y)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.y))?;
        let mut first_labels = Vec::new();
        let mut second_labels = Vec::new();
        for (left, right) in first.iter().zip(second.iter()) {
            if left.is_empty() || right.is_empty() {
                continue;
            }
            if !first_labels.contains(left) {
                first_labels.push(left.clone());
            }
            if !second_labels.contains(right) {
                second_labels.push(right.clone());
            }
        }
        if first_labels.len() != 2 || second_labels.len() != 2 {
            return Err("Yule's Q requires two categories in each column".into());
        }
        first_labels.sort();
        second_labels.sort();
        let mut counts = [[0usize; 2]; 2];
        for (left, right) in first.iter().zip(second.iter()) {
            let Some(row) = first_labels.iter().position(|label| label == left) else {
                continue;
            };
            let Some(column) = second_labels.iter().position(|label| label == right) else {
                continue;
            };
            counts[row][column] += 1;
        }
        let (a, b, c, d) = (
            counts[0][0] as f64,
            counts[0][1] as f64,
            counts[1][0] as f64,
            counts[1][1] as f64,
        );
        let q_denominator = a * d + b * c;
        if q_denominator <= f64::EPSILON {
            return Err("Yule's Q is undefined with zero denominator".into());
        }
        let q = (a * d - b * c) / q_denominator;
        let phi_denominator = ((a + b) * (c + d) * (a + c) * (b + d)).sqrt();
        if phi_denominator <= f64::EPSILON {
            return Err("Phi coefficient is undefined with zero denominator".into());
        }
        let phi = (a * d - b * c) / phi_denominator;
        context.push_result(
            self.id(),
            self.name(),
            format!("a = {a}\nb = {b}\nc = {c}\nd = {d}\nQ = {q:.6}\nphi = {phi:.6}"),
        );
        Ok(())
    }
}

/// Probit 回归 App（单数值预测变量）。
pub struct ProbitRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 预测变量列。
    pub x: String,
    /// 二分类结果列。
    pub outcome: String,
}

impl ProbitRegressionApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            outcome: "Outcome".into(),
        }
    }
}

impl Default for ProbitRegressionApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ProbitRegressionApp {
    fn id(&self) -> &str {
        "builtin.probit-regression"
    }

    fn name(&self) -> &str {
        "Probit Regression"
    }

    fn description(&self) -> &str {
        "Probit 回归（单数值预测变量）"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let outcomes = table
            .column(&self.outcome)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.outcome))?;
        let predictor = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let mut labels = Vec::new();
        let mut observations = Vec::new();
        for (outcome, value) in outcomes
            .iter()
            .zip(predictor.iter())
            .take(outcomes.len().min(predictor.len()))
        {
            if outcome.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(outcome) {
                labels.push(outcome.clone());
            }
            observations.push((*value, outcome.clone()));
        }
        if labels.len() != 2 {
            return Err("Probit regression requires exactly two outcome classes".into());
        }
        labels.sort();
        let positive = &labels[1];
        let positive_count = observations
            .iter()
            .filter(|(_, label)| label == positive)
            .count();
        let negative_count = observations.len() - positive_count;
        if positive_count == 0 || negative_count == 0 {
            return Err("Probit regression requires both outcome classes".into());
        }
        let mut intercept = 0.0_f64;
        let mut slope = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let mut a00 = 0.0_f64;
            let mut a01 = 0.0_f64;
            let mut a11 = 0.0_f64;
            let mut rhs0 = 0.0_f64;
            let mut rhs1 = 0.0_f64;
            for (value, label) in &observations {
                let target = if label == positive { 1.0 } else { 0.0 };
                let linear = (intercept + slope * value).clamp(-8.0, 8.0);
                let probability = normal_cdf(linear).clamp(1e-12, 1.0 - 1e-12);
                let density = (-0.5 * linear * linear).exp() / (2.0 * std::f64::consts::PI).sqrt();
                let weight = density * density / (probability * (1.0 - probability));
                let working = linear + (target - probability) / density;
                a00 += weight;
                a01 += value * weight;
                a11 += value * value * weight;
                rhs0 += weight * working;
                rhs1 += value * weight * working;
            }
            let determinant = a00 * a11 - a01 * a01;
            if determinant.abs() <= 1e-12 {
                break;
            }
            let new_intercept = (a11 * rhs0 - a01 * rhs1) / determinant;
            let new_slope = (a00 * rhs1 - a01 * rhs0) / determinant;
            let delta = (new_intercept - intercept)
                .abs()
                .max((new_slope - slope).abs());
            intercept = new_intercept;
            slope = new_slope;
            if delta <= 1e-8 {
                converged = true;
                break;
            }
        }
        let intercept = if intercept.abs() < 5e-7 {
            0.0
        } else {
            intercept
        };
        let slope = if slope.abs() < 5e-7 { 0.0 } else { slope };
        let mut log_likelihood = 0.0_f64;
        for (value, label) in &observations {
            let target = if label == positive { 1.0 } else { 0.0 };
            let linear = (intercept + slope * value).clamp(-8.0, 8.0);
            let probability = normal_cdf(linear).clamp(1e-12, 1.0 - 1e-12);
            log_likelihood += target * probability.ln() + (1.0 - target) * (1.0 - probability).ln();
        }
        let baseline_probability = positive_count as f64 / observations.len() as f64;
        let null_log_likelihood = positive_count as f64 * baseline_probability.ln()
            + negative_count as f64 * (1.0 - baseline_probability).ln();
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 4.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "positive = {positive}\nn = {}\nn_positive = {positive_count}\nn_negative = {negative_count}\niterations = {iterations}\nconverged = {converged}\nintercept = {intercept:.6}\nslope = {slope:.6}\nOR = {:.6}\nlog_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nAIC = {aic:.6}",
                observations.len(),
                slope.exp()
            ),
        );
        Ok(())
    }
}

/// Grubbs 离群值检验 App。
pub struct GrubbsTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数值列。
    pub column: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl GrubbsTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            alpha: 0.05,
        }
    }
}

impl Default for GrubbsTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for GrubbsTestApp {
    fn id(&self) -> &str {
        "builtin.grubbs-test"
    }

    fn name(&self) -> &str {
        "Grubbs' Test"
    }

    fn description(&self) -> &str {
        "Grubbs 离群值检验"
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
        if n < 3 {
            return Err("Grubbs' test requires at least three values".into());
        }
        if !(self.alpha > 0.0 && self.alpha < 1.0) {
            return Err("Grubbs' test requires alpha in (0, 1)".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= f64::EPSILON {
            return Err("Grubbs' test is undefined with zero variance".into());
        }
        let deviation = variance.sqrt();
        let (index, maximum) = values
            .iter()
            .enumerate()
            .map(|(index, value)| (index, (value - mean).abs()))
            .max_by(|left, right| {
                left.1
                    .partial_cmp(&right.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or((0, 0.0));
        let statistic = maximum / deviation;
        let degrees = (n - 2) as f64;
        let critical_t = student_t_quantile(1.0 - self.alpha / (2.0 * n as f64), degrees);
        let critical = ((n - 1) as f64 / (n as f64).sqrt())
            * (critical_t * critical_t / (degrees + critical_t * critical_t)).sqrt();
        let significant = statistic > critical;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nstd_dev = {deviation:.6}\noutlier_index = {index}\nG = {statistic:.6}\nG_critical = {critical:.6}\nsignificant = {significant}"
            ),
        );
        Ok(())
    }
}

fn student_t_cdf(t: f64, degrees: f64) -> f64 {
    let x = degrees / (degrees + t * t);
    let beta = regularized_beta(x, degrees / 2.0, 0.5);
    if t >= 0.0 {
        1.0 - 0.5 * beta
    } else {
        0.5 * beta
    }
}

fn student_t_quantile(probability: f64, degrees: f64) -> f64 {
    if probability == 0.5 {
        return 0.0;
    }
    if probability <= 0.5 {
        return -student_t_quantile(1.0 - probability, degrees);
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    while student_t_cdf(high, degrees) < probability && high < 1e6 {
        high *= 2.0;
    }
    for _ in 0..100 {
        let middle = (low + high) * 0.5;
        if student_t_cdf(middle, degrees) < probability {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) * 0.5
}

/// Dunn 事后多重比较 App。
pub struct DunnTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl DunnTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
            alpha: 0.05,
        }
    }
}

impl Default for DunnTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for DunnTestApp {
    fn id(&self) -> &str {
        "builtin.dunn-test"
    }

    fn name(&self) -> &str {
        "Dunn's Test"
    }

    fn description(&self) -> &str {
        "Dunn 事后多重比较"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let observations = groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
            .filter(|(label, value)| !label.is_empty() && value.is_finite())
            .map(|(label, value)| (label.clone(), *value))
            .collect::<Vec<_>>();
        let n = observations.len();
        if n < 2 {
            return Err("Dunn's test requires at least two observations".into());
        }
        let mut labels = Vec::new();
        for (label, _) in &observations {
            if !labels.contains(label) {
                labels.push(label.clone());
            }
        }
        labels.sort();
        if labels.len() < 2 {
            return Err("Dunn's test requires at least two groups".into());
        }
        let mut order = observations.iter().enumerate().collect::<Vec<_>>();
        order.sort_by(|left, right| {
            left.1
                .1
                .partial_cmp(&right.1.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut ranks = vec![0.0_f64; n];
        let mut tie_sum = 0.0_f64;
        let mut index = 0;
        while index < n {
            let mut end = index + 1;
            while end < n && (order[end].1.1 - order[index].1.1).abs() < 1e-12 {
                end += 1;
            }
            let average = (index + 1 + end) as f64 * 0.5;
            for position in index..end {
                ranks[order[position].0] = average;
            }
            let tied = (end - index) as f64;
            if tied > 1.0 {
                tie_sum += tied * tied * tied - tied;
            }
            index = end;
        }
        let variance_factor =
            n as f64 * (n as f64 + 1.0) / 12.0 - tie_sum / (12.0 * (n - 1) as f64);
        if variance_factor <= f64::EPSILON {
            return Err("Dunn's test is undefined with zero rank variance".into());
        }
        let mut counts = vec![0usize; labels.len()];
        let mut means = vec![0.0_f64; labels.len()];
        for (index, (label, _)) in observations.iter().enumerate() {
            let group_index = labels
                .iter()
                .position(|candidate| candidate == label)
                .unwrap_or(0);
            counts[group_index] += 1;
            means[group_index] += ranks[index];
        }
        for (mean, count) in means.iter_mut().zip(counts.iter()) {
            *mean /= *count as f64;
        }
        let pair_count = labels.len() * (labels.len() - 1) / 2;
        let mut text = format!(
            "n = {n}\ngroups = {}\nalpha = {:.2}\n",
            labels.len(),
            self.alpha
        );
        for ((label, mean), count) in labels.iter().zip(means.iter()).zip(counts.iter()) {
            text.push_str(&format!("{label}: n = {count}, mean_rank = {mean:.6}\n"));
        }
        for left in 0..labels.len() {
            for right in left + 1..labels.len() {
                let difference = means[left] - means[right];
                let denominator = (variance_factor
                    * (1.0 / counts[left] as f64 + 1.0 / counts[right] as f64))
                    .sqrt();
                if denominator <= f64::EPSILON {
                    continue;
                }
                let z = difference / denominator;
                let p = (2.0 * (1.0 - normal_cdf(z.abs())) * pair_count as f64).min(1.0);
                text.push_str(&format!(
                    "{} vs {}: z = {z:.6}, p = {p:.6}, significant = {}\n",
                    labels[left],
                    labels[right],
                    p < self.alpha
                ));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Cox 比例风险回归 App（单协变量，Breslow ties）。
pub struct CoxRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 时间列。
    pub time: String,
    /// 事件列。
    pub event: String,
    /// 协变量列。
    pub x: String,
}

impl CoxRegressionApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            time: "Time".into(),
            event: "Event".into(),
            x: "X".into(),
        }
    }
}

impl Default for CoxRegressionApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CoxRegressionApp {
    fn id(&self) -> &str {
        "builtin.cox-regression"
    }

    fn name(&self) -> &str {
        "Cox Regression"
    }

    fn description(&self) -> &str {
        "Cox 比例风险回归（单协变量）"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let times = table
            .f64(&self.time)
            .ok_or_else(|| format!("column not found: {}", self.time))?;
        let events = table
            .f64(&self.event)
            .ok_or_else(|| format!("column not found: {}", self.event))?;
        let predictors = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let mut observations = times
            .iter()
            .zip(events.iter())
            .zip(predictors.iter())
            .filter(|((time, event), x)| time.is_finite() && event.is_finite() && x.is_finite())
            .map(|((time, event), x)| (*time, *event > 0.5, *x))
            .collect::<Vec<_>>();
        let event_count = observations.iter().filter(|(_, event, _)| *event).count();
        if observations.len() < 2 || event_count == 0 {
            return Err("Cox regression requires observations and events".into());
        }
        observations.sort_by(|left, right| {
            right
                .0
                .partial_cmp(&left.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let evaluate = |beta: f64| -> (f64, f64, f64) {
            let mut score = 0.0_f64;
            let mut information = 0.0_f64;
            let mut log_likelihood = 0.0_f64;
            let mut sum_weight = 0.0_f64;
            let mut sum_weight_x = 0.0_f64;
            let mut sum_weight_x2 = 0.0_f64;
            let mut index = 0;
            while index < observations.len() {
                let time = observations[index].0;
                let mut events_here = 0usize;
                let mut event_x = 0.0_f64;
                while index < observations.len() && (observations[index].0 - time).abs() < 1e-12 {
                    let x = observations[index].2;
                    let weight = (beta * x).clamp(-30.0, 30.0).exp();
                    sum_weight += weight;
                    sum_weight_x += weight * x;
                    sum_weight_x2 += weight * x * x;
                    if observations[index].1 {
                        events_here += 1;
                        event_x += x;
                    }
                    index += 1;
                }
                if events_here > 0 {
                    let count = events_here as f64;
                    let mean_x = sum_weight_x / sum_weight;
                    score += event_x - count * mean_x;
                    information += count * (sum_weight_x2 / sum_weight - mean_x * mean_x);
                    log_likelihood += beta * event_x - count * sum_weight.ln();
                }
            }
            (score, information, log_likelihood)
        };
        let mut beta = 0.0_f64;
        let mut iterations = 0;
        let mut converged = false;
        for iteration in 1..=100 {
            iterations = iteration;
            let (score, information, _) = evaluate(beta);
            if information <= 1e-12 {
                break;
            }
            let delta = score / information;
            beta += delta;
            if delta.abs() <= 1e-8 {
                converged = true;
                break;
            }
        }
        let (_, _, log_likelihood) = evaluate(beta);
        let mut comparable = 0.0_f64;
        let mut concordant = 0.0_f64;
        for left in 0..observations.len() {
            for right in left + 1..observations.len() {
                let (left_time, left_event, left_x) = observations[left];
                let (right_time, right_event, right_x) = observations[right];
                if (left_time - right_time).abs() < 1e-12 {
                    continue;
                }
                let (earlier_event, earlier_x, later_x) = if left_time < right_time {
                    (left_event, left_x, right_x)
                } else {
                    (right_event, right_x, left_x)
                };
                if !earlier_event {
                    continue;
                }
                let earlier_risk = (beta * earlier_x).exp();
                let later_risk = (beta * later_x).exp();
                comparable += 1.0;
                if earlier_risk > later_risk {
                    concordant += 1.0;
                } else if (earlier_risk - later_risk).abs() < 1e-12 {
                    concordant += 0.5;
                }
            }
        }
        let concordance = if comparable > 0.0 {
            concordant / comparable
        } else {
            0.5
        };
        let (_, _, null_log_likelihood) = evaluate(0.0);
        let mcfadden = 1.0 - log_likelihood / null_log_likelihood;
        let aic = 2.0 - 2.0 * log_likelihood;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nevents = {event_count}\niterations = {iterations}\nconverged = {converged}\nbeta = {beta:.6}\nHR = {:.6}\nlog_partial_likelihood = {log_likelihood:.6}\nmcfadden_r2 = {mcfadden:.6}\nconcordance = {concordance:.6}\nAIC = {aic:.6}",
                observations.len(),
                beta.exp()
            ),
        );
        Ok(())
    }
}

/// Shapiro-Wilk 正态性检验 App。
pub struct ShapiroWilkApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数值列。
    pub column: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl ShapiroWilkApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            alpha: 0.05,
        }
    }
}

impl Default for ShapiroWilkApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ShapiroWilkApp {
    fn id(&self) -> &str {
        "builtin.shapiro-wilk"
    }

    fn name(&self) -> &str {
        "Shapiro-Wilk"
    }

    fn description(&self) -> &str {
        "Shapiro-Wilk 正态性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let mut values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        if n < 3 || n > 5000 {
            return Err("Shapiro-Wilk requires 3 to 5000 values".into());
        }
        let range = values[n - 1] - values[0];
        if range <= f64::EPSILON {
            return Err("Shapiro-Wilk is undefined for constant data".into());
        }
        let scaled = values.iter().map(|value| value / range).collect::<Vec<_>>();
        let mean = scaled.iter().sum::<f64>() / n as f64;
        let centered = scaled.iter().map(|value| value - mean).collect::<Vec<_>>();
        let weights = shapiro_wilk_weights(n);
        let sum_a2 = weights.iter().map(|value| value * value).sum::<f64>();
        let sum_x2 = centered.iter().map(|value| value * value).sum::<f64>();
        let cross = weights
            .iter()
            .zip(centered.iter())
            .map(|(a, x)| a * x)
            .sum::<f64>();
        if sum_x2 <= f64::EPSILON {
            return Err("Shapiro-Wilk is undefined for zero variance".into());
        }
        let product = (sum_a2 * sum_x2).sqrt();
        let w1 = (((product - cross) * (product + cross)) / (sum_a2 * sum_x2)).max(0.0);
        let w = (1.0 - w1).clamp(0.0, 1.0);
        let p_value = if n == 3 {
            (6.0 / std::f64::consts::PI * (w.sqrt().asin() - std::f64::consts::PI / 3.0))
                .clamp(0.0, 1.0)
        } else if w1 <= 0.0 {
            1.0
        } else if n <= 11 {
            let gma = polyval(&[0.459, -2.273], n as f64);
            let mu = polyval(&[-6.714e-4, 0.025054, -0.39978, 0.544], n as f64);
            let sigma = polyval(&[-0.0020322, 0.062767, -0.77857, 1.3822], n as f64).exp();
            let z = (-(gma - w1.ln()).ln() - mu) / sigma;
            1.0 - normal_cdf(z)
        } else {
            let u = (n as f64).ln();
            let mu = polyval(&[0.0038915, -0.083751, -0.31082, -1.5861], u);
            let sigma = polyval(&[0.0030302, -0.082676, -0.4803], u).exp();
            let z = (w1.ln() - mu) / sigma;
            1.0 - normal_cdf(z)
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nW = {w:.6}\np = {p_value:.6}\nalpha = {:.2}\nsignificant = {}",
                self.alpha,
                p_value < self.alpha
            ),
        );
        Ok(())
    }
}

fn polyval(coefficients: &[f64], x: f64) -> f64 {
    coefficients
        .iter()
        .fold(0.0_f64, |acc, coefficient| acc * x + coefficient)
}

fn shapiro_wilk_weights(n: usize) -> Vec<f64> {
    let nh = n / 2;
    let mut weights = vec![0.0_f64; n];
    if n == 3 {
        let value = 0.5_f64.sqrt();
        weights[0] = -value;
        weights[2] = value;
        return weights;
    }
    let mut m = Vec::with_capacity(nh);
    for index in 1..=nh {
        let probability = (index as f64 - 0.375) / (n as f64 + 0.25);
        m.push(normal_quantile(probability));
    }
    let sum_m2 = 2.0 * m.iter().map(|value| value * value).sum::<f64>();
    let root_sum_m2 = sum_m2.sqrt();
    let rsn = 1.0 / (n as f64).sqrt();
    let a1 = polyval(
        &[-2.706056, 4.434685, -2.07119, -0.147981, 0.221157, 0.0],
        rsn,
    ) - m[0] / root_sum_m2;
    let mut ah = Vec::with_capacity(nh);
    if n > 5 {
        let a2 = polyval(
            &[-3.582633, 5.682633, -1.752461, -0.293762, 0.042981, 0.0],
            rsn,
        ) - m[1] / root_sum_m2;
        let factor = ((sum_m2 - 2.0 * m[0] * m[0] - 2.0 * m[1] * m[1])
            / (1.0 - 2.0 * a1 * a1 - 2.0 * a2 * a2))
            .sqrt();
        ah.push(a1);
        ah.push(a2);
        for value in m.iter().skip(2) {
            ah.push(-value / factor);
        }
    } else {
        let factor = ((sum_m2 - 2.0 * m[0] * m[0]) / (1.0 - 2.0 * a1 * a1)).sqrt();
        ah.push(a1);
        for value in m.iter().skip(1) {
            ah.push(-value / factor);
        }
    }
    for (index, value) in ah.iter().enumerate() {
        weights[index] = -value;
        weights[n - 1 - index] = *value;
    }
    weights
}

/// Shapiro-Francia 正态性检验 App。
pub struct ShapiroFranciaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数值列。
    pub column: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl ShapiroFranciaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            alpha: 0.05,
        }
    }
}

impl Default for ShapiroFranciaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ShapiroFranciaApp {
    fn id(&self) -> &str {
        "builtin.shapiro-francia"
    }

    fn name(&self) -> &str {
        "Shapiro-Francia"
    }

    fn description(&self) -> &str {
        "Shapiro-Francia 正态性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let values = table
            .f64(&self.column)
            .ok_or_else(|| format!("column not found: {}", self.column))?;
        let mut values = values
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        if n < 5 || n > 5000 {
            return Err("Shapiro-Francia requires 5 to 5000 values".into());
        }
        let range = values[n - 1] - values[0];
        if range <= f64::EPSILON {
            return Err("Shapiro-Francia is undefined for constant data".into());
        }
        let scaled = values.iter().map(|value| value / range).collect::<Vec<_>>();
        let mean = scaled.iter().sum::<f64>() / n as f64;
        let centered = scaled.iter().map(|value| value - mean).collect::<Vec<_>>();
        let weights = (1..=n)
            .map(|index| {
                let probability = (index as f64 - 0.375) / (n as f64 + 0.25);
                normal_quantile(probability)
            })
            .collect::<Vec<_>>();
        let sum_a2 = weights.iter().map(|value| value * value).sum::<f64>();
        let sum_x2 = centered.iter().map(|value| value * value).sum::<f64>();
        let cross = weights
            .iter()
            .zip(centered.iter())
            .map(|(a, x)| a * x)
            .sum::<f64>();
        if sum_x2 <= f64::EPSILON {
            return Err("Shapiro-Francia is undefined for zero variance".into());
        }
        let product = (sum_a2 * sum_x2).sqrt();
        let w1 = (((product - cross) * (product + cross)) / (sum_a2 * sum_x2)).max(0.0);
        let w = (1.0 - w1).clamp(0.0, 1.0);
        let p_value = if w1 <= 0.0 {
            1.0
        } else {
            let u = (n as f64).ln();
            let v = u.ln();
            let mu = -1.2725 + 1.0521 * (v - u);
            let sigma = 1.0308 - 0.26758 * (v + 2.0 / u);
            let z = (w1.ln() - mu) / sigma;
            1.0 - normal_cdf(z)
        };
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nW' = {w:.6}\np = {p_value:.6}\nalpha = {:.2}\nsignificant = {}",
                self.alpha,
                p_value < self.alpha
            ),
        );
        Ok(())
    }
}

/// Scheffé 事后多重比较 App。
pub struct ScheffeTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 分组列。
    pub group: String,
    /// 数值列。
    pub value: String,
    /// 显著性水平。
    pub alpha: f64,
}

impl ScheffeTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            group: "Group".into(),
            value: "Y".into(),
            alpha: 0.05,
        }
    }
}

impl Default for ScheffeTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ScheffeTestApp {
    fn id(&self) -> &str {
        "builtin.scheffe-test"
    }

    fn name(&self) -> &str {
        "Scheffé Post-hoc"
    }

    fn description(&self) -> &str {
        "Scheffé 事后多重比较"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .column(&self.group)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("text/category column not found: {}", self.group))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut labels = Vec::new();
        let mut observations = Vec::new();
        for (label, value) in groups
            .iter()
            .zip(values.iter())
            .take(groups.len().min(values.len()))
        {
            if label.is_empty() || !value.is_finite() {
                continue;
            }
            if !labels.contains(label) {
                labels.push(label.clone());
            }
            observations.push((label.clone(), *value));
        }
        labels.sort();
        if labels.len() < 2 {
            return Err("Scheffé test requires at least two groups".into());
        }
        let mut grouped = vec![Vec::new(); labels.len()];
        for (label, value) in observations {
            if let Some(index) = labels.iter().position(|candidate| candidate == &label) {
                grouped[index].push(value);
            }
        }
        let n = grouped.iter().map(Vec::len).sum::<usize>();
        let k = labels.len();
        if n <= k {
            return Err("Scheffé test requires residual degrees of freedom".into());
        }
        let means = grouped
            .iter()
            .map(|values| values.iter().sum::<f64>() / values.len() as f64)
            .collect::<Vec<_>>();
        let sse = grouped
            .iter()
            .zip(means.iter())
            .map(|(values, mean)| {
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        let mse = sse / (n - k) as f64;
        if mse <= f64::EPSILON {
            return Err("Scheffé test is undefined with zero within-group variance".into());
        }
        let df1 = (k - 1) as f64;
        let df2 = (n - k) as f64;
        let mut text = format!("n = {n}\ngroups = {k}\nMSE = {mse:.6}\n");
        for left in 0..k {
            for right in left + 1..k {
                let difference = means[left] - means[right];
                let denominator = mse
                    * (1.0 / grouped[left].len() as f64 + 1.0 / grouped[right].len() as f64)
                    * (k - 1) as f64;
                let f_statistic = difference * difference / denominator;
                let x = df1 * f_statistic / (df1 * f_statistic + df2);
                let p_value = 1.0 - regularized_beta(x, df1 / 2.0, df2 / 2.0);
                text.push_str(&format!(
                    "{} vs {}: F = {f_statistic:.6}, p = {p_value:.6}, significant = {}\n",
                    labels[left],
                    labels[right],
                    p_value < self.alpha
                ));
            }
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

fn regularized_gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x < a + 1.0 {
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut delta = sum;
        for _ in 0..200 {
            ap += 1.0;
            delta *= x / ap;
            sum += delta;
            if delta.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        let p = sum * (-x + a * x.ln() - ln_gamma(a)).exp();
        (1.0 - p).clamp(0.0, 1.0)
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-30;
        let mut d = 1.0 / b;
        let mut h = d;
        for index in 1..200 {
            let an = -(index as f64) * (index as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < 1e-30 {
                d = 1e-30;
            }
            c = b + an / c;
            if c.abs() < 1e-30 {
                c = 1e-30;
            }
            d = 1.0 / d;
            let factor = d * c;
            h *= factor;
            if (factor - 1.0).abs() < 1e-15 {
                break;
            }
        }
        ((-x + a * x.ln() - ln_gamma(a)).exp() * h).clamp(0.0, 1.0)
    }
}

fn ln_gamma(x: f64) -> f64 {
    let coefficients = [
        76.18009172947146,
        -86.50532032941677,
        24.01409824083091,
        -1.231739572450155,
        0.1208650973866179e-2,
        -0.5395239384953e-5,
    ];
    let mut y = x;
    let mut temp = x + 5.5;
    temp -= (x + 0.5) * temp.ln();
    let mut series = 1.000000000190015;
    for coefficient in coefficients {
        y += 1.0;
        series += coefficient / y;
    }
    -temp + (2.5066282746310005 * series / x).ln()
}

/// 单样本 t 检验 App。
pub struct OneSampleTTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 假设均值。
    pub mu: f64,
}

impl OneSampleTTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            mu: 0.0,
        }
    }
}

impl Default for OneSampleTTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for OneSampleTTestApp {
    fn id(&self) -> &str {
        "builtin.one-sample-t"
    }

    fn name(&self) -> &str {
        "One-Sample t-Test"
    }

    fn description(&self) -> &str {
        "单样本 t 检验"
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
            return Err("t-test requires at least two values".into());
        }
        let mean = values.iter().sum::<f64>() / n as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;
        if variance <= 0.0 {
            return Err("variance is zero".into());
        }
        let t = (mean - self.mu) / (variance / n as f64).sqrt();
        let degrees = (n - 1) as f64;
        let p = regularized_beta(degrees / (degrees + t * t), degrees / 2.0, 0.5);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {n}\nmean = {mean:.6}\nmu = {:.6}\ndf = {}\nt = {t:.6}\np = {p:.6}",
                self.mu, degrees
            ),
        );
        Ok(())
    }
}

fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let beta = ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b);
    let front = (beta + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(a, b, x) / a
    } else {
        (1.0 - front * beta_fraction(b, a, 1.0 - x) / b).clamp(0.0, 1.0)
    }
}

fn beta_fraction(a: f64, b: f64, x: f64) -> f64 {
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < 1e-30 {
        d = 1e-30;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..200 {
        let m2 = 2 * m;
        let mut coefficient = m as f64 * (b - m as f64) * x / ((qam + m2 as f64) * (a + m2 as f64));
        d = 1.0 + coefficient * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + coefficient / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        h *= d * c;
        coefficient =
            -(a + m as f64) * (qab + m as f64) * x / ((a + m2 as f64) * (qap + m2 as f64));
        d = 1.0 + coefficient * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + coefficient / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        let factor = d * c;
        h *= factor;
        if (factor - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// 两样本 F 检验 App。
pub struct FTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一组列。
    pub x: String,
    /// 第二组列。
    pub y: String,
}

impl FTestApp {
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

impl Default for FTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for FTestApp {
    fn id(&self) -> &str {
        "builtin.f-test"
    }

    fn name(&self) -> &str {
        "Two-Sample F-Test"
    }

    fn description(&self) -> &str {
        "两样本方差 F 检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let x = x
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let y = y
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if x.len() < 2 || y.len() < 2 {
            return Err("F-test requires at least two values per group".into());
        }
        let variance = |values: &[f64]| {
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            values
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / (values.len() - 1) as f64
        };
        let variance_x = variance(&x);
        let variance_y = variance(&y);
        if variance_x <= 0.0 || variance_y <= 0.0 {
            return Err("variance is zero".into());
        }
        let statistic = variance_x / variance_y;
        let df1 = (x.len() - 1) as f64;
        let df2 = (y.len() - 1) as f64;
        let cdf = regularized_beta(
            df1 * statistic / (df1 * statistic + df2),
            df1 / 2.0,
            df2 / 2.0,
        );
        let p_value = 2.0 * cdf.min(1.0 - cdf);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n1 = {}\nn2 = {}\nF = {statistic:.6}\ndf1 = {}\ndf2 = {}\np = {p_value:.6}",
                x.len(),
                y.len(),
                df1,
                df2
            ),
        );
        Ok(())
    }
}

/// 双因素方差分析 App。
pub struct TwoWayAnovaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 因素 A 列。
    pub factor_a: String,
    /// 因素 B 列。
    pub factor_b: String,
    /// 响应值列。
    pub value: String,
}

impl TwoWayAnovaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            factor_a: "A".into(),
            factor_b: "B".into(),
            value: "Y".into(),
        }
    }
}

impl Default for TwoWayAnovaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for TwoWayAnovaApp {
    fn id(&self) -> &str {
        "builtin.two-way-anova"
    }

    fn name(&self) -> &str {
        "Two-Way ANOVA"
    }

    fn description(&self) -> &str {
        "双因素方差分析（平衡重复设计）"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let a_values = table
            .column(&self.factor_a)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("factor A column not found: {}", self.factor_a))?;
        let b_values = table
            .column(&self.factor_b)
            .and_then(|column| column.values.as_strings())
            .ok_or_else(|| format!("factor B column not found: {}", self.factor_b))?;
        let values = table
            .f64(&self.value)
            .ok_or_else(|| format!("column not found: {}", self.value))?;
        let mut cells: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
        for index in 0..values.len() {
            let Some(value) = values.get(index).copied().filter(|value| value.is_finite()) else {
                continue;
            };
            let (Some(a), Some(b)) = (a_values.get(index), b_values.get(index)) else {
                continue;
            };
            cells.entry((a.clone(), b.clone())).or_default().push(value);
        }
        let a_levels = cells
            .keys()
            .map(|(a, _)| a.clone())
            .collect::<BTreeSet<_>>();
        let b_levels = cells
            .keys()
            .map(|(_, b)| b.clone())
            .collect::<BTreeSet<_>>();
        if a_levels.len() < 2 || b_levels.len() < 2 {
            return Err("two-way ANOVA requires at least two levels per factor".into());
        }
        let replication = cells.values().next().map(Vec::len).unwrap_or(0);
        if cells.len() != a_levels.len() * b_levels.len()
            || cells.values().any(|values| values.len() != replication)
        {
            return Err("two-way ANOVA requires a balanced design".into());
        }
        if replication < 2 {
            return Err("two-way ANOVA requires replication".into());
        }
        let mut cell_mean = BTreeMap::new();
        let mut a_sum = BTreeMap::new();
        let mut b_sum = BTreeMap::new();
        let mut grand_sum = 0.0_f64;
        for ((a, b), values) in &cells {
            let sum = values.iter().sum::<f64>();
            cell_mean.insert((a.clone(), b.clone()), sum / values.len() as f64);
            *a_sum.entry(a.clone()).or_insert(0.0) += sum;
            *b_sum.entry(b.clone()).or_insert(0.0) += sum;
            grand_sum += sum;
        }
        let total = cells.values().map(Vec::len).sum::<usize>() as f64;
        let grand = grand_sum / total;
        let a_count = a_levels.len() as f64;
        let b_count = b_levels.len() as f64;
        let m = replication as f64;
        let a_mean = a_sum
            .into_iter()
            .map(|(a, sum)| (a, sum / (b_count * m)))
            .collect::<BTreeMap<_, _>>();
        let b_mean = b_sum
            .into_iter()
            .map(|(b, sum)| (b, sum / (a_count * m)))
            .collect::<BTreeMap<_, _>>();
        let ss_a = b_count
            * m
            * a_mean
                .values()
                .map(|mean| (mean - grand).powi(2))
                .sum::<f64>();
        let ss_b = a_count
            * m
            * b_mean
                .values()
                .map(|mean| (mean - grand).powi(2))
                .sum::<f64>();
        let ss_ab = m * cells
            .iter()
            .map(|((a, b), _)| {
                let cell = cell_mean[&(a.clone(), b.clone())];
                (cell - a_mean[a] - b_mean[b] + grand).powi(2)
            })
            .sum::<f64>();
        let ss_error = cells
            .iter()
            .map(|((a, b), values)| {
                let mean = cell_mean[&(a.clone(), b.clone())];
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        let df_a = a_count - 1.0;
        let df_b = b_count - 1.0;
        let df_ab = df_a * df_b;
        let df_error = a_count * b_count * (m - 1.0);
        let ms_error = ss_error / df_error;
        if ms_error <= 0.0 {
            return Err("error mean square is zero".into());
        }
        let f_a = (ss_a / df_a) / ms_error;
        let f_b = (ss_b / df_b) / ms_error;
        let f_ab = (ss_ab / df_ab) / ms_error;
        let p_a = f_survival(f_a, df_a, df_error);
        let p_b = f_survival(f_b, df_b, df_error);
        let p_ab = f_survival(f_ab, df_ab, df_error);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total:.0}\nF_A = {f_a:.6}\np_A = {p_a:.6}\nF_B = {f_b:.6}\np_B = {p_b:.6}\nF_AB = {f_ab:.6}\np_AB = {p_ab:.6}"
            ),
        );
        Ok(())
    }
}

fn f_survival(statistic: f64, df1: f64, df2: f64) -> f64 {
    let cdf = regularized_beta(
        df1 * statistic / (df1 * statistic + df2),
        df1 / 2.0,
        df2 / 2.0,
    );
    (1.0 - cdf).clamp(0.0, 1.0)
}

/// Levene 方差齐性检验 App。
pub struct LeveneTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl LeveneTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for LeveneTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LeveneTestApp {
    fn id(&self) -> &str {
        "builtin.levene"
    }

    fn name(&self) -> &str {
        "Levene Test"
    }

    fn description(&self) -> &str {
        "Levene 方差齐性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .collect::<Vec<_>>();
        if groups.len() < 2 {
            return Err("Levene test requires at least two groups".into());
        }
        let deviations = groups
            .iter()
            .map(|values| {
                let clean = values
                    .iter()
                    .copied()
                    .filter(|value| value.is_finite())
                    .collect::<Vec<_>>();
                if clean.is_empty() {
                    return Vec::new();
                }
                let mean = clean.iter().sum::<f64>() / clean.len() as f64;
                clean.iter().map(|value| (value - mean).abs()).collect()
            })
            .collect::<Vec<_>>();
        if deviations.iter().any(Vec::is_empty) {
            return Err("Levene test requires non-empty groups".into());
        }
        let total = deviations.iter().map(Vec::len).sum::<usize>();
        let groups_count = deviations.len();
        if total <= groups_count {
            return Err("Levene test requires more observations than groups".into());
        }
        let grand = deviations.iter().flatten().sum::<f64>() / total as f64;
        let ss_between = deviations
            .iter()
            .map(|values| {
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                values.len() as f64 * (mean - grand).powi(2)
            })
            .sum::<f64>();
        let ss_within = deviations
            .iter()
            .map(|values| {
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        let df_between = (groups_count - 1) as f64;
        let df_within = (total - groups_count) as f64;
        let ms_within = ss_within / df_within;
        if ms_within <= 0.0 {
            return Err("Levene test within-group variance is zero".into());
        }
        let statistic = (ss_between / df_between) / ms_within;
        let p_value = f_survival(statistic, df_between, df_within);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total}\ngroups = {groups_count}\nF = {statistic:.6}\ndf1 = {df_between:.0}\ndf2 = {df_within:.0}\np = {p_value:.6}"
            ),
        );
        Ok(())
    }
}

/// Bartlett 方差齐性检验 App。
pub struct BartlettTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
}

impl BartlettTestApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
        }
    }
}

impl Default for BartlettTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for BartlettTestApp {
    fn id(&self) -> &str {
        "builtin.bartlett"
    }

    fn name(&self) -> &str {
        "Bartlett Test"
    }

    fn description(&self) -> &str {
        "Bartlett 方差齐性检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let groups = table
            .columns
            .iter()
            .filter(|column| column.role == ColumnRole::Y && !column.values.is_empty())
            .filter_map(|column| column.values.as_f64().map(|values| values.to_vec()))
            .map(|values| {
                values
                    .into_iter()
                    .filter(|value| value.is_finite())
                    .collect::<Vec<_>>()
            })
            .filter(|values| !values.is_empty())
            .collect::<Vec<_>>();
        if groups.len() < 2 {
            return Err("Bartlett test requires at least two groups".into());
        }
        if groups.iter().any(|values| values.len() < 2) {
            return Err("Bartlett test requires at least two values per group".into());
        }
        let variances = groups
            .iter()
            .map(|values| {
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>()
                    / (values.len() - 1) as f64
            })
            .collect::<Vec<_>>();
        if variances.iter().any(|variance| *variance <= 0.0) {
            return Err("Bartlett test requires positive variances".into());
        }
        let total = groups.iter().map(Vec::len).sum::<usize>();
        let k = groups.len();
        let df_between = (k - 1) as f64;
        let df_within = (total - k) as f64;
        let pooled = groups
            .iter()
            .zip(&variances)
            .map(|(values, variance)| (values.len() - 1) as f64 * variance)
            .sum::<f64>()
            / df_within;
        let statistic = df_within * pooled.ln()
            - groups
                .iter()
                .zip(&variances)
                .map(|(values, variance)| (values.len() - 1) as f64 * variance.ln())
                .sum::<f64>();
        let correction = 1.0
            + (1.0 / (3.0 * df_between))
                * (groups
                    .iter()
                    .map(|values| 1.0 / (values.len() - 1) as f64)
                    .sum::<f64>()
                    - 1.0 / df_within);
        let bartlett = statistic / correction;
        let p_value = regularized_gamma_q(df_between / 2.0, bartlett / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {total}\ngroups = {k}\nB = {bartlett:.6}\ndf = {df_between:.0}\np = {p_value:.6}"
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
    /// 显示的峰值数量。
    pub peaks: usize,
}

impl FftApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            peaks: 5,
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
        for (index, magnitude) in peaks.into_iter().take(self.peaks.max(1)) {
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

/// 自相关分析 App。
pub struct AutocorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 最大滞后。
    pub max_lag: usize,
}

impl AutocorrelationApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            max_lag: 10,
        }
    }
}

impl Default for AutocorrelationApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for AutocorrelationApp {
    fn id(&self) -> &str {
        "builtin.autocorrelation"
    }

    fn name(&self) -> &str {
        "Autocorrelation"
    }

    fn description(&self) -> &str {
        "自相关分析"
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
        let denominator = finite
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f64>();
        if denominator <= f64::EPSILON {
            return Err("zero variance".into());
        }
        let max_lag = self.max_lag.min(finite.len().saturating_sub(1));
        let mut text = format!("n = {}\nmax_lag = {}\n", finite.len(), max_lag);
        for lag in 1..=max_lag {
            let numerator = finite
                .iter()
                .take(finite.len() - lag)
                .enumerate()
                .map(|(index, value)| (value - mean) * (finite[index + lag] - mean))
                .sum::<f64>();
            text.push_str(&format!("lag {lag}: {:.6}\n", numerator / denominator));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// 互相关分析 App。
pub struct CrossCorrelationApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
    /// 最大滞后。
    pub max_lag: usize,
}

impl CrossCorrelationApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            x: "X".into(),
            y: "Y".into(),
            max_lag: 10,
        }
    }
}

impl Default for CrossCorrelationApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CrossCorrelationApp {
    fn id(&self) -> &str {
        "builtin.cross-correlation"
    }

    fn name(&self) -> &str {
        "Cross Correlation"
    }

    fn description(&self) -> &str {
        "互相关分析"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let pairs = x
            .iter()
            .zip(y.iter())
            .filter(|(left, right)| left.is_finite() && right.is_finite())
            .map(|(left, right)| (*left, *right))
            .collect::<Vec<_>>();
        if pairs.len() < 2 {
            return Err("cross correlation requires at least two finite pairs".into());
        }
        let mean_x = pairs.iter().map(|pair| pair.0).sum::<f64>() / pairs.len() as f64;
        let mean_y = pairs.iter().map(|pair| pair.1).sum::<f64>() / pairs.len() as f64;
        let sum_x = pairs
            .iter()
            .map(|pair| (pair.0 - mean_x).powi(2))
            .sum::<f64>();
        let sum_y = pairs
            .iter()
            .map(|pair| (pair.1 - mean_y).powi(2))
            .sum::<f64>();
        let denominator = (sum_x * sum_y).sqrt();
        if denominator <= f64::EPSILON {
            return Err("zero variance".into());
        }
        let max_lag = self.max_lag.min(pairs.len().saturating_sub(1));
        let mut text = format!("n = {}\nmax_lag = {}\n", pairs.len(), max_lag);
        for lag in 0..=max_lag {
            let numerator = (0..pairs.len() - lag)
                .map(|index| (pairs[index].0 - mean_x) * (pairs[index + lag].1 - mean_y))
                .sum::<f64>();
            text.push_str(&format!("lag {lag}: {:.6}\n", numerator / denominator));
        }
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

/// Ljung-Box 自相关检验 App。
pub struct LjungBoxApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 最大滞后。
    pub max_lag: usize,
}

impl LjungBoxApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            max_lag: 10,
        }
    }
}

impl Default for LjungBoxApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LjungBoxApp {
    fn id(&self) -> &str {
        "builtin.ljung-box"
    }

    fn name(&self) -> &str {
        "Ljung-Box"
    }

    fn description(&self) -> &str {
        "Ljung-Box 自相关检验"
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
        if values.len() < 3 {
            return Err("Ljung-Box requires at least three values".into());
        }
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let denominator = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>();
        if denominator <= f64::EPSILON {
            return Err("zero variance".into());
        }
        let max_lag = self.max_lag.min(values.len() - 1);
        let mut sum = 0.0_f64;
        for lag in 1..=max_lag {
            let numerator = (0..values.len() - lag)
                .map(|index| (values[index] - mean) * (values[index + lag] - mean))
                .sum::<f64>();
            let correlation = numerator / denominator;
            sum += correlation * correlation / (values.len() - lag) as f64;
        }
        let statistic = values.len() as f64 * (values.len() as f64 + 2.0) * sum;
        let p_value = regularized_gamma_q(max_lag as f64 / 2.0, statistic / 2.0);
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmax_lag = {max_lag}\nQ = {statistic:.6}\np = {p_value:.6}",
                values.len()
            ),
        );
        Ok(())
    }
}

/// Mann-Kendall 趋势检验 App。
pub struct MannKendallApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl MannKendallApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for MannKendallApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for MannKendallApp {
    fn id(&self) -> &str {
        "builtin.mann-kendall"
    }

    fn name(&self) -> &str {
        "Mann-Kendall"
    }

    fn description(&self) -> &str {
        "Mann-Kendall 趋势检验"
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
            return Err("Mann-Kendall requires at least two values".into());
        }
        let mut statistic = 0_i64;
        for left in 0..n {
            for right in left + 1..n {
                let difference = values[right] - values[left];
                if difference > 0.0 {
                    statistic += 1;
                } else if difference < 0.0 {
                    statistic -= 1;
                }
            }
        }
        let mut sorted = values;
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut variance = (n * (n - 1) * (2 * n + 5)) as f64 / 18.0;
        let mut index = 0;
        while index < sorted.len() {
            let mut end = index + 1;
            while end < sorted.len() && sorted[end] == sorted[index] {
                end += 1;
            }
            let count = (end - index) as f64;
            variance -= count * (count - 1.0) * (2.0 * count + 5.0) / 18.0;
            index = end;
        }
        if variance <= 0.0 {
            return Err("Mann-Kendall variance is zero".into());
        }
        let z = if statistic > 0 {
            (statistic as f64 - 1.0) / variance.sqrt()
        } else if statistic < 0 {
            (statistic as f64 + 1.0) / variance.sqrt()
        } else {
            0.0
        };
        let p_value = 2.0 * (1.0 - normal_cdf(z.abs()));
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {n}\nS = {statistic}\nz = {z:.6}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// 两样本 Kolmogorov-Smirnov 检验 App。
pub struct KsTestApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 第一组列。
    pub x: String,
    /// 第二组列。
    pub y: String,
}

impl KsTestApp {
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

impl Default for KsTestApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for KsTestApp {
    fn id(&self) -> &str {
        "builtin.ks-test"
    }

    fn name(&self) -> &str {
        "Two-Sample K-S"
    }

    fn description(&self) -> &str {
        "两样本 Kolmogorov-Smirnov 检验"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let mut x = x
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let mut y = y
            .iter()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if x.len() < 2 || y.len() < 2 {
            return Err("K-S test requires at least two values per sample".into());
        }
        x.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        y.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n1 = x.len();
        let n2 = y.len();
        let mut i = 0;
        let mut j = 0;
        let mut distance = 0.0_f64;
        while i < n1 || j < n2 {
            let next = if i < n1 && (j >= n2 || x[i] < y[j]) {
                x[i]
            } else {
                y[j]
            };
            while i < n1 && x[i] <= next {
                i += 1;
            }
            while j < n2 && y[j] <= next {
                j += 1;
            }
            distance = distance.max((i as f64 / n1 as f64 - j as f64 / n2 as f64).abs());
        }
        let effective = (n1 * n2) as f64 / (n1 + n2) as f64;
        let lambda = (effective.sqrt() + 0.12 + 0.11 / effective.sqrt()) * distance;
        let mut sum = 0.0;
        for index in 1..=100 {
            let term = (-2.0 * (index as f64).powi(2) * lambda * lambda).exp();
            if index % 2 == 1 {
                sum += term;
            } else {
                sum -= term;
            }
            if term < 1e-15 {
                break;
            }
        }
        let p_value = (2.0 * sum).clamp(0.0, 1.0);
        context.push_result(
            self.id(),
            self.name(),
            format!("n1 = {n1}\nn2 = {n2}\nD = {distance:.6}\np = {p_value:.6}"),
        );
        Ok(())
    }
}

/// 数值积分 App。
pub struct IntegrateApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl IntegrateApp {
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

impl Default for IntegrateApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for IntegrateApp {
    fn id(&self) -> &str {
        "builtin.integrate"
    }

    fn name(&self) -> &str {
        "Integrate"
    }

    fn description(&self) -> &str {
        "梯形法数值积分"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let mut points = x
            .iter()
            .zip(y.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Err("integrate requires at least two finite points".into());
        }
        points.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let area = points
            .windows(2)
            .map(|pair| (pair[1].0 - pair[0].0) * (pair[0].1 + pair[1].1) / 2.0)
            .sum::<f64>();
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\narea = {area:.6}", points.len()),
        );
        Ok(())
    }
}

/// 数值微分 App。
pub struct DerivativeApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// X 列。
    pub x: String,
    /// Y 列。
    pub y: String,
}

impl DerivativeApp {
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

impl Default for DerivativeApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for DerivativeApp {
    fn id(&self) -> &str {
        "builtin.derivative"
    }

    fn name(&self) -> &str {
        "Derivative"
    }

    fn description(&self) -> &str {
        "相邻点数值微分"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let x = table
            .f64(&self.x)
            .ok_or_else(|| format!("column not found: {}", self.x))?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let mut points = x
            .iter()
            .zip(y.iter())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .collect::<Vec<_>>();
        if points.len() < 2 {
            return Err("derivative requires at least two finite points".into());
        }
        points.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let slopes = points
            .windows(2)
            .filter(|pair| (pair[1].0 - pair[0].0).abs() > f64::EPSILON)
            .map(|pair| (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0))
            .collect::<Vec<_>>();
        if slopes.is_empty() {
            return Err("derivative requires distinct X values".into());
        }
        let min = slopes.iter().copied().fold(f64::INFINITY, f64::min);
        let max = slopes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean = slopes.iter().sum::<f64>() / slopes.len() as f64;
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nmin = {min:.6}\nmax = {max:.6}\nmean = {mean:.6}",
                slopes.len()
            ),
        );
        Ok(())
    }
}

/// 累积和 App。
pub struct CumulativeSumApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
}

impl CumulativeSumApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
        }
    }
}

impl Default for CumulativeSumApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CumulativeSumApp {
    fn id(&self) -> &str {
        "builtin.cumulative-sum"
    }

    fn name(&self) -> &str {
        "Cumulative Sum"
    }

    fn description(&self) -> &str {
        "累积和"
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
        if values.is_empty() {
            return Err("cumulative sum requires data".into());
        }
        let mut total = 0.0_f64;
        for value in &values {
            total += value;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!("n = {}\nsum = {total:.6}", values.len()),
        );
        Ok(())
    }
}

/// CUSUM 累积和控制图 App。
pub struct CusumApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 目标值。
    pub target: f64,
    /// 参考增量。
    pub k: f64,
}

impl CusumApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            target: 0.0,
            k: 0.5,
        }
    }
}

impl Default for CusumApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for CusumApp {
    fn id(&self) -> &str {
        "builtin.cusum"
    }

    fn name(&self) -> &str {
        "CUSUM"
    }

    fn description(&self) -> &str {
        "CUSUM 累积和控制图"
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
        if values.is_empty() {
            return Err("CUSUM requires data".into());
        }
        let mut positive = 0.0_f64;
        let mut negative = 0.0_f64;
        let mut max_positive = 0.0_f64;
        let mut max_negative = 0.0_f64;
        for value in values.iter().copied() {
            positive = (positive + value - self.target - self.k).max(0.0);
            negative = (negative + value - self.target + self.k).min(0.0);
            max_positive = max_positive.max(positive);
            max_negative = max_negative.min(negative);
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\ntarget = {:.6}\nk = {:.6}\ncusum_pos = {max_positive:.6}\ncusum_neg = {max_negative:.6}",
                values.len(),
                self.target,
                self.k
            ),
        );
        Ok(())
    }
}

/// EWMA 指数加权移动平均 App。
pub struct EwmaApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 数据列。
    pub column: String,
    /// 平滑系数。
    pub lambda: f64,
}

impl EwmaApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            column: "Y".into(),
            lambda: 0.2,
        }
    }
}

impl Default for EwmaApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for EwmaApp {
    fn id(&self) -> &str {
        "builtin.ewma"
    }

    fn name(&self) -> &str {
        "EWMA"
    }

    fn description(&self) -> &str {
        "指数加权移动平均"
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
        if values.is_empty() {
            return Err("EWMA requires data".into());
        }
        let lambda = self.lambda.clamp(0.0, 1.0);
        let mut current = values[0];
        for value in values.iter().copied().skip(1) {
            current = lambda * value + (1.0 - lambda) * current;
        }
        context.push_result(
            self.id(),
            self.name(),
            format!(
                "n = {}\nlambda = {lambda:.4}\nfinal = {current:.6}",
                values.len()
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

/// 多元线性回归 App。
pub struct MultipleRegressionApp {
    /// 工作簿名称。
    pub workbook: String,
    /// 工作表名称。
    pub worksheet: String,
    /// 因变量列；其余数值列作为自变量。
    pub y: String,
}

impl MultipleRegressionApp {
    /// 创建 App。
    pub fn new() -> Self {
        Self {
            workbook: String::new(),
            worksheet: String::new(),
            y: "Y".into(),
        }
    }
}

impl Default for MultipleRegressionApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for MultipleRegressionApp {
    fn id(&self) -> &str {
        "builtin.multiple-regression"
    }

    fn name(&self) -> &str {
        "Multiple Regression"
    }

    fn description(&self) -> &str {
        "多元线性最小二乘回归"
    }

    fn run(&mut self, context: &mut AppContext) -> Result<(), String> {
        let table = find_table(&context.project, &self.workbook, &self.worksheet)?;
        let y = table
            .f64(&self.y)
            .ok_or_else(|| format!("column not found: {}", self.y))?;
        let predictors = table
            .columns
            .iter()
            .filter(|column| column.name != self.y)
            .filter_map(|column| {
                column
                    .values
                    .as_f64()
                    .map(|values| (column.name.clone(), values.to_vec()))
            })
            .collect::<Vec<_>>();
        if predictors.is_empty() {
            return Err("multiple regression requires at least one predictor".into());
        }
        let mut rows = Vec::new();
        for index in 0..y.len() {
            if !y[index].is_finite() {
                continue;
            }
            let mut xs = Vec::with_capacity(predictors.len());
            let mut valid = true;
            for (_, values) in &predictors {
                match values.get(index) {
                    Some(value) if value.is_finite() => xs.push(*value),
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if valid {
                rows.push((xs, y[index]));
            }
        }
        let p = predictors.len() + 1;
        if rows.len() < p {
            return Err("multiple regression requires more rows than predictors".into());
        }
        let mut ata = vec![vec![0.0_f64; p]; p];
        let mut aty = vec![0.0_f64; p];
        for (xs, value) in &rows {
            let mut row = Vec::with_capacity(p);
            row.push(1.0);
            row.extend_from_slice(xs);
            for left in 0..p {
                aty[left] += row[left] * value;
                for right in 0..p {
                    ata[left][right] += row[left] * row[right];
                }
            }
        }
        let coefficients =
            solve_linear(&mut ata, &mut aty).ok_or_else(|| "singular design matrix".to_string())?;
        let mean = rows.iter().map(|row| row.1).sum::<f64>() / rows.len() as f64;
        let total = rows.iter().map(|row| (row.1 - mean).powi(2)).sum::<f64>();
        let residual = rows
            .iter()
            .map(|(xs, value)| {
                let predicted = coefficients[0]
                    + xs.iter()
                        .zip(coefficients.iter().skip(1))
                        .map(|(x, coefficient)| x * coefficient)
                        .sum::<f64>();
                (value - predicted).powi(2)
            })
            .sum::<f64>();
        let r_squared = if total > 0.0 {
            1.0 - residual / total
        } else {
            1.0
        };
        let mut text = format!("n = {}\nintercept = {:.6}\n", rows.len(), coefficients[0]);
        for ((name, _), coefficient) in predictors.iter().zip(coefficients.iter().skip(1)) {
            text.push_str(&format!("{name} = {coefficient:.6}\n"));
        }
        text.push_str(&format!("R² = {r_squared:.6}"));
        context.push_result(self.id(), self.name(), text);
        Ok(())
    }
}

fn solve_linear(matrix: &mut [Vec<f64>], rhs: &mut [f64]) -> Option<Vec<f64>> {
    let n = matrix.len();
    for column in 0..n {
        let pivot = (column..n).max_by(|left, right| {
            matrix[*left][column]
                .abs()
                .partial_cmp(&matrix[*right][column].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if matrix[pivot][column].abs() <= f64::EPSILON {
            return None;
        }
        matrix.swap(column, pivot);
        rhs.swap(column, pivot);
        let pivot_value = matrix[column][column];
        for row in column + 1..n {
            let factor = matrix[row][column] / pivot_value;
            matrix[row][column] = 0.0;
            for target in column + 1..n {
                matrix[row][target] -= factor * matrix[column][target];
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    let mut solution = vec![0.0_f64; n];
    for row in (0..n).rev() {
        let mut value = rhs[row];
        for column in row + 1..n {
            value -= matrix[row][column] * solution[column];
        }
        solution[row] = value / matrix[row][row];
    }
    Some(solution)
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
    fn multiple_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X1", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::Y)
            .add_f64("X2", vec![2.0, 1.0, 4.0, 3.0], ColumnRole::Y)
            .add_f64("Y", vec![9.0, 8.0, 19.0, 18.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry
            .run("builtin.multiple-regression", &mut context)
            .unwrap();
        let text = &context.results[0].text;
        assert!(text.contains("intercept = 1.000000"));
        assert!(text.contains("R² = 1.000000"));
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
    fn correlation_matrix_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.correlation-matrix", &mut context)
            .unwrap();
        assert!(context.results[0].text.contains("correlation matrix"));
    }

    #[test]
    fn covariance_matrix_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.covariance-matrix", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("covariance matrix"));
    }

    #[test]
    fn pca_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 4.0, 6.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.pca", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("PC1"));
        assert!(context.results[0].text.contains("variance = 1.000000"));
        assert!(context.results[0].text.contains("X=0.447214"));
        assert!(context.results[0].text.contains("Y=0.894427"));
    }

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
        let mut context = AppContext::new(project);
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
        let mut context = AppContext::new(project);
        registry.run("builtin.mood-median", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 6.000000"));
        assert!(context.results[0].text.contains("df = 1"));
    }

    #[test]
    fn kuiper_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.kuiper", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("V ="));
        assert!(context.results[0].text.contains("p ="));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.cochran-armitage", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = Y"));
        assert!(context.results[0].text.contains("z = 1.732051"));
    }

    #[test]
    fn binomial_test_app_runs() {
        let mut outcomes = vec!["X".to_string(); 5];
        outcomes.extend(vec!["Y".to_string(); 5]);
        let table = DataTable::new("Data").add_text("Outcome", outcomes, ColumnRole::Label);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.binomial-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("successes = 5"));
        assert!(context.results[0].text.contains("p = 1.000000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.sign-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = 10"));
        assert!(context.results[0].text.contains("p = 0.001953"));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.point-biserial", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("r = 0.878310"));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.dagostino-pearson", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Z_skew ="));
        assert!(context.results[0].text.contains("K2 ="));
        assert!(context.results[0].text.contains("p ="));
    }

    #[test]
    fn kaplan_meier_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Time", vec![1.0, 2.0, 3.0, 4.0], ColumnRole::X)
            .add_f64("Event", vec![1.0, 1.0, 0.0, 1.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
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
        let mut context = AppContext::new(project);
        registry.run("builtin.log-rank", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 5.051661"));
        assert!(context.results[0].text.contains("p ="));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.cohens-d", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("d = 3.000000"));
        assert!(context.results[0].text.contains("g = 2.400000"));
    }

    #[test]
    fn vif_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.vif", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("X: VIF = 28.000000"));
        assert!(context.results[0].text.contains("Y: VIF = 28.000000"));
    }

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
        let mut context = AppContext::new(project);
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

    #[test]
    fn poisson_regression_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 0.0, 1.0, 1.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 2.0, 2.0, 2.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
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

    #[test]
    fn goodman_kruskal_gamma_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry
            .run("builtin.goodman-kruskal-gamma", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("concordant = 3"));
        assert!(context.results[0].text.contains("discordant = 0"));
        assert!(context.results[0].text.contains("gamma = 1.000000"));
    }

    #[test]
    fn somers_d_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.somers-d", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("concordant = 3"));
        assert!(context.results[0].text.contains("d_yx = 1.000000"));
        assert!(context.results[0].text.contains("d_xy = 1.000000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.yules-q", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("a = 2"));
        assert!(context.results[0].text.contains("d = 2"));
        assert!(context.results[0].text.contains("Q = 1.000000"));
        assert!(context.results[0].text.contains("phi = 1.000000"));
    }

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
        let mut context = AppContext::new(project);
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

    #[test]
    fn grubbs_test_app_runs() {
        let table =
            DataTable::new("Data").add_f64("Y", vec![1.0, 2.0, 3.0, 4.0, 100.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.grubbs-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("n = 5"));
        assert!(context.results[0].text.contains("outlier_index = 4"));
        assert!(context.results[0].text.contains("significant = true"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.dunn-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("A: n = 2, mean_rank = 1.500000"));
        assert!(text.contains("A vs B"));
        assert!(text.contains("A vs C"));
        assert!(text.contains("B vs C"));
        assert!(text.contains("significant ="));
    }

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
        let mut context = AppContext::new(project);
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
        let mut context = AppContext::new(project);
        registry.run("builtin.shapiro-wilk", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("n = 11"));
        assert!(text.contains("W = 0.7888"), "{text}");
        assert!(text.contains("p = 0.0067"), "{text}");
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.shapiro-wilk", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("n = 25"));
        assert!(text.contains("W = 0.8814"), "{text}");
        assert!(text.contains("p = 0.0074"), "{text}");
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.shapiro-francia", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("n = 11"));
        assert!(text.contains("W' = 0.771382"), "{text}");
        assert!(text.contains("p = 0.007348"), "{text}");
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.scheffe-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        let text = &context.results[0].text;
        assert!(text.contains("MSE = 0.500000"));
        assert!(text.contains("A vs B: F = 4.000000"), "{text}");
        assert!(text.contains("A vs C: F = 16.000000"), "{text}");
        assert!(text.contains("p = 0.142"), "{text}");
        assert!(text.contains("p = 0.025"), "{text}");
    }

    #[test]
    fn spearman_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.spearman", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("rho ="));
    }

    #[test]
    fn kendall_tau_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.kendall-tau", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("tau_b ="));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.partial-correlation", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("r_xy.z ="));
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
    fn jarque_bera_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.jarque-bera", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("JB ="));
    }

    #[test]
    fn anderson_darling_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.anderson-darling", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("A2 ="));
        assert!(context.results[0].text.contains("p ="));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.pettitt", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("change_index = 4"));
        assert!(context.results[0].text.contains("K = 16"));
    }

    #[test]
    fn durbin_watson_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.durbin-watson", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("DW ="));
    }

    #[test]
    fn runs_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.runs-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("runs ="));
    }

    #[test]
    fn z_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.z-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("z ="));
    }

    #[test]
    fn confidence_interval_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.confidence-interval", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("lower ="));
    }

    #[test]
    fn chi_square_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Observed", vec![10.0, 20.0, 30.0], ColumnRole::Y)
            .add_f64("Expected", vec![10.0, 20.0, 30.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.chi-square", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 ="));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.chi-square-independence", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 0.666667"));
        assert!(context.results[0].text.contains("V = 0.333333"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.friedman", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("chi2 = 8.000000"));
        assert!(context.results[0].text.contains("df = 2"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.kendall-w", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("W = 1.000000"));
        assert!(context.results[0].text.contains("chi2 = 8.000000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.cochran-q", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Q = 0.666667"));
        assert!(context.results[0].text.contains("df = 2"));
    }

    #[test]
    fn mcnemar_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("Before", vec![1.0, 1.0, 1.0, 0.0, 0.0, 0.0], ColumnRole::Y)
            .add_f64("After", vec![1.0, 1.0, 0.0, 0.0, 0.0, 1.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.mcnemar", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("b = 1"));
        assert!(context.results[0].text.contains("c = 1"));
        assert!(context.results[0].text.contains("chi2 = 0.500000"));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.cronbach-alpha", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("alpha = 1.000000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.fisher-exact", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("a = 3"));
        assert!(context.results[0].text.contains("p = 0.100000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.odds-ratio", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("OR = 0.666667"));
        assert!(context.results[0].text.contains("RR = 0.777778"));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.two-proportion-z", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("p1 = 0.333333"));
        assert!(context.results[0].text.contains("p2 = 0.428571"));
        assert!(context.results[0].text.contains("z = -0.890871"));
    }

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
        let mut context = AppContext::new(project);
        registry
            .run("builtin.risk-difference", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("RD = -0.095238"));
        assert!(context.results[0].text.contains("NNT = 10.5000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.roc-auc", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("positive = Y"));
        assert!(context.results[0].text.contains("AUC = 1.000000"));
        assert!(context.results[0].text.contains("AP = 1.000000"));
    }

    #[test]
    fn bland_altman_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 3.0, 4.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.bland-altman", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("mean_diff = -1.000000"));
        assert!(context.results[0].text.contains("sd_diff = 0.000000"));
    }

    #[test]
    fn lin_ccc_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.lin-ccc", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("CCC = 1.000000"));
    }

    #[test]
    fn breusch_pagan_app_runs() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0, 4.0, 5.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 4.0, 6.0, 10.0], ColumnRole::Y);
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
        );
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project);
        registry.run("builtin.breusch-pagan", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("LM ="));
        assert!(context.results[0].text.contains("p ="));
    }

    #[test]
    fn theil_sen_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.theil-sen", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("slope = 2.000000"));
        assert!(context.results[0].text.contains("intercept = 1.000000"));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.cohen-kappa", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("kappa = 1.000000"));
    }

    #[test]
    fn one_sample_t_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.one-sample-t", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("t ="));
        assert!(context.results[0].text.contains("p ="));
    }

    #[test]
    fn f_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.f-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F ="));
        assert!(context.results[0].text.contains("p ="));
    }

    #[test]
    fn integrate_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.integrate", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("area = 12.000000"));
    }

    #[test]
    fn derivative_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.derivative", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("mean = 2.000000"));
    }

    #[test]
    fn cumulative_sum_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.cumulative-sum", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("sum = 16.000000"));
    }

    #[test]
    fn cusum_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.cusum", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("cusum_pos ="));
        assert!(context.results[0].text.contains("cusum_neg ="));
    }

    #[test]
    fn ewma_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.ewma", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("final ="));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.two-way-anova", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F_A ="));
        assert!(context.results[0].text.contains("F_AB ="));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.levene", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("F ="));
        assert!(context.results[0].text.contains("p ="));
    }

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
        let mut context = AppContext::new(project);
        registry.run("builtin.bartlett", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("B ="));
        assert!(context.results[0].text.contains("p ="));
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
    fn autocorrelation_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.autocorrelation", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("lag 1:"));
    }

    #[test]
    fn cross_correlation_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry
            .run("builtin.cross-correlation", &mut context)
            .unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("lag 0:"));
    }

    #[test]
    fn ljung_box_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.ljung-box", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("Q ="));
        assert!(context.results[0].text.contains("p ="));
    }

    #[test]
    fn mann_kendall_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.mann-kendall", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("S ="));
        assert!(context.results[0].text.contains("z ="));
    }

    #[test]
    fn ks_test_app_runs() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(project());
        registry.run("builtin.ks-test", &mut context).unwrap();
        assert_eq!(context.results.len(), 1);
        assert!(context.results[0].text.contains("D ="));
        assert!(context.results[0].text.contains("p ="));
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
    fn contrast_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-contrast", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert_eq!(context.results.len(), 1);
    }

    #[test]
    fn brightness_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-brightness", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("offset ="));
    }

    #[test]
    fn gamma_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-gamma", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("gamma ="));
    }

    #[test]
    fn posterize_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-posterize", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("levels ="));
    }

    #[test]
    fn sharpen_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-sharpen", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("strength ="));
    }

    #[test]
    fn emboss_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-emboss", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("strength ="));
    }

    #[test]
    fn solarize_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-solarize", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("threshold ="));
    }

    #[test]
    fn pixelate_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-pixelate", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("block ="));
    }

    #[test]
    fn flip_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-flip", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("direction ="));
    }

    #[test]
    fn rotate_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-rotate", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("direction ="));
    }

    #[test]
    fn resize_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-resize", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("scale ="));
    }

    #[test]
    fn sepia_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-sepia", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("intensity ="));
    }

    #[test]
    fn saturation_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry
            .run("builtin.image-saturation", &mut context)
            .unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("saturation ="));
    }

    #[test]
    fn crop_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-crop", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("margin ="));
    }

    #[test]
    fn hue_app_appends_image() {
        let mut registry = AppRegistry::with_builtins();
        let mut context = AppContext::new(image_project());
        registry.run("builtin.image-hue", &mut context).unwrap();
        assert_eq!(context.project.images.len(), 2);
        assert!(context.results[0].text.contains("shift ="));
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
