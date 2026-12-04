//! CPU 侧图像图案与当前 GPU 填充纹理。
//!
//! 一张 `ImagePattern` 是只读的 RGBA8 位图，被 `FillStyle::Image` 引用；
//! 渲染器在上传时按 `revision` 判断位图是否被替换，从而避免每帧重传。
//! 位图本身用 `Arc<[u8]>` 共享，克隆图案只是增加引用计数，不会复制像素。
//!
//! # 不变量
//!
//! * `width ∈ [1, MAX_IMAGE_DIMENSION]`、`height ∈ [1, MAX_IMAGE_DIMENSION]`；
//! * `rgba.len() == width * height * 4`（由私有字段 + 校验构造函数保证）；
//! * `revision` 全局唯一且单调递增，绝不重复（`AtomicU64` 自增）。
//!
//! # 采样约定
//!
//! `u`/`v` 都在 `[0, 1]`，`v = 0` 是**最上面一行**（与纹理坐标一致，
//! 与图像文件的行序也一致）。坐标先钳制再映射到 `0..=width-1`，因此
//! `u = 1` 落在最后一列而不是越界。

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// 支持的图像最大边长。wgpu 默认纹理上限就是 8192。
///
/// 超过该值的位图无法上传，因此在构造阶段就拒绝，而不是等到上传时报错。
pub const MAX_IMAGE_DIMENSION: u32 = 8192;

/// 全局单调递增的修订号计数器。
///
/// 从 1 开始，保证任何合法位图的 `revision` 都非零（0 可留给“无图像”）。
/// 用 `Relaxed` 排序即可：这里只需要唯一性，不需要与其它内存操作建立
/// 先后关系。
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

/// 文档中图像图案的稳定标识。
///
/// 16 位下标足以覆盖任何实际文档的图像数量，同时保持 `FillStyle` 较小
/// （`FillStyle` 会被逐顶点复制）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImagePatternId(
    /// 文档内图像图案的下标。
    pub u16,
);

/// 供 `FillStyle::Image` 使用的 RGBA8 位图。
///
/// 字段私有，因此 `width * height * 4 == rgba.len()` 这一不变量始终成立；
/// 唯一的构造入口 [`Self::from_rgba`] 会校验尺寸与长度。
#[derive(Clone, Debug)]
pub struct ImagePattern {
    /// 宽度，单位纹素，取值 `1..=MAX_IMAGE_DIMENSION`。
    width: u32,
    /// 高度，单位纹素，取值 `1..=MAX_IMAGE_DIMENSION`。
    height: u32,
    /// 行优先的 RGBA8 像素，使用直通（非预乘）alpha。
    rgba: Arc<[u8]>,
    /// 单调递增的身份号，用于检测位图被替换。
    revision: u64,
}

