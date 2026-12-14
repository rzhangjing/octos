//! 稀疏二部图的一对一分配。
//!
//! 候选先按连通分量拆分；小分量用匈牙利，大分量退化为确定性贪心。
//! 这样避免对 1000×1000 的稠密矩阵直接做 `O(n³)`。

use std::collections::HashMap;

/// 一条分配结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AssignmentMatch {
    /// 源/左集合下标。
    pub row: usize,
    /// 融合/右集合下标。
    pub col: usize,
    /// 候选得分。
    pub score: f64,
}

/// 对候选边做一对一分配。
pub fn assign(
    candidates: &[(usize, usize, f64)],
    rows: usize,
    cols: usize,
    min_score: f64,
    max_component: usize,
) -> Vec<AssignmentMatch> {
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let mut cleaned = Vec::with_capacity(candidates.len());
    for &(row, col, score) in candidates {
        if row < rows && col < cols && score.is_finite() && score >= min_score {
            cleaned.push((row, col, score));
        }
    }
    if cleaned.is_empty() {
        return Vec::new();
    }

    let mut dsu = Dsu::new(rows + cols);
    for &(row, col, _) in &cleaned {
        dsu.union(row, rows + col);
    }
    let mut groups: HashMap<usize, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for &(row, col, _) in &cleaned {
        let root = dsu.find(row);
        groups.entry(root).or_default().0.push(row);
        groups.entry(root).or_default().1.push(col);
    }

    let mut matches = Vec::new();
    for (_, (mut group_rows, mut group_cols)) in groups {
        group_rows.sort_unstable();
        group_rows.dedup();
        group_cols.sort_unstable();
        group_cols.dedup();
        let group_candidates: Vec<_> = cleaned
            .iter()
            .copied()
            .filter(|(row, _, _)| group_rows.contains(row))
            .collect();
        if group_rows.len().max(group_cols.len()) > max_component {
            matches.extend(greedy(&group_candidates));
        } else {
            matches.extend(hungarian(&group_rows, &group_cols, &group_candidates));
        }
    }
    matches.sort_by_key(|item| (item.row, item.col));
    matches
}

fn greedy(candidates: &[(usize, usize, f64)]) -> Vec<AssignmentMatch> {
    let mut sorted = candidates.to_vec();
    sorted.sort_by(|left, right| {
        right
            .2
            .partial_cmp(&left.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| (left.0, left.1).cmp(&(right.0, right.1)))
    });
    let mut used_rows = std::collections::HashSet::new();
    let mut used_cols = std::collections::HashSet::new();
    let mut result = Vec::new();
    for (row, col, score) in sorted {
        if !used_rows.contains(&row) && !used_cols.contains(&col) {
            used_rows.insert(row);
            used_cols.insert(col);
            result.push(AssignmentMatch { row, col, score });
        }
    }
    result
}

fn hungarian(
    rows: &[usize],
    cols: &[usize],
    candidates: &[(usize, usize, f64)],
) -> Vec<AssignmentMatch> {
    let n = rows.len().max(cols.len());
    if n == 0 {
        return Vec::new();
    }
    let mut local_rows = HashMap::new();
    let mut local_cols = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        local_rows.insert(*row, index);
    }
    for (index, col) in cols.iter().enumerate() {
        local_cols.insert(*col, index);
    }
    let mut scores = vec![f64::NEG_INFINITY; n * n];
    for &(row, col, score) in candidates {
        if let (Some(&r), Some(&c)) = (local_rows.get(&row), local_cols.get(&col)) {
            scores[r * n + c] = score;
        }
    }
    // 最大化得分等价于最小化负得分；缺失边给大惩罚，dummy 边为 0。
    let penalty = 1e9;
    let mut cost = vec![vec![0.0; n]; n];
    for r in 0..n {
        for c in 0..n {
            let value = scores[r * n + c];
            cost[r][c] = if value.is_finite() { -value } else { penalty };
        }
    }
    let assignment = solve_hungarian(&cost);
    let mut result = Vec::new();
    for (row_local, col_local) in assignment.iter().enumerate() {
        if row_local >= rows.len() || *col_local >= cols.len() {
            continue;
        }
        let score = scores[row_local * n + *col_local];
        if score.is_finite() {
            result.push(AssignmentMatch {
                row: rows[row_local],
                col: cols[*col_local],
                score,
            });
        }
    }
    result
}

fn solve_hungarian(cost: &[Vec<f64>]) -> Vec<usize> {
    let n = cost.len();
    if n == 0 {
        return Vec::new();
    }
    let mut u = vec![0.0; n + 1];
    let mut v = vec![0.0; n + 1];
    let mut p = vec![0usize; n + 1];
    let mut way = vec![0usize; n + 1];
    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0usize;
        let mut minv = vec![f64::INFINITY; n + 1];
        let mut used = vec![false; n + 1];
        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0usize;
            for j in 1..=n {
                if used[j] {
                    continue;
                }
                let current = cost[i0 - 1][j - 1] - u[i0] - v[j];
                if current < minv[j] {
                    minv[j] = current;
                    way[j] = j0;
                }
                if minv[j] < delta {
                    delta = minv[j];
                    j1 = j;
                }
            }
            if !delta.is_finite() {
                break;
            }
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }
    let mut assignment = vec![usize::MAX; n];
    for j in 1..=n {
        if p[j] != 0 {
            assignment[p[j] - 1] = j - 1;
        }
    }
    assignment
}

struct Dsu {
    /// 并查集父节点。
    parent: Vec<usize>,
}

impl Dsu {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
        }
    }

    fn find(&mut self, value: usize) -> usize {
        if self.parent[value] != value {
            let root = self.find(self.parent[value]);
            self.parent[value] = root;
        }
        self.parent[value]
    }

    fn union(&mut self, left: usize, right: usize) {
        let left = self.find(left);
        let right = self.find(right);
        if left != right {
            self.parent[right] = left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_highest_scores_without_conflict() {
        let matches = assign(&[(0, 0, 0.9), (0, 1, 0.8), (1, 0, 0.95)], 2, 2, 0.5, 16);
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().any(|m| m.row == 0 && m.col == 1));
        assert!(matches.iter().any(|m| m.row == 1 && m.col == 0));
    }

    #[test]
    fn min_score_filters_edges() {
        let matches = assign(&[(0, 0, 0.2)], 1, 1, 0.5, 16);
        assert!(matches.is_empty());
    }

    #[test]
    fn disconnected_components_are_independent() {
        let matches = assign(&[(0, 0, 0.9), (1, 1, 0.8)], 2, 2, 0.5, 16);
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn large_component_falls_back_to_greedy() {
        let matches = assign(&[(0, 0, 0.9), (0, 1, 0.8), (1, 0, 0.95)], 2, 2, 0.5, 1);
        assert_eq!(matches.len(), 2);
    }
}
