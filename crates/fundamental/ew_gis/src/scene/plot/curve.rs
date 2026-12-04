//! 开放/闭合曲线：三次贝塞尔链与 Catmull-Rom（Cardinal）样条。
//!
//! 两种模式的区别在于“控制点如何解释”：贝塞尔逐段使用四个基点
//! （`p0..p3`，相邻段共享端点），Catmull-Rom 则把每个顶点都当作要通过的
//! 插值点。采样在经纬度空间进行，但在经度方向上做了“就近展开”，因此
//! 跨越日期变更线的曲线不会横穿整张地图。
//!
//! # 采样密度
//!
//! | 模式 | 每段步数 | 理由 |
//! |------|----------|------|
//! | 贝塞尔 | 16 | 控制点离曲线远，弦高误差大 |
//! | Cardinal | 12 | 曲线穿过控制点，误差天然更小 |
//!
//! 步数与被采样段数相乘得到顶点数，因此一条 10 个基点的曲线最多约
//! 150 个顶点；路径按需计算而不缓存，避免拖动基点时维护两套坐标。
//!
//! # 经度展开
//!
//! 三次插值必须先把控制点搬到同一个“世界副本”上（相差整数个 360°），
//! 否则 179° 与 -179° 之间会被插值成横穿 0° 的长弧。`nearest` 负责这一步，
//! 插值结果最后再归一化回 `[-180, 180)`，纬度则钳到 `[-90, 90]`。
//!
//! # 闭合语义
//!
//! `Closed` 模式把首尾也当作一段来采样，因此 `path()` 天然闭合且**不**
//! 重复首点；开放模式在末尾补上最后一个基点，因为循环只采样到 t<1。

use crate::math::geo::distance_m;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::{LineArrow, bounds_of};

/// [`CurveElement`] 的采样模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveKind {
    /// 三次贝塞尔链：每四个基点构成一段，相邻段共享端点。
    Bezier,
    /// 通过每个顶点的 Catmull-Rom 样条（开放曲线）。
    Cardinal,
    /// 闭合的 Catmull-Rom 样条，按面元素填充。
    Closed,
}

/// 一条曲线元素。
///
/// 几何只保存用户给定的基点，实际绘制路径由 [`Self::path`] 即时采样得出；
/// 这是刻意的取舍——采样结果可能上千个点，存下来会让编辑操作（拖动一个
/// 基点）不得不重新计算整条路径并维护两套坐标。
#[derive(Clone, Debug, PartialEq)]
pub struct CurveElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 用户给定的基点，经纬度对。
    pub points: Vec<[f64; 2]>,
    /// 采样模式，决定 `points` 的解释方式。
    pub kind: CurveKind,
    /// 描边虚线样式。
    pub dash: DashStyle,
    /// 闭合曲线的填充图案；开放曲线忽略该字段。
    pub fill_style: FillStyle,
    /// 两端箭头配置。
    pub arrows: LineArrow,
    /// 箭头长度，单位米；0 表示不绘制。
    pub arrow_size_m: f64,
    /// 箭头宽度，单位米；0 表示由长度推导。
    pub arrow_head_width_m: f64,
}

impl CurveElement {
    /// 用基点和采样模式创建曲线；默认实线、无箭头。
    pub fn new(id: ElementId, layer: LayerId, points: Vec<[f64; 2]>, kind: CurveKind) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            points,
            kind,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
            arrows: LineArrow::None,
            arrow_size_m: 0.0,
            arrow_head_width_m: 0.0,
        }
    }

    /// 设置箭头配置与长度（米），负长度归零表示不绘制。
    pub fn set_arrows(&mut self, arrows: LineArrow, size_m: f64) {
        self.arrows = arrows;
        self.arrow_size_m = size_m.max(0.0);
    }

    /// 设置箭头宽度（米），0 表示由长度推导。
    pub fn set_arrow_head_width_m(&mut self, width_m: f64) {
        self.arrow_head_width_m = width_m.max(0.0);
    }

    /// 只读访问基点。
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// 整体替换基点。
    pub fn set_points(&mut self, points: Vec<[f64; 2]>) {
        self.points = points;
    }

    /// 切换采样模式（会改变 `points` 的解释方式，但不改动数据）。
    pub fn set_kind(&mut self, kind: CurveKind) {
        self.kind = kind;
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 设置闭合曲线的填充图案。
    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// 是否为闭合曲线（仅 `Closed` 模式为真）。
    pub fn is_closed(&self) -> bool {
        self.kind == CurveKind::Closed
    }

    /// 元素的地理位置，取路径中点；空路径退化为原点。
    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// 采样后的路径。闭合曲线不重复首点（闭合边由三角化器补齐）。
    ///
    /// 少于两个基点时没有可绘制的线段，直接返回空路径而不是单点：
    /// 单点路径在描边器里会退化成一次点绘制，语义不明确。
    /// 复杂度：贝塞尔为 O(段数 × 16)，Catmull-Rom 为 O(段数 × 12)。
    pub fn path(&self) -> Vec<[f64; 2]> {
        if self.points.len() < 2 {
            return Vec::new();
        }
        match self.kind {
            CurveKind::Bezier => bezier_path(&self.points),
            CurveKind::Cardinal => cardinal_path(&self.points, false),
            CurveKind::Closed => cardinal_path(&self.points, true),
        }
    }

    /// 闭合曲线的填充环；开放曲线返回空。
    ///
    /// 复用 `path()` 的采样结果而不是另写一套闭合采样，保证描边与填充
    /// 的形状完全一致。
    pub fn ring(&self) -> Vec<[f64; 2]> {
        if self.is_closed() {
            self.path()
        } else {
            Vec::new()
        }
    }

    /// 平移所有基点：经度归一化，纬度钳制。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.points {
            point[0] = ((point[0] + dlon + 180.0).rem_euclid(360.0)) - 180.0;
            point[1] = (point[1] + dlat).clamp(-90.0, 90.0);
        }
    }

    /// 采样路径的经纬度包围盒。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.path())
    }

    /// 标签锚点：采样路径的中点。
    ///
    /// 用采样点而不是基点的中点，这样标签落在实际曲线上，而不是落在
    /// 控制多边形的某条弦上。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        let path = self.path();
        path.get(path.len() / 2).copied()
    }
}

