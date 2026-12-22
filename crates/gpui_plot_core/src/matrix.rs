//! Matrix 数据模型。

use ecolor::Color32;

use crate::{bounds::PlotBounds, data::PlotPoint, image::ImageData};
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
    /// 输入：`z`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`z`、`x`、`y`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn with_xy(z: Vec<Vec<f64>>, x: Vec<f64>, y: Vec<f64>) -> Self {
        Self { x, y, z }
    }

    /// 行数。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rows(&self) -> usize {
        self.z.len()
    }

    /// 列数。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn columns(&self) -> usize {
        self.z.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// 按索引访问行。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn row(&self, index: usize) -> Option<&[f64]> {
        self.z.get(index).map(Vec::as_slice)
    }

    /// 按索引访问列；缺失单元用 NaN 填充。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column(&self, index: usize) -> Option<Vec<f64>> {
        if index >= self.columns() {
            return None;
        }
        Some(
            self.z
                .iter()
                .map(|row| row.get(index).copied().unwrap_or(f64::NAN))
                .collect(),
        )
    }

    /// 访问单个 Z 值。
    /// 输入：`self`、`row`、`column`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn value(&self, row: usize, column: usize) -> Option<f64> {
        self.z.get(row)?.get(column).copied()
    }

    /// 设置单个 Z 值。
    /// 输入：`self`、`row`、`column`、`value`。
    /// 返回：返回 `bool`。
    /// 行为：更新对应字段或状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn set_value(&mut self, row: usize, column: usize, value: f64) -> bool {
        let Some(target) = self
            .z
            .get_mut(row)
            .and_then(|values| values.get_mut(column))
        else {
            return false;
        };
        *target = value;
        true
    }

    /// 每行有限值之和。
    /// 输入：`self`。
    /// 返回：返回 `Vec<f64>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn row_sums(&self) -> Vec<f64> {
        self.z
            .iter()
            .map(|row| row.iter().copied().filter(|value| value.is_finite()).sum())
            .collect()
    }

    /// 每行有限值均值。
    /// 输入：`self`。
    /// 返回：返回 `Vec<f64>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn row_means(&self) -> Vec<f64> {
        self.z
            .iter()
            .map(|row| {
                let finite = row.iter().copied().filter(|value| value.is_finite());
                let (sum, count) = finite.fold((0.0_f64, 0usize), |(sum, count), value| {
                    (sum + value, count + 1)
                });
                if count == 0 { 0.0 } else { sum / count as f64 }
            })
            .collect()
    }

    /// 每列有限值之和。
    /// 输入：`self`。
    /// 返回：返回 `Vec<f64>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_sums(&self) -> Vec<f64> {
        (0..self.columns())
            .map(|column| {
                self.z
                    .iter()
                    .filter_map(|row| row.get(column).copied())
                    .filter(|value| value.is_finite())
                    .sum()
            })
            .collect()
    }

    /// 每列有限值均值。
    /// 输入：`self`。
    /// 返回：返回 `Vec<f64>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_means(&self) -> Vec<f64> {
        (0..self.columns())
            .map(|column| {
                let finite = self
                    .z
                    .iter()
                    .filter_map(|row| row.get(column).copied())
                    .filter(|value| value.is_finite());
                let (sum, count) = finite.fold((0.0_f64, 0usize), |(sum, count), value| {
                    (sum + value, count + 1)
                });
                if count == 0 { 0.0 } else { sum / count as f64 }
            })
            .collect()
    }

    /// 全部有限 Z 值的最小值。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn minimum(&self) -> Option<f64> {
        self.z
            .iter()
            .flat_map(|row| row.iter().copied())
            .filter(|value| value.is_finite())
            .reduce(f64::min)
    }

    /// 全部有限 Z 值的最大值。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn maximum(&self) -> Option<f64> {
        self.z
            .iter()
            .flat_map(|row| row.iter().copied())
            .filter(|value| value.is_finite())
            .reduce(f64::max)
    }

    /// 全部有限 Z 值的均值。
    /// 输入：`self`。
    /// 返回：返回 `f64`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn mean(&self) -> f64 {
        let (sum, count) = self
            .z
            .iter()
            .flat_map(|row| row.iter().copied())
            .filter(|value| value.is_finite())
            .fold((0.0_f64, 0usize), |(sum, count), value| {
                (sum + value, count + 1)
            });
        if count == 0 { 0.0 } else { sum / count as f64 }
    }

    /// X/Y 数据范围。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn bounds(&self) -> Option<PlotBounds> {
        let min_x = self.x.iter().copied().reduce(f64::min)?;
        let max_x = self.x.iter().copied().reduce(f64::max)?;
        let min_y = self.y.iter().copied().reduce(f64::min)?;
        let max_y = self.y.iter().copied().reduce(f64::max)?;
        Some(PlotBounds::new(min_x, max_x, min_y, max_y))
    }

    /// XYZ 数据范围。
    pub(crate) fn ranges_3d(&self) -> Option<(f64, f64, f64, f64, f64, f64)> {
        let min_x = self.x.iter().copied().reduce(f64::min)?;
        let max_x = self.x.iter().copied().reduce(f64::max)?;
        let min_y = self.y.iter().copied().reduce(f64::min)?;
        let max_y = self.y.iter().copied().reduce(f64::max)?;
        Some((min_x, max_x, min_y, max_y, self.minimum()?, self.maximum()?))
    }

    /// 转成 XY 点；Z 值由矩阵本身保存。
    /// 输入：`self`。
    /// 返回：返回 `Vec<PlotPoint>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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

    /// 水平翻转（上下翻转行与 Y 坐标）。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn flipped_horizontal(&self) -> Self {
        let mut z = self.z.clone();
        z.reverse();
        let mut y = self.y.clone();
        y.reverse();
        Self {
            x: self.x.clone(),
            y,
            z,
        }
    }

    /// 垂直翻转（左右翻转列与 X 坐标）。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn flipped_vertical(&self) -> Self {
        let mut z = self.z.clone();
        for row in &mut z {
            row.reverse();
        }
        let mut x = self.x.clone();
        x.reverse();
        Self {
            x,
            y: self.y.clone(),
            z,
        }
    }

    /// Z 值缩放。
    /// 输入：`self`、`factor`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn scaled(&self, factor: f64) -> Self {
        Self {
            x: self.x.clone(),
            y: self.y.clone(),
            z: self
                .z
                .iter()
                .map(|row| row.iter().map(|value| value * factor).collect())
                .collect(),
        }
    }

    /// Z 值平移。
    /// 输入：`self`、`delta`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn shifted(&self, delta: f64) -> Self {
        Self {
            x: self.x.clone(),
            y: self.y.clone(),
            z: self
                .z
                .iter()
                .map(|row| row.iter().map(|value| value + delta).collect())
                .collect(),
        }
    }

    /// 旋转 180 度。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rotated_180(&self) -> Self {
        let mut z = self.z.clone();
        z.reverse();
        for row in &mut z {
            row.reverse();
        }
        let mut x = self.x.clone();
        x.reverse();
        let mut y = self.y.clone();
        y.reverse();
        Self { x, y, z }
    }

    /// 按索引移动行。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        if from >= self.z.len() || to >= self.z.len() {
            return false;
        }
        let row = self.z.remove(from);
        self.z.insert(to, row);
        if from < self.y.len() && to < self.y.len() {
            let value = self.y.remove(from);
            self.y.insert(to, value);
        }
        true
    }

    /// 按索引移动列。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_column(&mut self, from: usize, to: usize) -> bool {
        let columns = self.columns();
        if from >= columns || to >= columns {
            return false;
        }
        for row in &mut self.z {
            if from < row.len() && to < row.len() {
                let value = row.remove(from);
                row.insert(to, value);
            }
        }
        if from < self.x.len() && to < self.x.len() {
            let value = self.x.remove(from);
            self.x.insert(to, value);
        }
        true
    }

    /// 按索引删除行。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_row(&mut self, index: usize) -> bool {
        if index >= self.z.len() {
            return false;
        }
        self.z.remove(index);
        if index < self.y.len() {
            self.y.remove(index);
        }
        true
    }

    /// 按索引删除列。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_column(&mut self, index: usize) -> bool {
        if index >= self.columns() {
            return false;
        }
        for row in &mut self.z {
            if index < row.len() {
                row.remove(index);
            }
        }
        if index < self.x.len() {
            self.x.remove(index);
        }
        true
    }

    /// 截取 [row_start, row_end) × [column_start, column_end) 子矩阵。
    /// 输入：`self`、`row_start`、`row_end`、`column_start`、`column_end`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn submatrix(
        &self,
        row_start: usize,
        row_end: usize,
        column_start: usize,
        column_end: usize,
    ) -> Self {
        let rows = self.rows();
        let columns = self.columns();
        let row_start = row_start.min(rows);
        let row_end = row_end.min(rows);
        let column_start = column_start.min(columns);
        let column_end = column_end.min(columns);
        if row_start >= row_end || column_start >= column_end {
            return Self::with_xy(Vec::new(), Vec::new(), Vec::new());
        }
        let z = self
            .z
            .iter()
            .skip(row_start)
            .take(row_end - row_start)
            .map(|row| {
                (column_start..column_end)
                    .map(|column| row.get(column).copied().unwrap_or(f64::NAN))
                    .collect()
            })
            .collect();
        let x = self
            .x
            .iter()
            .skip(column_start)
            .take(column_end - column_start)
            .copied()
            .collect();
        let y = self
            .y
            .iter()
            .skip(row_start)
            .take(row_end - row_start)
            .copied()
            .collect();
        Self::with_xy(z, x, y)
    }

    /// 将 Z 值归一化到 0..1。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn normalized(&self) -> Self {
        let min = self
            .z
            .iter()
            .flatten()
            .copied()
            .filter(|value| value.is_finite())
            .fold(f64::INFINITY, f64::min);
        let max = self
            .z
            .iter()
            .flatten()
            .copied()
            .filter(|value| value.is_finite())
            .fold(f64::NEG_INFINITY, f64::max);
        if !min.is_finite() || !max.is_finite() || (max - min).abs() <= f64::EPSILON {
            return self.clone();
        }
        let range = max - min;
        let z = self
            .z
            .iter()
            .map(|row| {
                row.iter()
                    .map(|value| {
                        if value.is_finite() {
                            (value - min) / range
                        } else {
                            *value
                        }
                    })
                    .collect()
            })
            .collect();
        Self::with_xy(z, self.x.clone(), self.y.clone())
    }

    /// 将 Z 值标准化为 z-score。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn zscore(&self) -> Self {
        let finite = self
            .z
            .iter()
            .flatten()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        if finite.is_empty() {
            return self.clone();
        }
        let mean = finite.iter().sum::<f64>() / finite.len() as f64;
        let variance = finite
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / finite.len() as f64;
        if variance <= f64::EPSILON {
            return self.clone();
        }
        let standard_deviation = variance.sqrt();
        let z = self
            .z
            .iter()
            .map(|row| {
                row.iter()
                    .map(|value| {
                        if value.is_finite() {
                            (value - mean) / standard_deviation
                        } else {
                            *value
                        }
                    })
                    .collect()
            })
            .collect();
        Self::with_xy(z, self.x.clone(), self.y.clone())
    }

    /// 对 Z 值取绝对值。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn absolute(&self) -> Self {
        let z = self
            .z
            .iter()
            .map(|row| row.iter().map(|value| value.abs()).collect())
            .collect();
        Self::with_xy(z, self.x.clone(), self.y.clone())
    }

    /// 将 Z 值限制在指定范围内。
    /// 输入：`self`、`minimum`、`maximum`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn clamped(&self, minimum: f64, maximum: f64) -> Self {
        let z = self
            .z
            .iter()
            .map(|row| {
                row.iter()
                    .map(|value| {
                        if value.is_finite() {
                            value.clamp(minimum, maximum)
                        } else {
                            *value
                        }
                    })
                    .collect()
            })
            .collect();
        Self::with_xy(z, self.x.clone(), self.y.clone())
    }

    /// 将 Z 矩阵转换为灰度 RGBA 图像。
    /// 输入：`self`。
    /// 返回：返回 `ImageData`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn to_image(&self) -> ImageData {
        let height = self.z.len();
        let width = self.z.iter().map(Vec::len).max().unwrap_or(0);
        if width == 0 || height == 0 {
            return ImageData::new(0, 0, Vec::new());
        }
        let finite = self
            .z
            .iter()
            .flatten()
            .copied()
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        let minimum = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let maximum = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let range = maximum - minimum;
        let mut pixels = Vec::with_capacity(width * height);
        for row in &self.z {
            for column in 0..width {
                let value = row.get(column).copied();
                let color = match value {
                    Some(value) if value.is_finite() => {
                        let t = if range <= f64::EPSILON {
                            0.5
                        } else {
                            ((value - minimum) / range).clamp(0.0, 1.0)
                        };
                        let gray = (t * 255.0).round() as u8;
                        Color32::from_rgb(gray, gray, gray)
                    }
                    _ => Color32::TRANSPARENT,
                };
                pixels.push(color);
            }
        }
        ImageData::new(width, height, pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `row_and_column_statistics` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn row_and_column_statistics() {
        let matrix = Matrix::new(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        assert_eq!(matrix.row_sums(), vec![3.0, 7.0]);
        assert_eq!(matrix.row_means(), vec![1.5, 3.5]);
        assert_eq!(matrix.column_sums(), vec![4.0, 6.0]);
        assert_eq!(matrix.column_means(), vec![2.0, 3.0]);
    }

    /// 功能：验证 `matrix_overall_statistics` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn matrix_overall_statistics() {
        let matrix = Matrix::new(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        assert_eq!(matrix.minimum(), Some(1.0));
        assert_eq!(matrix.maximum(), Some(4.0));
        assert_eq!(matrix.mean(), 2.5);
        assert_eq!(Matrix::new(vec![]).minimum(), None);
        assert_eq!(Matrix::new(vec![]).maximum(), None);
        assert_eq!(Matrix::new(vec![]).mean(), 0.0);
    }

    /// 功能：验证 `matrix_element_accessors` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn matrix_element_accessors() {
        let mut matrix = Matrix::new(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        assert_eq!(matrix.row(0), Some(&[1.0, 2.0][..]));
        assert_eq!(matrix.column(1), Some(vec![2.0, 4.0]));
        assert_eq!(matrix.value(1, 0), Some(3.0));
        assert!(matrix.set_value(0, 1, 9.0));
        assert_eq!(matrix.value(0, 1), Some(9.0));
        assert!(!matrix.set_value(9, 0, 1.0));
        assert!(matrix.row(9).is_none());
        assert!(matrix.column(9).is_none());
    }

    /// 功能：验证 `flip_and_shift_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn flip_and_shift_matrix() {
        let matrix = Matrix::with_xy(
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
            vec![10.0, 20.0],
            vec![30.0, 40.0],
        );
        let horizontal = matrix.flipped_horizontal();
        assert_eq!(horizontal.z, vec![vec![3.0, 4.0], vec![1.0, 2.0]]);
        assert_eq!(horizontal.y, vec![40.0, 30.0]);
        let vertical = matrix.flipped_vertical();
        assert_eq!(vertical.z, vec![vec![2.0, 1.0], vec![4.0, 3.0]]);
        assert_eq!(vertical.x, vec![20.0, 10.0]);
        assert_eq!(matrix.scaled(2.0).z, vec![vec![2.0, 4.0], vec![6.0, 8.0]]);
        assert_eq!(matrix.shifted(1.0).z, vec![vec![2.0, 3.0], vec![4.0, 5.0]]);
        let rotated = matrix.rotated_180();
        assert_eq!(rotated.z, vec![vec![4.0, 3.0], vec![2.0, 1.0]]);
        assert_eq!(rotated.x, vec![20.0, 10.0]);
        assert_eq!(rotated.y, vec![40.0, 30.0]);
    }

    /// 功能：验证 `move_matrix_rows_and_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn move_matrix_rows_and_columns() {
        let mut matrix = Matrix::with_xy(
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
            vec![10.0, 20.0],
            vec![30.0, 40.0],
        );
        assert!(matrix.move_row(1, 0));
        assert_eq!(matrix.z, vec![vec![3.0, 4.0], vec![1.0, 2.0]]);
        assert_eq!(matrix.y, vec![40.0, 30.0]);
        assert!(matrix.move_column(1, 0));
        assert_eq!(matrix.z, vec![vec![4.0, 3.0], vec![2.0, 1.0]]);
        assert_eq!(matrix.x, vec![20.0, 10.0]);
        assert!(!matrix.move_row(9, 0));
        assert!(!matrix.move_column(0, 9));
    }

    /// 功能：验证 `remove_matrix_rows_and_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn remove_matrix_rows_and_columns() {
        let mut matrix = Matrix::with_xy(
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
            vec![10.0, 20.0],
            vec![30.0, 40.0],
        );
        assert!(matrix.remove_row(1));
        assert_eq!(matrix.z, vec![vec![1.0, 2.0]]);
        assert_eq!(matrix.y, vec![30.0]);
        assert!(matrix.remove_column(1));
        assert_eq!(matrix.z, vec![vec![1.0]]);
        assert_eq!(matrix.x, vec![10.0]);
        assert!(!matrix.remove_row(9));
        assert!(!matrix.remove_column(9));
    }

    /// 功能：验证 `normalized_maps_z_to_unit_range` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn normalized_maps_z_to_unit_range() {
        let matrix = Matrix::with_xy(
            vec![vec![2.0, 4.0], vec![6.0, 10.0]],
            vec![0.0, 1.0],
            vec![0.0, 1.0],
        );
        let normalized = matrix.normalized();
        assert_eq!(normalized.z, vec![vec![0.0, 0.25], vec![0.5, 1.0]]);
        assert_eq!(normalized.x, vec![0.0, 1.0]);
        assert_eq!(normalized.y, vec![0.0, 1.0]);
    }

    /// 功能：验证 `zscore_centers_and_scales_z` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn zscore_centers_and_scales_z() {
        let matrix = Matrix::with_xy(
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
            vec![10.0, 20.0],
            vec![30.0, 40.0],
        );
        let z = matrix.zscore();
        let values = z.z.iter().flatten().copied().collect::<Vec<_>>();
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let variance = values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / values.len() as f64;
        assert!(mean.abs() < 1e-12);
        assert!((variance - 1.0).abs() < 1e-12);
        assert_eq!(z.x, vec![10.0, 20.0]);
        assert_eq!(z.y, vec![30.0, 40.0]);
    }

    /// 功能：验证 `absolute_and_clamped_transform_z` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn absolute_and_clamped_transform_z() {
        let matrix = Matrix::with_xy(
            vec![vec![-2.0, 3.0], vec![5.0, -7.0]],
            vec![0.0, 1.0],
            vec![0.0, 1.0],
        );
        assert_eq!(matrix.absolute().z, vec![vec![2.0, 3.0], vec![5.0, 7.0]]);
        assert_eq!(
            matrix.clamped(-1.0, 4.0).z,
            vec![vec![-1.0, 3.0], vec![4.0, -1.0]]
        );
    }

    /// 功能：验证 `matrix_converts_to_grayscale_image` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn matrix_converts_to_grayscale_image() {
        let matrix = Matrix::new(vec![vec![0.0, 1.0], vec![2.0, 3.0]]);
        let image = matrix.to_image();
        assert_eq!(image.width, 2);
        assert_eq!(image.height, 2);
        assert_eq!(image.rgba(0, 0), Some([0, 0, 0, 255]));
        assert_eq!(image.rgba(1, 0), Some([85, 85, 85, 255]));
        assert_eq!(image.rgba(0, 1), Some([170, 170, 170, 255]));
        assert_eq!(image.rgba(1, 1), Some([255, 255, 255, 255]));
    }

    /// 功能：验证 `submatrix_slices_rows_columns_and_coordinates` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn submatrix_slices_rows_columns_and_coordinates() {
        let matrix = Matrix::with_xy(
            vec![
                vec![1.0, 2.0, 3.0],
                vec![4.0, 5.0, 6.0],
                vec![7.0, 8.0, 9.0],
            ],
            vec![10.0, 20.0, 30.0],
            vec![100.0, 200.0, 300.0],
        );
        let sub = matrix.submatrix(1, 3, 0, 2);
        assert_eq!(sub.z, vec![vec![4.0, 5.0], vec![7.0, 8.0]]);
        assert_eq!(sub.x, vec![10.0, 20.0]);
        assert_eq!(sub.y, vec![200.0, 300.0]);
        assert!(matrix.submatrix(2, 2, 0, 2).z.is_empty());
        assert!(matrix.submatrix(0, 2, 5, 8).z.is_empty());
    }
}
