//! CPU image patterns used by bitmap-filled geometry.

#[derive(Clone, Debug, PartialEq)]
pub struct ImagePattern {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl ImagePattern {
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
            return None;
        }
        Some(Self {
            width,
            height,
            rgba,
        })
    }

    /// Sample with `u`/`v` in `[0, 1]`; v=0 is the top row.
    pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u.clamp(0.0, 1.0) * (self.width - 1) as f32).round() as usize;
        let y = (v.clamp(0.0, 1.0) * (self.height - 1) as f32).round() as usize;
        let index = (y * self.width as usize + x) * 4;
        let pixel = &self.rgba[index..index + 4];
        [
            pixel[0] as f32 / 255.0,
            pixel[1] as f32 / 255.0,
            pixel[2] as f32 / 255.0,
            pixel[3] as f32 / 255.0,
        ]
    }

    /// Bilinear sample; edges clamp to the border pixel.
    pub fn sample_bilinear(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u.clamp(0.0, 1.0) * (self.width.saturating_sub(1)) as f32;
        let y = v.clamp(0.0, 1.0) * (self.height.saturating_sub(1)) as f32;
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x0 + 1).min(self.width.saturating_sub(1) as usize);
        let y1 = (y0 + 1).min(self.height.saturating_sub(1) as usize);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let texel = |x: usize, y: usize| {
            let index = (y * self.width as usize + x) * 4;
            [
                self.rgba[index] as f32 / 255.0,
                self.rgba[index + 1] as f32 / 255.0,
                self.rgba[index + 2] as f32 / 255.0,
                self.rgba[index + 3] as f32 / 255.0,
            ]
        };
        let a = texel(x0, y0);
        let b = texel(x1, y0);
        let c = texel(x0, y1);
        let d = texel(x1, y1);
        let mut out = [0.0; 4];
        for index in 0..4 {
            let top = a[index] + (b[index] - a[index]) * fx;
            let bottom = c[index] + (d[index] - c[index]) * fx;
            out[index] = top + (bottom - top) * fy;
        }
        out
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
            vec![0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255],
        )
        .unwrap();
        let middle = image.sample_bilinear(0.5, 0.5);
        assert!((middle[0] - 0.5).abs() < 0.01);
        assert!((middle[1] - 0.5).abs() < 0.01);
    }
}