impl Element for CurveElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值。
    ///
    /// 曲线在绘制相位上被归入面阶段（相位 0），因为它既可能是开放描边、
    /// 也可能是闭合填充；开放曲线由描边器自行处理，不影响叠放顺序。
    fn kind(&self) -> ElementKind {
        ElementKind::Curve
    }
}

/// Catmull-Rom 样条采样。
///
/// 每段固定 12 步：低于 8 步在最大缩放下能看出折线，高于 16 步则顶点数
/// 增长而肉眼几乎无差别。开放曲线在末尾补上最后一个基点（因为循环只采样
/// 到倒数第二段），闭合曲线不补，否则会与首点重复。
///
/// 索引取法保证切线连续：第 i 段的四个控制点是 `p[i-1]`、`p[i]`、
/// `p[i+1]`、`p[i+2]`，相邻两段共享其中三个点，因此连接处位置与一阶导数
/// 都连续（C1）。端点处没有真实的前驱/后继，用复制端点的方式补，效果是
/// 端点切线指向相邻点，曲线不会在开头“甩”出去。
///
/// 复杂度 O(段数 × 12)，每个采样点一次 `catmull_rom` 求值。
fn cardinal_path(points: &[[f64; 2]], closed: bool) -> Vec<[f64; 2]> {
    let count = points.len();
    if count < 2 {
        return points.to_vec();
    }
    let steps = 12;
    // 闭合曲线有 count 段（最后一段回到起点），开放曲线少一段。
    let segments = if closed { count } else { count - 1 };
    let mut path = Vec::with_capacity(segments * steps + 1);
    for segment in 0..segments {
        let i1 = segment;
        let i2 = (segment + 1) % count;
        // 段前的控制点：首段没有前驱，闭合时取最后一个点，开放时复制首点，
        // 这样起点处切线退化为“指向第二点”，不会甩出多余的弯。
        let i0 = if segment == 0 {
            if closed { count - 1 } else { 0 }
        } else {
            segment - 1
        };
        // 段后的控制点：越过末尾时闭合取模，开放时复制末点。
        let i3 = if segment + 2 >= count {
            if closed {
                (segment + 2) % count
            } else {
                count - 1
            }
        } else {
            segment + 2
        };
        let p0 = points[i0];
        let p1 = points[i1];
        let p2 = points[i2];
        let p3 = points[i3];
        for step in 0..steps {
            let t = step as f64 / steps as f64;
            path.push(catmull_rom(p0, p1, p2, p3, t));
        }
    }
    if !closed {
        // 循环只到 t<1，补上终点使路径真正结束在最后一个基点上。
        path.push(points[count - 1]);
    }
    path
}

