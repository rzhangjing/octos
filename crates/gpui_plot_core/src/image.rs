//! 简单 RGBA 图像数据模型。

use std::sync::Arc;

use ecolor::Color32;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::PlotError;

/// RGBA 像素图像。
#[derive(Clone, Debug)]
pub struct ImageData {
    /// 宽度。
    pub width: usize,
    /// 高度。
    pub height: usize,
    /// 像素，按行优先排列。
    pub pixels: Arc<[Color32]>,
}

#[derive(Serialize, Deserialize)]
struct ImageDataRepr {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Serialize for ImageData {
    /// 功能：序列化（`serialize`）。
    /// 输入：`self`、`serializer`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        ImageDataRepr {
            width: self.width,
            height: self.height,
            pixels: self
                .pixels
                .iter()
                .map(|color| color.to_srgba_unmultiplied())
                .collect(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ImageData {
    /// 功能：反序列化（`deserialize`）。
    /// 输入：`deserializer`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为内部实现使用。
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = ImageDataRepr::deserialize(deserializer)?;
        let pixels = repr
            .pixels
            .into_iter()
            .map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
            .collect::<Vec<_>>();
        Ok(Self::new(repr.width, repr.height, pixels))
    }
}

impl ImageData {
    /// 创建图像。
    /// 输入：`width`、`height`、`pixels`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(width: usize, height: usize, pixels: impl Into<Arc<[Color32]>>) -> Self {
        Self {
            width,
            height,
            pixels: pixels.into(),
        }
    }

    /// 像素数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn len(&self) -> usize {
        self.pixels.len()
    }

    /// 从 RGBA8 字节创建图像。
    /// 输入：`width`、`height`、`bytes`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从输入来源构造当前类型。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn from_rgba8(width: usize, height: usize, bytes: &[u8]) -> Result<Self, PlotError> {
        let expected = width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or("image dimensions overflow")?;
        if bytes.len() != expected {
            return Err(PlotError::invalid_data(format!(
                "expected {expected} RGBA bytes, got {}",
                bytes.len()
            )));
        }
        let pixels = bytes
            .chunks_exact(4)
            .map(|chunk| Color32::from_rgba_unmultiplied(chunk[0], chunk[1], chunk[2], chunk[3]))
            .collect::<Vec<_>>();
        Ok(Self::new(width, height, pixels))
    }

    /// 导出为 RGBA8 字节。
    /// 输入：`self`。
    /// 返回：返回 `Vec<u8>`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn to_rgba8(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|color| color.to_srgba_unmultiplied())
            .collect()
    }

    /// 是否为空。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// 读取像素。
    /// 输入：`self`、`x`、`y`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn pixel(&self, x: usize, y: usize) -> Option<Color32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.pixels.get(y * self.width + x).copied()
    }

    /// 读取 RGBA 字节。
    /// 输入：`self`、`x`、`y`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rgba(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        self.pixel(x, y).map(|color| color.to_srgba_unmultiplied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `image_pixels_are_addressable` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn image_pixels_are_addressable() {
        let image = ImageData::new(
            2,
            2,
            [
                Color32::from_rgb(1, 2, 3),
                Color32::from_rgb(4, 5, 6),
                Color32::from_rgb(7, 8, 9),
                Color32::from_rgb(10, 11, 12),
            ],
        );
        assert_eq!(image.pixel(0, 0), Some(Color32::from_rgb(1, 2, 3)));
        assert_eq!(image.pixel(1, 1), Some(Color32::from_rgb(10, 11, 12)));
        assert_eq!(image.pixel(2, 0), None);
        assert_eq!(image.len(), 4);
    }

    /// 功能：验证 `rgba8_round_trips` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn rgba8_round_trips() {
        let bytes = vec![1, 2, 3, 255, 5, 6, 7, 255];
        let image = ImageData::from_rgba8(2, 1, &bytes).unwrap();
        assert_eq!(image.rgba(0, 0), Some([1, 2, 3, 255]));
        assert_eq!(image.to_rgba8(), bytes);
        assert!(ImageData::from_rgba8(2, 1, &[1, 2, 3]).is_err());
    }
}
