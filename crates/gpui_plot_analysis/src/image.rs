//! 基础图像处理算子。

use gpui_plot_core::ImageData;

/// 灰度化。
/// 输入：`image`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn grayscale(image: &ImageData) -> ImageData {
    map_pixels(image, |r, g, b, a| {
        let y = (0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b))
            .round()
            .clamp(0.0, 255.0) as u8;
        (y, y, y, a)
    })
}

/// 反色。
/// 输入：`image`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn invert(image: &ImageData) -> ImageData {
    map_pixels(image, |r, g, b, a| (255 - r, 255 - g, 255 - b, a))
}

/// 亮度调整。
/// 输入：`image`、`delta`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn brightness(image: &ImageData, delta: i16) -> ImageData {
    map_pixels(image, |r, g, b, a| {
        (
            (i16::from(r) + delta).clamp(0, 255) as u8,
            (i16::from(g) + delta).clamp(0, 255) as u8,
            (i16::from(b) + delta).clamp(0, 255) as u8,
            a,
        )
    })
}

/// 对比度调整，factor = 1.0 表示不变。
/// 输入：`image`、`factor`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn contrast(image: &ImageData, factor: f32) -> ImageData {
    let factor = f64::from(factor);
    map_pixels(image, |r, g, b, a| {
        let adjust =
            |value: u8| (((f64::from(value) - 128.0) * factor + 128.0).clamp(0.0, 255.0)) as u8;
        (adjust(r), adjust(g), adjust(b), a)
    })
}

/// 二值化。
/// 输入：`image`、`level`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn threshold(image: &ImageData, level: u8) -> ImageData {
    map_pixels(image, |r, g, b, a| {
        let y = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
        if y >= f64::from(level) {
            (255, 255, 255, a)
        } else {
            (0, 0, 0, a)
        }
    })
}

/// 均值模糊。
/// 输入：`image`、`radius`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn box_blur(image: &ImageData, radius: usize) -> ImageData {
    if radius == 0 || image.width == 0 || image.height == 0 {
        return image.clone();
    }
    let mut pixels = Vec::with_capacity(image.width * image.height);
    for y in 0..image.height {
        for x in 0..image.width {
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            for dy in -(radius as isize)..=radius as isize {
                for dx in -(radius as isize)..=radius as isize {
                    let Some(pixel) = image.pixel(
                        (x as isize + dx).clamp(0, image.width as isize - 1) as usize,
                        (y as isize + dy).clamp(0, image.height as isize - 1) as usize,
                    ) else {
                        continue;
                    };
                    let [r, g, b, a] = pixel.to_array();
                    sum[0] += u32::from(r);
                    sum[1] += u32::from(g);
                    sum[2] += u32::from(b);
                    sum[3] += u32::from(a);
                    count += 1;
                }
            }
            let count = count.max(1);
            pixels.push(ecolor::Color32::from_rgba_unmultiplied(
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                (sum[3] / count) as u8,
            ));
        }
    }
    ImageData::new(image.width, image.height, pixels)
}

/// 中值滤波。
/// 输入：`image`、`radius`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn median_filter(image: &ImageData, radius: usize) -> ImageData {
    if radius == 0 || image.width == 0 || image.height == 0 {
        return image.clone();
    }
    let mut pixels = Vec::with_capacity(image.width * image.height);
    for y in 0..image.height {
        for x in 0..image.width {
            let mut r = Vec::new();
            let mut g = Vec::new();
            let mut b = Vec::new();
            let mut a = Vec::new();
            for dy in -(radius as isize)..=radius as isize {
                for dx in -(radius as isize)..=radius as isize {
                    let Some(pixel) = image.pixel(
                        (x as isize + dx).clamp(0, image.width as isize - 1) as usize,
                        (y as isize + dy).clamp(0, image.height as isize - 1) as usize,
                    ) else {
                        continue;
                    };
                    let [pr, pg, pb, pa] = pixel.to_array();
                    r.push(pr);
                    g.push(pg);
                    b.push(pb);
                    a.push(pa);
                }
            }
            let median = |values: &mut [u8]| -> u8 {
                values.sort_unstable();
                values[values.len() / 2]
            };
            pixels.push(ecolor::Color32::from_rgba_unmultiplied(
                median(&mut r),
                median(&mut g),
                median(&mut b),
                median(&mut a),
            ));
        }
    }
    ImageData::new(image.width, image.height, pixels)
}

