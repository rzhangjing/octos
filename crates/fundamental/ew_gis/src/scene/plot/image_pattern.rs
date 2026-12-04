//! CPU image patterns and the active GPU fill texture.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum supported image edge. The default wgpu texture limit is 8192.
pub const MAX_IMAGE_DIMENSION: u32 = 8192;

static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

/// Stable identifier for the document's image pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImagePatternId(pub u16);

/// An RGBA8 bitmap used by `FillStyle::Image`.
///
/// Fields are private so `width * height * 4 == rgba.len()` always holds.
#[derive(Clone, Debug)]
pub struct ImagePattern {
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
    revision: u64,
}

impl ImagePattern {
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

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Monotonic identity used by the renderer to detect a replaced bitmap.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Nearest-neighbour sample with `u`/`v` in `[0, 1]`; v=0 is the top row.
    pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u.clamp(0.0, 1.0) * (self.width - 1) as f32).round() as usize;
        let y = (v.clamp(0.0, 1.0) * (self.height - 1) as f32).round() as usize;
        self.texel(x, y)
    }

    /// Bilinear sample; edges clamp to the border pixel.
    pub fn sample_bilinear(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u.clamp(0.0, 1.0) * (self.width - 1) as f32;
        let y = v.clamp(0.0, 1.0) * (self.height - 1) as f32;
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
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
            let top = a[index] + (b[index] - a[index]) * fx;
            let bottom = c[index] + (d[index] - c[index]) * fx;
            out[index] = top + (bottom - top) * fy;
        }
        out
    }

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

    #[test]
    fn invalid_dimensions_are_rejected() {
        assert!(ImagePattern::from_rgba(0, 2, vec![0; 8]).is_none());
        assert!(ImagePattern::from_rgba(2, 0, vec![0; 8]).is_none());
        assert!(ImagePattern::from_rgba(2, 2, vec![0; 15]).is_none());
        assert!(ImagePattern::from_rgba(MAX_IMAGE_DIMENSION + 1, 1, vec![0; 4]).is_none());
    }

    #[test]
    fn revision_changes_for_a_replacement_bitmap() {
        let first = ImagePattern::from_rgba(1, 1, vec![0, 0, 0, 255]).unwrap();
        let second = ImagePattern::from_rgba(1, 1, vec![255, 255, 255, 255]).unwrap();
        assert_ne!(first.revision(), second.revision());
    }
}
