//! 3D 函数曲面。

use std::sync::Arc;

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    matrix::Matrix,
    shape::PlotShape,
    transform::PlotTransform,
};

use super::surface3d::Surface3D;

/// 3D 函数曲面 `z = f(x, y)`。
pub struct Function3D {
    function: Arc<dyn Fn(f64, f64) -> f64>,
    name: Option<String>,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    resolution: usize,
}

impl Function3D {
    /// 创建函数曲面。
    pub fn new(function: impl Fn(f64, f64) -> f64 + 'static) -> Self {
        Self {
            function: Arc::new(function),
            name: None,
            min_x: -std::f64::consts::PI,
            max_x: std::f64::consts::PI,
            min_y: -std::f64::consts::PI,
            max_y: std::f64::consts::PI,
            resolution: 40,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置 X/Y 范围。
    pub fn ranges(mut self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Self {
        self.min_x = min_x;
        self.max_x = max_x;
        self.min_y = min_y;
        self.max_y = max_y;
        self
    }

    /// 设置网格分辨率。
    pub fn resolution(mut self, resolution: usize) -> Self {
        self.resolution = resolution.clamp(4, 256);
        self
    }

    fn matrix(&self) -> Matrix {
        let n = self.resolution;
        let x = (0..n)
            .map(|index| self.min_x + (self.max_x - self.min_x) * index as f64 / (n - 1) as f64)
            .collect::<Vec<_>>();
        let y = (0..n)
            .map(|index| self.min_y + (self.max_y - self.min_y) * index as f64 / (n - 1) as f64)
            .collect::<Vec<_>>();
        let z = (0..n)
            .map(|row| {
                (0..n)
                    .map(|column| (self.function)(x[column], y[row]))
                    .collect()
            })
            .collect();
        Matrix::with_xy(z, x, y)
    }
}

impl PlotItem for Function3D {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(Color32::from_rgb(79, 143, 247))
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn is_3d(&self) -> bool {
        true
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        Surface3D::new(self.matrix()).find_closest(cursor, transform, radius)
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let matrix = self.matrix();
        Surface3D::new(matrix)
            .name(self.name.clone().unwrap_or_else(|| "function".into()))
            .shapes(transform, shapes);
    }
}
