//! Matrix 数据模型。

use crate::{bounds::PlotBounds, data::PlotPoint};
use serde::{Deserialize, Serialize};

/// 二维矩阵数据，Z 按 [row][column] 排列。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Matrix {
    /// X 坐标。
    pub x: Vec<f64>,
    /// Y 坐标。
    pub y: Vec<f64>,
    /// Z 值。
    pub z: Vec<Vec<f64>>,
}

impl Matrix {
    /// 用 Z 矩阵创建；X/Y 默认为索引。
    pub fn new(z: Vec<Vec<f64>>) -> Self {
        let rows = z.len();
        let columns = z.iter().map(Vec::len).max().unwrap_or(0);
        Self {
            x: (0..columns).map(|index| index as f64).collect(),
            y: (0..rows).map(|index| index as f64).collect(),
            z,
        }
    }

    /// 创建带 X/Y 坐标的矩阵。
    pub fn with_xy(z: Vec<Vec<f64>>, x: Vec<f64>, y: Vec<f64>) -> Self {
        Self { x, y, z }
    }

    /// 行数。
    pub fn rows(&self) -> usize {
        self.z.len()
    }

    /// 列数。
    pub fn columns(&self) -> usize {
        self.z.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// X/Y 数据范围。
    pub fn bounds(&self) -> Option<PlotBounds> {
        let min_x = self.x.iter().copied().reduce(f64::min)?;
        let max_x = self.x.iter().copied().reduce(f64::max)?;
        let min_y = self.y.iter().copied().reduce(f64::min)?;
        let max_y = self.y.iter().copied().reduce(f64::max)?;
        Some(PlotBounds::new(min_x, max_x, min_y, max_y))
    }

    /// 转成 XY 点；Z 值由矩阵本身保存。
    pub fn points(&self) -> Vec<PlotPoint> {
        let mut points = Vec::new();
        for (row, values) in self.z.iter().enumerate() {
            for column in 0..values.len() {
                points.push(PlotPoint::new(
                    self.x.get(column).copied().unwrap_or(column as f64),
                    self.y.get(row).copied().unwrap_or(row as f64),
                ));
            }
        }
        points
    }

    /// 转置矩阵。
    pub fn transposed(&self) -> Self {
        let rows = self.rows();
        let columns = self.columns();
        let mut z = vec![vec![f64::NAN; rows]; columns];
        for (row, values) in self.z.iter().enumerate() {
            for (column, value) in values.iter().enumerate() {
                if let Some(target) = z.get_mut(column).and_then(|values| values.get_mut(row)) {
                    *target = *value;
                }
            }
        }
        Self::with_xy(z, self.y.clone(), self.x.clone())
    }
}
