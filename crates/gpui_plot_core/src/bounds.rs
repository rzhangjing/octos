//! 数据域边界。

use crate::data::PlotPoint;

/// 绘图区域的数据范围。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotBounds {
    /// 最小 X。
    pub min_x: f64,
    /// 最大 X。
    pub max_x: f64,
    /// 最小 Y。
    pub min_y: f64,
    /// 最大 Y。
    pub max_y: f64,
}

impl Default for PlotBounds {
    fn default() -> Self {
        Self {
            min_x: 0.0,
            max_x: 1.0,
            min_y: 0.0,
            max_y: 1.0,
        }
    }
}

impl PlotBounds {
    /// 由最小值和最大值构造。
    pub fn new(min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Self {
        let (min_x, max_x) = ordered(min_x, max_x);
        let (min_y, max_y) = ordered(min_y, max_y);
        Self {
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }

    /// 由两个点构造。
    pub fn from_points(a: PlotPoint, b: PlotPoint) -> Self {
        Self::new(a.x, b.x, a.y, b.y)
    }

    /// X 的范围长度。
    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    /// Y 的范围长度。
    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }

    /// 当前范围是否具有可见面积。
    pub fn is_valid(&self) -> bool {
        self.width() > 0.0 && self.height() > 0.0
    }

    /// 合并两个范围。
    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            max_x: self.max_x.max(other.max_x),
            min_y: self.min_y.min(other.min_y),
            max_y: self.max_y.max(other.max_y),
        }
    }

    /// 将点包含进范围。
    pub fn include(&mut self, point: PlotPoint) {
        self.min_x = self.min_x.min(point.x);
        self.max_x = self.max_x.max(point.x);
        self.min_y = self.min_y.min(point.y);
        self.max_y = self.max_y.max(point.y);
    }

    /// 向四周扩展。
    pub fn expand(&self, amount: f64) -> Self {
        Self {
            min_x: self.min_x - amount,
            max_x: self.max_x + amount,
            min_y: self.min_y - amount,
            max_y: self.max_y + amount,
        }
    }

    /// 边界是否包含某个点。
    pub fn contains(&self, point: PlotPoint) -> bool {
        point.x >= self.min_x
            && point.x <= self.max_x
            && point.y >= self.min_y
            && point.y <= self.max_y
    }
}

fn ordered(a: f64, b: f64) -> (f64, f64) {
    if a <= b { (a, b) } else { (b, a) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_normalize_reversed_values() {
        let bounds = PlotBounds::new(10.0, 0.0, 5.0, -5.0);
        assert_eq!(bounds.min_x, 0.0);
        assert_eq!(bounds.max_x, 10.0);
        assert_eq!(bounds.min_y, -5.0);
        assert_eq!(bounds.max_y, 5.0);
    }

    #[test]
    fn bounds_union_and_include() {
        let bounds = PlotBounds::new(0.0, 1.0, 0.0, 1.0).union(PlotBounds::new(2.0, 3.0, 2.0, 3.0));
        assert_eq!(bounds.max_x, 3.0);
        let mut bounds = bounds;
        bounds.include(PlotPoint { x: -1.0, y: 4.0 });
        assert_eq!(bounds.min_x, -1.0);
        assert_eq!(bounds.max_y, 4.0);
    }
}
