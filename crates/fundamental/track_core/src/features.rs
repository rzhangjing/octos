//! 成对候选边的固定维特征。
//!
//! 只使用时间、位置、速度、门限结果和源关系，不依赖航迹质量、
//! 分类和呼号等扩展属性。

/// 一条候选边 `(a,b)` 的特征。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PairFeatures {
    /// CI 马氏距离平方。
    pub d2_ci: f64,
    /// CI 协方差行列式的对数。
    pub logdet_ci: f64,
    /// 门限比 `d2_ci / gate`。
    pub gate_ratio: f64,
    /// 归一化位置差模长。
    pub position_delta: f64,
    /// 归一化速度差模长。
    pub velocity_delta: f64,
    /// 航向差，弧度。
    pub heading_delta: f64,
    /// 速度差模长。
    pub speed_delta: f64,
    /// 时间差。
    pub time_gap: f64,
    /// 关键帧形状距离。
    pub shape_distance: f64,
    /// 源重叠，跨源为 0。
    pub source_overlap: f64,
    /// 局部航迹密度。
    pub local_density: f64,
    /// 当前轮候选数量。
    pub candidate_count: f64,
}

impl PairFeatures {
    /// 固定特征维数。
    pub const DIMENSIONS: usize = 12;

    /// 特征名，顺序与 `to_vec` 一致。
    pub const NAMES: [&'static str; Self::DIMENSIONS] = [
        "d2_ci",
        "logdet_ci",
        "gate_ratio",
        "position_delta",
        "velocity_delta",
        "heading_delta",
        "speed_delta",
        "time_gap",
        "shape_distance",
        "source_overlap",
        "local_density",
        "candidate_count",
    ];

    /// 按固定顺序输出向量。
    pub fn to_vec(self) -> [f64; Self::DIMENSIONS] {
        [
            self.d2_ci,
            self.logdet_ci,
            self.gate_ratio,
            self.position_delta,
            self.velocity_delta,
            self.heading_delta,
            self.speed_delta,
            self.time_gap,
            self.shape_distance,
            self.source_overlap,
            self.local_density,
            self.candidate_count,
        ]
    }
}