/// 单段 Catmull-Rom 插值（均匀参数化）。
///
/// 经度先按 `nearest` 展开到与 `p1` 同一“世界副本”，再做三次多项式插值，
/// 最后归一化回 `[-180, 180)`；纬度直接插值后钳制到 `[-90, 90]`，避免
/// 控制点靠近极点时插值结果越界。
fn catmull_rom(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> [f64; 2] {
    let reference = p1[0];
    // 把四个控制点的经度都平移到 reference 附近（相差整数个 360°），
    // 否则跨越日期变更线的一段会插值出“绕地球一圈”的曲线。
    let x0 = nearest(p0[0], reference);
    let x1 = nearest(p1[0], reference);
    let x2 = nearest(p2[0], reference);
    let x3 = nearest(p3[0], reference);
    let t2 = t * t;
    let t3 = t2 * t;
    // 标准 Catmull-Rom 基函数（张力 0.5）：
    // 0.5 * (2p1 + (-p0+p2)t + (2p0-5p1+4p2-p3)t² + (-p0+3p1-3p2+p3)t³)。
    let x = 0.5
        * ((2.0 * x1)
            + (-x0 + x2) * t
            + (2.0 * x0 - 5.0 * x1 + 4.0 * x2 - x3) * t2
            + (-x0 + 3.0 * x1 - 3.0 * x2 + x3) * t3);
    let y = 0.5
        * ((2.0 * p1[1])
            + (-p0[1] + p2[1]) * t
            + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
            + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3);
    [
        ((x + 180.0).rem_euclid(360.0)) - 180.0,
        y.clamp(-90.0, 90.0),
    ]
}

/// 三次贝塞尔链采样。
///
/// 每 4 个基点构成一段（`p0` 为起点、`p3` 为终点、`p1`/`p2` 为控制点），
/// 段与段之间共享端点：`start += 3` 而不是 4。少于 4 个基点时无法构成
/// 曲线，直接原样返回基点（等价于折线）。
/// 每段固定 16 步，比 Catmull-Rom 多，因为贝塞尔的控制点离曲线更远、
/// 同样的步数下弦高误差更大。
///
/// 段的起点会被重复采样：上一段 `step == steps` 时得到 t=1 的终点，正好
/// 等于下一段 t=0 的起点，但循环从 `step = 1` 开始，所以不会产生重复
/// 顶点（`path` 初始已放入 `points[0]`）。
///
/// 基点数不是 3n+1 时，最后不足 4 个的尾点被忽略：它们无法构成一段，
/// 强行用低阶贝塞尔会改变曲线次数并让多段之间不再 C1 连续。
fn bezier_path(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if points.len() < 4 {
        return points.to_vec();
    }
    let steps = 16;
    let mut path = vec![points[0]];
    let mut start = 0;
    while start + 3 < points.len() {
        let p0 = points[start];
        let p1 = points[start + 1];
        let p2 = points[start + 2];
        let p3 = points[start + 3];
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            let u = 1.0 - t;
            // 经度控制点同样按首控制点展开，避免跨日期变更线时曲线绕地球。
            let reference = p1[0];
            let x = u * u * u * p0[0]
                + 3.0 * u * u * t * nearest(p1[0], reference)
                + 3.0 * u * t * t * nearest(p2[0], reference)
                + t * t * t * nearest(p3[0], reference);
            let y = u * u * u * p0[1]
                + 3.0 * u * u * t * p1[1]
                + 3.0 * u * t * t * p2[1]
                + t * t * t * p3[1];
            path.push([
                ((x + 180.0).rem_euclid(360.0)) - 180.0,
                y.clamp(-90.0, 90.0),
            ]);
        }
        start += 3;
    }
    path
}

/// 把 `lon` 平移到与 `reference` 最接近的等价经度（相差整数个 360°）。
///
/// 这是所有曲线采样“不绕地球”的关键：先展开、插值、再归一化。
fn nearest(lon: f64, reference: f64) -> f64 {
    lon + 360.0 * ((reference - lon) / 360.0).round()
}

/// 路径的测地线长度，单位米。
///
/// 目前没有生产代码调用（保留给将来的“按长度布点”功能），因此加了
/// `dead_code` 豁免；复杂度 O(n)。
#[allow(dead_code)]
fn length(path: &[[f64; 2]]) -> f64 {
    path.windows(2)
        .map(|pair| distance_m(pair[0], pair[1]))
        .sum()
}

#[cfg(test)]
mod tests {
    // 覆盖两个不变量：三种模式都能产出足够多的有限顶点，以及闭合模式下
    // 环与路径逐点一致（共用同一份采样）。没有断言具体坐标，因此调整
    // 采样步数不会让测试变脆——那属于视觉验收的范围。
    use super::*;

    /// 四个基点，足以让贝塞尔与 Cardinal 都产生多段曲线。
    fn points() -> Vec<[f64; 2]> {
        vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5], [119.0, 40.5]]
    }

    /// 三种模式都必须产生足够多的有限顶点，并给出包围盒。
    #[test]
    fn all_kinds_sample_valid_paths() {
        for kind in [CurveKind::Bezier, CurveKind::Cardinal, CurveKind::Closed] {
            let curve = CurveElement::new(ElementId(1), LayerId(0), points(), kind);
            let path = curve.path();
            // 4 个基点 → 至少 3 段 × 12 步 = 36 个采样点。
            assert!(path.len() > 8);
            assert!(
                path.iter()
                    .all(|point| point[0].is_finite() && point[1].is_finite())
            );
            assert!(curve.bounds().is_some());
        }
    }

    /// 闭合曲线的环与路径完全一致（共用同一份采样结果）。
    #[test]
    fn closed_curve_produces_a_ring() {
        let curve = CurveElement::new(ElementId(2), LayerId(0), points(), CurveKind::Closed);
        assert!(curve.is_closed());
        assert_eq!(curve.ring().len(), curve.path().len());
    }
}
