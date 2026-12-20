//! 图像处理 PlotApp。

use crate::helpers::*;
use crate::prelude::*;

/// 图像灰度化 App。
pub struct GrayscaleImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
}

impl GrayscaleImageApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for GrayscaleImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for GrayscaleImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-grayscale"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Grayscale"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像灰度化"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            level: 128,
        }
    }
}

impl Default for ThresholdImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ThresholdImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-threshold"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Threshold"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像二值化"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            threshold: 64,
        }
    }
}

impl Default for SobelImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SobelImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-sobel"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Sobel"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Sobel 边缘检测"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            factor: 1.0,
        }
    }
}

impl Default for ContrastImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ContrastImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-contrast"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Contrast"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "调整图像对比度"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            offset: 0.0,
        }
    }
}

impl Default for BrightnessImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BrightnessImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-brightness"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Brightness"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "调整图像亮度"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            gamma: 1.0,
        }
    }
}

impl Default for GammaImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for GammaImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-gamma"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Gamma"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像伽马校正"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            levels: 8,
        }
    }
}

impl Default for PosterizeImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PosterizeImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-posterize"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Posterize"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像色调分离"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            strength: 1.0,
        }
    }
}

impl Default for SharpenImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SharpenImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-sharpen"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Sharpen"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "拉普拉斯锐化"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            strength: 1.0,
        }
    }
}

impl Default for EmbossImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for EmbossImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-emboss"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Emboss"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像浮雕"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            threshold: 128,
        }
    }
}

impl Default for SolarizeImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SolarizeImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-solarize"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Solarize"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像曝光过度效果"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            block_size: 8,
        }
    }
}

impl Default for PixelateImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for PixelateImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-pixelate"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Pixelate"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像像素化"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            horizontal: true,
        }
    }
}

impl Default for FlipImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for FlipImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-flip"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Flip"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像水平/垂直翻转"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            clockwise: true,
        }
    }
}

impl Default for RotateImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for RotateImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-rotate"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Rotate"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像顺时针/逆时针旋转 90°"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            scale: 1.0,
        }
    }
}

impl Default for ResizeImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for ResizeImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-resize"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Resize"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像最近邻缩放"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            intensity: 1.0,
        }
    }
}

impl Default for SepiaImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SepiaImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-sepia"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Sepia"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像棕褐色效果"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            saturation: 1.0,
        }
    }
}

impl Default for SaturationImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for SaturationImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-saturation"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Saturation"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像饱和度调整"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            shift_degrees: 0.0,
        }
    }
}

impl Default for HueImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for HueImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-hue"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Hue"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像色相旋转"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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

/// 图像中心裁剪 App。
pub struct CropImageApp {
    /// 项目中的图像索引。
    pub image_index: usize,
    /// 每侧裁剪比例。
    pub margin: f32,
}

impl CropImageApp {
    /// 创建 App。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            margin: 0.1,
        }
    }
}

impl Default for CropImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for CropImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-crop"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Crop"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像中心裁剪"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for InvertImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for InvertImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-invert"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Invert"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "图像反色"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            radius: 1,
        }
    }
}

impl Default for BlurImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for BlurImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-blur"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Blur"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "Box Blur"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self {
            image_index: 0,
            radius: 1,
        }
    }
}

impl Default for MedianImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for MedianImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-median"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Median"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "中值滤波"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self { image_index: 0 }
    }
}

impl Default for EqualizeImageApp {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::new()
    }
}

impl PlotApp for EqualizeImageApp {
    /// 功能：返回 ID（`id`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn id(&self) -> &str {
        "builtin.image-equalize"
    }

    /// 功能：返回名称（`name`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn name(&self) -> &str {
        "Image Equalize"
    }

    /// 功能：返回说明（`description`）。
    /// 输入：`self`。
    /// 返回：返回 `&str`。
    /// 行为：返回当前类型或对象的元数据。
    /// 用途：作为内部实现使用。
    fn description(&self) -> &str {
        "直方图均衡"
    }

    /// 功能：执行应用逻辑（`run`）。
    /// 输入：`self`、`context`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为内部实现使用。
    fn run(&mut self, context: &mut AppRunContext) -> Result<(), PlotError> {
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
