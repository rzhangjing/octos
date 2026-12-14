//! 三维空间 + 时间桶的候选索引。

use std::collections::HashMap;

use track_core::Vector3;

/// 空间/时间网格单元。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GridCell {
    /// 空间 X 单元。
    pub x: i64,
    /// 空间 Y 单元。
    pub y: i64,
    /// 空间 Z 单元。
    pub z: i64,
    /// 时间桶。
    pub time: i64,
}

/// 网格中的一条记录。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridEntry {
    /// 调用方给出的数组下标。
    pub index: usize,
    /// 时间。
    pub time: f64,
    /// 位置。
    pub position: Vector3,
}

/// 3D 空间 + 时间桶索引。
pub struct SpatialGrid {
    /// 空间单元边长。
    cell_size: f64,
    /// 时间桶宽度。
    time_bucket: f64,
    /// 单元到记录下标的映射。
    cells: HashMap<GridCell, Vec<usize>>,
    /// 记录表。
    entries: Vec<GridEntry>,
}

impl SpatialGrid {
    /// 创建索引。
    pub fn new(cell_size: f64, time_bucket: f64) -> Self {
        Self {
            cell_size: cell_size.max(1e-6),
            time_bucket: time_bucket.max(1e-6),
            cells: HashMap::new(),
            entries: Vec::new(),
        }
    }

    /// 插入一条记录。
    pub fn insert(&mut self, index: usize, time: f64, position: Vector3) {
        let cell = self.cell_of(time, position);
        let entry_index = self.entries.len();
        self.entries.push(GridEntry {
            index,
            time,
            position,
        });
        self.cells.entry(cell).or_default().push(entry_index);
    }

    /// 查询 27 邻域内的记录下标。
    pub fn neighbors(&self, time: f64, position: Vector3) -> Vec<usize> {
        let center = self.cell_of(time, position);
        let mut result = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dt in -1..=1 {
                        let cell = GridCell {
                            x: center.x + dx,
                            y: center.y + dy,
                            z: center.z + dz,
                            time: center.time + dt,
                        };
                        if let Some(indices) = self.cells.get(&cell) {
                            result.extend(indices.iter().map(|entry| self.entries[*entry].index));
                        }
                    }
                }
            }
        }
        result.sort_unstable();
        result.dedup();
        result
    }

    /// 记录数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 清空。
    pub fn clear(&mut self) {
        self.cells.clear();
        self.entries.clear();
    }

    fn cell_of(&self, time: f64, position: Vector3) -> GridCell {
        GridCell {
            x: (position[0] / self.cell_size).floor() as i64,
            y: (position[1] / self.cell_size).floor() as i64,
            z: (position[2] / self.cell_size).floor() as i64,
            time: (time / self.time_bucket).floor() as i64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbors_include_adjacent_cells() {
        let mut grid = SpatialGrid::new(100.0, 1.0);
        grid.insert(10, 0.0, [0.0, 0.0, 0.0]);
        grid.insert(20, 0.5, [90.0, 0.0, 0.0]);
        grid.insert(30, 10.0, [10_000.0, 0.0, 0.0]);
        let neighbors = grid.neighbors(0.5, [0.0, 0.0, 0.0]);
        assert!(neighbors.contains(&10));
        assert!(neighbors.contains(&20));
        assert!(!neighbors.contains(&30));
    }

    #[test]
    fn same_entry_is_not_duplicated() {
        let mut grid = SpatialGrid::new(100.0, 1.0);
        grid.insert(1, 0.0, [0.0, 0.0, 0.0]);
        let neighbors = grid.neighbors(0.0, [0.0, 0.0, 0.0]);
        assert_eq!(neighbors, vec![1]);
    }
}