impl ImagePattern {
    /// 从 RGBA8 像素构造位图。
    ///
    /// 返回 `None` 的条件：任一边为 0、任一边超过 [`MAX_IMAGE_DIMENSION`]、
    /// 或者 `rgba.len()` 与 `width * height * 4` 不符。宽高乘积用
    /// `checked_mul` 计算，避免在 32 位平台上溢出后误判长度合法。
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION
        {
            return None;
        }
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if rgba.len() != expected {
            return None;
        }
        Some(Self {
            width,
            height,
            rgba: Arc::from(rgba),
            revision: NEXT_REVISION.fetch_add(1, Ordering::Relaxed),
        })
    }

    /// 位图宽度（纹素）。
    pub fn width(&self) -> u32 {
        self.width
    }

    /// 位图高度（纹素）。
    pub fn height(&self) -> u32 {
        self.height
    }

    /// 行优先 RGBA8 像素的只读视图。
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// 渲染器用来检测“位图已被替换”的单调身份号。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 最近邻采样，`u`/`v` 取值 `[0, 1]`；`v = 0` 对应最上面一行。
    ///
    /// 采样点按 `(width - 1)`/`(height - 1)` 映射，因此 `u = 1` 正好落在
    /// 最后一列，不会越界；`u`/`v` 先钳制，越界输入返回边缘像素。
    pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u.clamp(0.0, 1.0) * (self.width - 1) as f32).round() as usize;
        let y = (v.clamp(0.0, 1.0) * (self.height - 1) as f32).round() as usize;
        self.texel(x, y)
    }

    /// 双线性采样，边缘钳制到边界像素。
    ///
    /// 用于 CPU 侧预览或导出时得到平滑结果。先求连续坐标，再取左上角
    /// `(x0, y0)` 与右下角 `(x1, y1)`（钳到边界），最后在两行之间做两次
    /// 水平插值、一次垂直插值。四通道共 12 次乘加，复杂度 O(1)。
    pub fn sample_bilinear(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u.clamp(0.0, 1.0) * (self.width - 1) as f32;
        let y = v.clamp(0.0, 1.0) * (self.height - 1) as f32;
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        // 右/下邻居钳到边界，等价于 ClampToEdge 寻址。
        let x1 = (x0 + 1).min((self.width - 1) as usize);
        let y1 = (y0 + 1).min((self.height - 1) as usize);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let a = self.texel(x0, y0);
        let b = self.texel(x1, y0);
        let c = self.texel(x0, y1);
        let d = self.texel(x1, y1);
        let mut out = [0.0; 4];
        for index in 0..4 {
            // 上行插值、下行插值，再按 fy 在两者之间插值。
            let top = a[index] + (b[index] - a[index]) * fx;
            let bottom = c[index] + (d[index] - c[index]) * fx;
            out[index] = top + (bottom - top) * fy;
        }
        out
    }

    /// 读取一个纹素并归一化到 `[0, 1]` 的浮点。
    ///
    /// 调用方必须保证 `x < width`、`y < height`；内部采样函数会先钳制
    /// 坐标，因此这里不再重复检查。
    ///
    /// 归一化放在这里而不是采样阶段，是因为所有采样路径（最近邻、双线性）
    /// 都共用它；一次除法换来两处代码的统一，且编译器会把 255 的倒数
    /// 优化成乘法。
    fn texel(&self, x: usize, y: usize) -> [f32; 4] {
        let index = (y * self.width as usize + x) * 4;
        [
            self.rgba[index] as f32 / 255.0,
            self.rgba[index + 1] as f32 / 255.0,
            self.rgba[index + 2] as f32 / 255.0,
            self.rgba[index + 3] as f32 / 255.0,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2×2 黑白棋盘中心采样应得到 0.5，验证双线性插值而非最近邻。
    #[test]
    fn bilinear_sample_is_between_texels() {
        let image = ImagePattern::from_rgba(
            2,
            2,
            vec![
                0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255,
            ],
        )
        .unwrap();
        let middle = image.sample_bilinear(0.5, 0.5);
        assert!((middle[0] - 0.5).abs() < 0.01);
        assert!((middle[1] - 0.5).abs() < 0.01);
    }

    /// 零尺寸、超过上限的尺寸、长度不符都必须被拒绝。
    #[test]
    fn invalid_dimensions_are_rejected() {
        assert!(ImagePattern::from_rgba(0, 2, vec![0; 8]).is_none());
        assert!(ImagePattern::from_rgba(2, 0, vec![0; 8]).is_none());
        // 2×2 需要 16 字节，这里只给 15。
        assert!(ImagePattern::from_rgba(2, 2, vec![0; 15]).is_none());
        assert!(ImagePattern::from_rgba(MAX_IMAGE_DIMENSION + 1, 1, vec![0; 4]).is_none());
    }

    /// 替换位图必须得到新的修订号，否则渲染器不会重新上传。
    #[test]
    fn revision_changes_for_a_replacement_bitmap() {
        let first = ImagePattern::from_rgba(1, 1, vec![0, 0, 0, 255]).unwrap();
        let second = ImagePattern::from_rgba(1, 1, vec![255, 255, 255, 255]).unwrap();
        assert_ne!(first.revision(), second.revision());
    }
}
