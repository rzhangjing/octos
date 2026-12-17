//! 绘图数据点和数据序列。

use std::{ops::RangeInclusive, sync::Arc};

use crate::bounds::PlotBounds;

/// 数据域中的一个点。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotPoint {
    /// X 值。
    pub x: f64,
    /// Y 值。
    pub y: f64,
}

impl PlotPoint {
    /// 创建点。
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// 是否有限，可用于绘制。
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl From<[f64; 2]> for PlotPoint {
    fn from(value: [f64; 2]) -> Self {
        Self::new(value[0], value[1])
    }
}

impl From<(f64, f64)> for PlotPoint {
    fn from(value: (f64, f64)) -> Self {
        Self::new(value.0, value.1)
    }
}

/// 图元数据来源。
///
/// GPUI 的 Element 要求 `'static`，所以 egui_plot 的 `Borrowed(&[PlotPoint])`
/// 在这里由 `Shared(Arc<[PlotPoint]>)` 代替。
#[derive(Clone)]
pub enum PlotPoints {
    /// 共享点数组，避免每帧复制。
    Shared(Arc<[PlotPoint]>),
    /// 按可见 X 范围动态生成点。
    Generator(Arc<dyn Fn(RangeInclusive<f64>) -> Vec<PlotPoint> + Send + Sync>),
}

impl PlotPoints {
    /// 创建共享数据。
    pub fn shared(points: Arc<[PlotPoint]>) -> Self {
        Self::Shared(points)
    }

    /// 创建生成器数据。
    pub fn generator(
        generator: impl Fn(RangeInclusive<f64>) -> Vec<PlotPoint> + Send + Sync + 'static,
    ) -> Self {
        Self::Generator(Arc::new(generator))
    }

    /// 计算当前数据的范围。
    pub fn bounds(&self) -> Option<PlotBounds> {
        match self {
            Self::Shared(points) => {
                let mut iter = points.iter().copied().filter(|point| point.is_finite());
                let first = iter.next()?;
                let mut bounds = PlotBounds::from_points(first, first);
                for point in iter {
                    bounds.include(point);
                }
                Some(bounds)
            }
            Self::Generator(_) => None,
        }
    }

    /// 产生当前范围需要的点。
    pub fn resolve(&self, range: RangeInclusive<f64>) -> Vec<PlotPoint> {
        match self {
            Self::Shared(points) => points.to_vec(),
            Self::Generator(generator) => generator(range),
        }
    }
}

impl From<Vec<PlotPoint>> for PlotPoints {
    fn from(value: Vec<PlotPoint>) -> Self {
        Self::Shared(value.into())
    }
}

impl From<Arc<[PlotPoint]>> for PlotPoints {
    fn from(value: Arc<[PlotPoint]>) -> Self {
        Self::Shared(value)
    }
}

impl From<&[PlotPoint]> for PlotPoints {
    fn from(value: &[PlotPoint]) -> Self {
        Self::Shared(Arc::from(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_points_compute_bounds() {
        let points: Arc<[PlotPoint]> = vec![
            PlotPoint::new(2.0, 3.0),
            PlotPoint::new(-1.0, 8.0),
            PlotPoint::new(5.0, -2.0),
        ]
        .into();
        let bounds = PlotPoints::shared(points).bounds().unwrap();
        assert_eq!(bounds.min_x, -1.0);
        assert_eq!(bounds.max_x, 5.0);
        assert_eq!(bounds.min_y, -2.0);
        assert_eq!(bounds.max_y, 8.0);
    }

    #[test]
    fn generator_needs_external_bounds() {
        let points = PlotPoints::generator(|range| vec![PlotPoint::new(*range.start(), 0.0)]);
        assert!(points.bounds().is_none());
    }
}