/// Sobel 边缘强度。
/// 输入：`image`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn sobel(image: &ImageData) -> ImageData {
    if image.width < 3 || image.height < 3 {
        return ImageData::new(
            image.width,
            image.height,
            vec![ecolor::Color32::from_rgb(0, 0, 0); image.width * image.height],
        );
    }
    let luminance = |x: usize, y: usize| -> f64 {
        image
            .pixel(x, y)
            .map(|pixel| {
                let [r, g, b, _] = pixel.to_array();
                0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)
            })
            .unwrap_or(0.0)
    };
    let mut pixels = Vec::with_capacity(image.width * image.height);
    for y in 0..image.height {
        for x in 0..image.width {
            let left = x.saturating_sub(1);
            let right = (x + 1).min(image.width - 1);
            let top = y.saturating_sub(1);
            let bottom = (y + 1).min(image.height - 1);
            let gx = -luminance(left, top) - 2.0 * luminance(left, y) - luminance(left, bottom)
                + luminance(right, top)
                + 2.0 * luminance(right, y)
                + luminance(right, bottom);
            let gy = -luminance(left, top) - 2.0 * luminance(x, top) - luminance(right, top)
                + luminance(left, bottom)
                + 2.0 * luminance(x, bottom)
                + luminance(right, bottom);
            let magnitude = (gx * gx + gy * gy).sqrt().clamp(0.0, 255.0) as u8;
            pixels.push(ecolor::Color32::from_rgb(magnitude, magnitude, magnitude));
        }
    }
    ImageData::new(image.width, image.height, pixels)
}

/// 直方图均衡化（逐通道）。
/// 输入：`image`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为公开接口使用。
pub fn equalize_histogram(image: &ImageData) -> ImageData {
    if image.is_empty() {
        return image.clone();
    }
    let mut result = image.pixels.to_vec();
    for channel in 0..3 {
        let mut histogram = [0u32; 256];
        for pixel in image.pixels.iter() {
            histogram[pixel.to_array()[channel] as usize] += 1;
        }
        let mut cumulative = 0u32;
        let mut mapping = [0u8; 256];
        let total = image.pixels.len() as f32;
        for value in 0..256 {
            cumulative += histogram[value];
            mapping[value] = ((cumulative as f32 / total) * 255.0).round() as u8;
        }
        for pixel in &mut result {
            let mut channels = pixel.to_array();
            channels[channel] = mapping[channels[channel] as usize];
            *pixel = ecolor::Color32::from_rgba_unmultiplied(
                channels[0],
                channels[1],
                channels[2],
                channels[3],
            );
        }
    }
    ImageData::new(image.width, image.height, result)
}

/// 功能：处理 map_pixels 相关逻辑（`map_pixels`）。
/// 输入：`image`、`f`、`u8`、`u8`、`u8)`。
/// 返回：返回 `ImageData`。
/// 行为：执行函数名对应的处理并返回结果。
/// 用途：作为内部实现使用。
fn map_pixels(image: &ImageData, f: impl Fn(u8, u8, u8, u8) -> (u8, u8, u8, u8)) -> ImageData {
    let pixels = image
        .pixels
        .iter()
        .map(|pixel| {
            let [r, g, b, a] = pixel.to_array();
            let (r, g, b, a) = f(r, g, b, a);
            ecolor::Color32::from_rgba_unmultiplied(r, g, b, a)
        })
        .collect::<Vec<_>>();
    ImageData::new(image.width, image.height, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecolor::Color32;

    /// 功能：图像（`image`）。
    /// 输入：无。
    /// 返回：返回 `ImageData`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为内部实现使用。
    fn image() -> ImageData {
        ImageData::new(
            2,
            2,
            [
                Color32::from_rgb(0, 0, 0),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(255, 0, 0),
                Color32::from_rgb(0, 0, 255),
            ],
        )
    }

    /// 功能：验证 `image_operators_transform_pixels` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn image_operators_transform_pixels() {
        let gray = grayscale(&image());
        let [r, g, b, _] = gray.pixel(0, 0).unwrap().to_array();
        assert_eq!((r, g, b), (0, 0, 0));
        assert_eq!(
            invert(&image()).pixel(0, 0),
            Some(Color32::from_rgb(255, 255, 255))
        );
        assert_eq!(
            threshold(&image(), 128).pixel(0, 0),
            Some(Color32::from_rgb(0, 0, 0))
        );
    }

    /// 功能：验证 `blur_preserves_dimensions` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn blur_preserves_dimensions() {
        let blurred = box_blur(&image(), 1);
        assert_eq!((blurred.width, blurred.height), (2, 2));
        assert_eq!(blurred.len(), 4);
    }

    /// 功能：验证 `median_and_sobel_process_pixels` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn median_and_sobel_process_pixels() {
        let image = ImageData::new(
            3,
            3,
            (0..9)
                .map(|index| ecolor::Color32::from_rgb(index * 20, index * 20, index * 20))
                .collect::<Vec<_>>(),
        );
        let median = median_filter(&image, 1);
        assert_eq!((median.width, median.height), (3, 3));
        let edges = sobel(&image);
        assert_eq!((edges.width, edges.height), (3, 3));
    }

    /// 功能：验证 `equalization_keeps_dimensions` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 用途：仅测试构建使用。
    #[test]
    fn equalization_keeps_dimensions() {
        let equalized = equalize_histogram(&image());
        assert_eq!((equalized.width, equalized.height), (2, 2));
    }
}
