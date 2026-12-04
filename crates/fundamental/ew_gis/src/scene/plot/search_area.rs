//! 战术搜索/集簇区：多边形、平行走廊、扇区与圆。
//!
//! 四种形态共用同一个元素类型，因为它们在业务上表达同一类东西（“搜索
//! 范围”），只是几何构造不同。把形态做成枚举而不是四个元素类型，可以让
//! 同一个元素在编辑过程中切换形态（例如从多边形改成走廊）而不必换 id、
//! 丢图层归属或丢标签。
//!
//! # 四种形态的几何来源
//!
//! | 形态 | 输入 | 环的构造 |
//! |------|------|----------|
//! | 多边形 | 顶点列表 | 直接使用，不做重排 |
//! | 走廊 | 中心线 + 宽度 | 左右各偏移半宽，右侧反序拼接 |
//! | 扇区 | 圆心、半径、起止角 | 圆心 + 按扫掠角采样的弧点 |
//! | 集簇 | 圆心、半径 | 固定 72 段的整圆 |
//!
//! # 参数语义
//!
//! 所有长度都是米，所有角度都是度，角度按圆的参数化解释（0° 指东、
//! 逆时针增大），与 `ArcElement` / `SectorElement` 保持一致。半径与宽度
//! 在构造和 setter 中都被钳到至少 1 m：零尺寸的环无法三角化，也无法
//! 拾取。
//!
//! # 不变量
//!
//! * `ring()` 返回的顶点序列隐式闭合，不重复首点（整圆扇区尤其如此）。
//! * 顶点都是有限值：球面偏移在极点附近可能退化，采样阶段不做额外钳制，
//!   由 `sphere_offset` 自身的纬度处理保证。
//! * 只有多边形与走廊有“控制点”；扇区/集簇通过参数编辑。
//!
//! # 复杂度与拾取
//!
//! `ring()` 的复杂度：多边形 O(n)（拷贝）、走廊 O(n)（两次偏移）、扇区
//! O(段数 ≤ 73)、集簇 O(72)。拾取阶段会把环投影到屏幕再做点在多边形内
//! 判定，因此顶点数直接决定命中测试成本；这也是扇区/集簇固定采样、
//! 不随缩放变化的原因。
//!
//! 与 `SectorElement` 存在功能重叠（后者是独立的扇区元素类型）。保留两者
//! 是因为：`SectorElement` 出现在“基本图形”里、交互简单；`SearchArea`
//! 出现在“战术标绘”里、可在四种形态间切换。二者共享同一套角度与球面
//! 采样约定，视觉上一致。
//!
//! # 编辑语义
//!
//! | 形态 | 拖动整个元素 | 拖动顶点 | 参数面板 |
//! |------|--------------|----------|----------|
//! | 多边形 | 平移全部顶点 | 支持（`control_points`） | 无 |
//! | 走廊 | 平移中心线 | 支持（`control_points`） | 宽度 |
//! | 扇区 | 平移圆心 | 不支持 | 半径、起止角 |
//! | 集簇 | 平移圆心 | 不支持 | 半径 |
//!
//! “拖动整个元素”统一走 `translate`，因此跨日期变更线时坐标仍然规范；
//! “拖动顶点”由编辑层改写控制点后调用 `set_control_points` 回写，本类型
//! 不做逐点校验（与 `AreaElement` 的 `move_vertex` 不同，那里有下标检查）。

use crate::math::geo::{distance_m, sphere_offset};
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// 搜索区的几何形态。
///
/// 每个变体自带所需的几何数据，因此 `SearchAreaElement` 的大小不固定；
/// 但所有变体都能在 O(n) 时间内产出一个闭合环。
///
/// 为什么用“数据枚举”而不是 `Box<dyn Shape>`：形态只有四种、且在切换时
/// 需要整体替换数据，枚举让 `Clone`/`PartialEq` 直接可用（文档快照、
/// 撤销重做都依赖它们），也避免动态分派与堆分配。代价是 `Element` 的
/// 大小由最大变体决定，对几十个元素量级的文档可以忽略。
#[derive(Clone, Debug, PartialEq)]
pub enum SearchAreaKind {
    /// 用户手绘的多边形，直接使用给定顶点作为环。
    Polygon(
        /// 环顶点，经纬度对，隐式闭合。
        Vec<[f64; 2]>,
    ),
    /// 以折线为中心线、向两侧各扩 `width_m / 2` 的平行走廊。
    Parallel {
        /// 走廊中心线顶点，经纬度对。
        points: Vec<[f64; 2]>,
        /// 走廊总宽度，单位米。
        width_m: f64,
    },
    /// 以某点为圆心、按角度范围张开的扇区。
    Sector {
        /// 圆心经度，单位度。
        lon: f64,
        /// 圆心纬度，单位度。
        lat: f64,
        /// 半径，单位米。
        radius_m: f64,
        /// 起始角，单位度。
        start_deg: f64,
        /// 结束角，单位度。
        end_deg: f64,
    },
    /// 以某点为圆心的集簇圆。
    Cluster {
        /// 圆心经度，单位度。
        lon: f64,
        /// 圆心纬度，单位度。
        lat: f64,
        /// 半径，单位米。
        radius_m: f64,
    },
}

impl SearchAreaKind {
    /// 直接使用给定顶点作为多边形。
    ///
    /// 不裁剪、不重排顶点：手绘的环绕方向由用户决定，三角化器依赖
    /// 环绕方向判断内外，因此这里保持原样。
    pub fn polygon(points: Vec<[f64; 2]>) -> Self {
        Self::Polygon(points)
    }

    /// 由中心线构造平行走廊，宽度下限 1 m。
    pub fn parallel(points: Vec<[f64; 2]>, width_m: f64) -> Self {
        Self::Parallel {
            points,
            width_m: width_m.max(1.0),
        }
    }

    /// 构造扇区，半径下限 1 m。
    pub fn sector(lon: f64, lat: f64, radius_m: f64, start_deg: f64, end_deg: f64) -> Self {
        Self::Sector {
            lon,
            lat,
            radius_m: radius_m.max(1.0),
            start_deg,
            end_deg,
        }
    }

    /// 构造集簇圆，半径下限 1 m。
    pub fn cluster(lon: f64, lat: f64, radius_m: f64) -> Self {
        Self::Cluster {
            lon,
            lat,
            radius_m: radius_m.max(1.0),
        }
    }
}

/// 一个战术搜索区元素。
///
/// `kind` 既描述形状也携带全部几何参数，因此不存在“半径字段但形状是多边形”
/// 这类无效组合；需要读取某个形状特有的量时，只能通过对应的 `set_*`
/// 方法或直接匹配 `kind`。
///
/// 样式（`dash`/`fill_style`）与形状无关，切换形态时保留：这样把多边形
/// 改成扇区不会意外丢掉“虚线 + 交叉线”的语义（例如“疑似区域”）。
#[derive(Clone, Debug, PartialEq)]
pub struct SearchAreaElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 几何形态及其参数。
    pub kind: SearchAreaKind,
    /// 描边虚线样式。
    pub dash: DashStyle,
    /// 内部填充图案。
    pub fill_style: FillStyle,
}

impl SearchAreaElement {
    /// 用给定形态创建搜索区元素；默认实线、实心填充。
    pub fn new(id: ElementId, layer: LayerId, kind: SearchAreaKind) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            kind,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
        }
    }

    /// 切换几何形态；旧形态的数据被整体替换。
    ///
    /// 不保留旧数据：四种形态的参数互不兼容（中心线 vs 圆心+半径），
    /// 强行迁移只会产生“看起来像但语义错”的结果。调用方若需要保留，
    /// 应在切换前自行保存 `kind` 的克隆。
    pub fn set_kind(&mut self, kind: SearchAreaKind) {
        self.kind = kind;
    }

    /// 移动扇区/集簇的圆心。其他形态返回 `false`（多边形与走廊由顶点
    /// 列表决定位置，不能用单个“圆心”表达）。
    pub fn set_center(&mut self, lon: f64, lat: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Sector {
                lon: center_lon,
                lat: center_lat,
                ..
            }
            | SearchAreaKind::Cluster {
                lon: center_lon,
                lat: center_lat,
                ..
            } => {
                *center_lon = lon;
                *center_lat = lat;
                true
            }
            _ => false,
        }
    }

    /// 设置扇区/集簇半径，钳制到至少 1 m；其他形态返回 `false`。
    ///
    /// 走廊的“宽度”不是半径，因此不走这里，而是
    /// [`Self::set_parallel_width`]；多边形没有尺寸参数。这个区分让
    /// “调整尺寸”的 UI 能够按形态给出正确的滑杆单位（半径/宽度）。
    pub fn set_radius_m(&mut self, radius_m: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Sector {
                radius_m: value, ..
            }
            | SearchAreaKind::Cluster {
                radius_m: value, ..
            } => {
                *value = radius_m.max(1.0);
                true
            }
            _ => false,
        }
    }

    /// 设置扇区起止角（度）；其他形态返回 `false`。
    ///
    /// 扫掠角 ≥ 359.999° 时整圆：`ring()` 不插圆心，因此“360° 扇区”与
    /// “集簇圆”的几何完全一致，区别只在参数面板显示哪些控件。
    pub fn set_sweep(&mut self, start_deg: f64, end_deg: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Sector {
                start_deg: start,
                end_deg: end,
                ..
            } => {
                *start = start_deg;
                *end = end_deg;
                true
            }
            _ => false,
        }
    }

    /// 设置走廊宽度（米），钳制到至少 1 m；其他形态返回 `false`。
    pub fn set_parallel_width(&mut self, width_m: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Parallel { width_m: value, .. } => {
                *value = width_m.max(1.0);
                true
            }
            _ => false,
        }
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 设置内部填充图案。
    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// 元素的地理位置，取标签锚点；无锚点时退化为原点。
    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// 闭合的地理环，用于填充、拾取与包围盒。
    ///
    /// 四种形态的分支：
    /// - 多边形：直接返回顶点（复制一次，调用方可以自由修改）。
    /// - 走廊：调用 `corridor` 生成左右两条边。
    /// - 扇区：非整圆时先放圆心，再按扫掠角采样弧点；整圆时省略圆心，
    ///   并在最后一个采样点上 `break`（否则首尾点重复）。
    /// - 集簇：固定 72 段的整圆。
    ///
    /// 扇区段数按扫掠比例计算并保底 8 段，整圆最多 73 个顶点，因此
    /// 复杂度有常数上界。
    ///
    /// 注意返回值是“环的顶点”而不是三角形：三角化由渲染层按环绕方向完成，
    /// 因此这里对顶点顺序的唯一要求是首尾相邻、整体不自交。
    pub fn ring(&self) -> Vec<[f64; 2]> {
        match &self.kind {
            SearchAreaKind::Polygon(points) => points.clone(),
            SearchAreaKind::Parallel { points, width_m } => corridor(points, *width_m),
            SearchAreaKind::Sector {
                lon,
                lat,
                radius_m,
                start_deg,
                end_deg,
            } => {
                let sweep = (end_deg - start_deg).abs();
                // 与 SectorElement 一致的容差：接近 360° 即视为整圆，
                // 避免浮点误差导致整圆多出圆心顶点。
                let full = sweep >= 359.999;
                // 段数 = 扫掠占比 × 72，保底 8：小角度扇区若只有 2~3 段，
                // 弧线在最大缩放下会明显呈折线。
                let segments = ((sweep / 360.0) * 72.0).ceil().max(8.0) as usize;
                let mut ring = Vec::with_capacity(segments + 2);
                if !full {
                    // 扇形：圆心 + 弧，两条半径由环的闭合边隐式给出。
                    // 圆心必须是第一个点，否则三角化会把扇形当成环带。
                    ring.push([*lon, *lat]);
                }
                for index in 0..=segments {
                    let t = index as f64 / segments as f64;
                    let angle = (start_deg + (end_deg - start_deg) * t).to_radians();
                    let (x, y) =
                        sphere_offset(*lon, *lat, radius_m * angle.cos(), radius_m * angle.sin());
                    // 整圆时 0 与 segments 是同一个点，跳过最后一个。
                    if full && index == segments {
                        break;
                    }
                    ring.push([x, y]);
                }
                ring
            }
            SearchAreaKind::Cluster { lon, lat, radius_m } => (0..72)
                .map(|index| {
                    let angle = std::f64::consts::TAU * index as f64 / 72.0;
                    let (x, y) =
                        sphere_offset(*lon, *lat, radius_m * angle.cos(), radius_m * angle.sin());
                    [x, y]
                })
                .collect(),
        }
    }

    /// 平移整个搜索区：经度归一化、纬度钳制。
    ///
    /// 多边形与走廊平移每个顶点；扇区与集簇只平移圆心（半径与角度是
    /// 相对量，不随平移改变）。
    ///
    /// 没有复用 `line.rs` 的 `translate`：那里对单个顶点做的是“直接相加、
    /// 不归一化”，而搜索区需要在跨日期变更线拖动时保持坐标规范。两种
    /// 语义各有用途，因此各自实现而不是抽公共函数。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        /// 把单个顶点按增量平移并归一化。
        fn shift(point: &mut [f64; 2], dlon: f64, dlat: f64) {
            point[0] = ((point[0] + dlon + 180.0).rem_euclid(360.0)) - 180.0;
            point[1] = (point[1] + dlat).clamp(-90.0, 90.0);
        }
        match &mut self.kind {
            SearchAreaKind::Polygon(points) => {
                for point in points {
                    shift(point, dlon, dlat);
                }
            }
            SearchAreaKind::Parallel { points, .. } => {
                for point in points {
                    shift(point, dlon, dlat);
                }
            }
            SearchAreaKind::Sector { lon, lat, .. } | SearchAreaKind::Cluster { lon, lat, .. } => {
                *lon = ((*lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
                *lat = (*lat + dlat).clamp(-90.0, 90.0);
            }
        }
    }

    /// 环的经纬度包围盒。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    /// 标签锚点：多边形/走廊取中心线中点，扇区/集簇取圆心。
    ///
    /// 走廊的环是“左侧边 + 反向右侧边”，其顶点均值会落在中心线上，
    /// 但直接用中心线中点更便宜，也更稳定（不随宽度变化而漂移）。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        match &self.kind {
            SearchAreaKind::Polygon(points) | SearchAreaKind::Parallel { points, .. } => {
                if points.is_empty() {
                    None
                } else {
                    Some(points[points.len() / 2])
                }
            }
            SearchAreaKind::Sector { lon, lat, .. } | SearchAreaKind::Cluster { lon, lat, .. } => {
                Some([*lon, *lat])
            }
        }
    }

    /// 可用于拖拽/编辑的控制点：只有多边形与走廊有（返回其中心线）。
    ///
    /// 扇区/集簇没有逐点控制手柄，编辑通过半径与角度参数完成，因此返回
    /// `None` 让编辑层隐藏控制点。
    ///
    /// 返回的是借用而非拷贝：拖动过程中每帧都要读取，拷贝整条中心线会
    /// 产生不必要的分配。调用方只读，修改必须走 `set_control_points`。
    pub fn control_points(&self) -> Option<&[[f64; 2]]> {
        match &self.kind {
            SearchAreaKind::Polygon(points) | SearchAreaKind::Parallel { points, .. } => {
                Some(points)
            }
            _ => None,
        }
    }

    /// 替换控制点；对扇区/集簇是空操作。
    ///
    /// 保留空操作而不是返回 `false`，是因为调用方通常在一次拖拽结束时
    /// 无条件回写控制点，返回值也没有可用的补救动作。
    pub fn set_control_points(&mut self, points: Vec<[f64; 2]>) {
        match &mut self.kind {
            SearchAreaKind::Polygon(existing) => *existing = points,
            SearchAreaKind::Parallel {
                points: existing, ..
            } => *existing = points,
            _ => {}
        }
    }
}

impl Element for SearchAreaElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；搜索区在图层内属于面阶段（相位 0）。
    fn kind(&self) -> ElementKind {
        ElementKind::SearchArea
    }
}

/// 把中心线扩成闭合走廊环。
///
/// 对每个中心线顶点求“左侧法线”方向，向两侧各偏移半宽，得到左边与右边
/// 两条折线，再把右边反序接在左边后面，形成一个闭合环。中间顶点使用
/// 相邻两段法线的角平分线（正弦/余弦求和后 `atan2`），这样拐角外侧的
/// 两条边等宽、不会出现缺口。
///
/// 顶点数恰为 `2 × 中心线点数`；中心线少于 2 点时没有方向，原样返回。
///
/// 退化情形：两段方向正好相反（掉头）时两个法线也相反，求和为零向量，
/// `atan2(0, 0)` 返回 0 —— 得到一个确定但任意方向，走廊在该点会收窄成
/// 一条斜边。这比产生 NaN 更好，且掉头走廊本身没有合理的几何定义。
fn corridor(points: &[[f64; 2]], width_m: f64) -> Vec<[f64; 2]> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let half = width_m.max(1.0) * 0.5;
    let mut left = Vec::with_capacity(points.len());
    let mut right = Vec::with_capacity(points.len());
    for index in 0..points.len() {
        // 左侧法线 = 行进方位角 - 90°；首末顶点只用唯一可用的那一段。
        let normal = if index == 0 {
            bearing(points[0], points[1]) - 90.0
        } else if index + 1 == points.len() {
            bearing(points[index - 1], points[index]) - 90.0
        } else {
            let a = bearing(points[index - 1], points[index]) - 90.0;
            let b = bearing(points[index], points[index + 1]) - 90.0;
            (a.to_radians().sin() + b.to_radians().sin())
                .atan2(a.to_radians().cos() + b.to_radians().cos())
                .to_degrees()
        };
        let (sin, cos) = normal.to_radians().sin_cos();
        left.push(offset(points[index], sin, cos, half));
        // 右侧就是同一法线的反方向，保证左右严格对称。
        right.push(offset(points[index], -sin, -cos, half));
    }
    left.extend(right.into_iter().rev());
    left
}

/// 从 `from` 指向 `to` 的初始方位角，单位度，0° 正北、顺时针增大。
///
/// 球面公式；跨日期变更线与高纬度都成立。与 `arrow.rs` 中的同名函数
/// 实现相同但各自私有：两者都在各自的几何构造里使用，合并成一个公共
/// 工具函数会迫使 `arrow` 与 `search_area` 相互依赖，代价大于几行重复。
///
/// 退化情形（两点重合）返回 0（正北），因为 `atan2(0, 0)` 返回 0。
fn bearing(from: [f64; 2], to: [f64; 2]) -> f64 {
    let lat1 = from[1].to_radians();
    let lat2 = to[1].to_radians();
    let dlon = (to[0] - from[0]).to_radians();
    dlon.sin()
        .atan2(lat1.cos() * lat2.tan() - lat1.sin() * dlon.cos())
        .to_degrees()
}

/// 沿已分解的法线方向（`sin` 为东向分量、`cos` 为北向分量）移动
/// `distance` 米。
///
/// 与按方位角偏移的区别：这里传入的是单位向量的分量，省去一次三角函数；
/// 调用方必须自行保证 `sin² + cos² ≈ 1`。
fn offset(point: [f64; 2], sin: f64, cos: f64, distance: f64) -> [f64; 2] {
    let (lon, lat) = sphere_offset(point[0], point[1], distance * sin, distance * cos);
    [lon, lat]
}

/// 中心线的测地线总长度，单位米。
///
/// 当前没有生产代码调用（留给“按长度布点/等距标注”），因此豁免
/// `dead_code`；复杂度 O(n)。
#[allow(dead_code)]
fn corridor_length(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|pair| distance_m(pair[0], pair[1]))
        .sum()
}

#[cfg(test)]
mod tests {
    // 覆盖两件事：四类 setter 的分派正确（扇区/集簇/走廊各自生效），以及
    // 四种形态都能产出非空、有限、带包围盒的环。后者是渲染前的最后一道
    // 保险——环为空会让元素静默消失，而不仅是不好看。
    use super::*;

    /// 测试用的参考中心点（北京附近）。
    fn center() -> [f64; 2] {
        [116.0, 39.0]
    }

    /// 扇区/集簇/走廊的 setter 都能成功，并写回对应参数。
    #[test]
    fn setters_update_sector_cluster_and_corridor() {
        let mut sector = SearchAreaElement::new(
            ElementId(1),
            LayerId(0),
            SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
        );
        assert!(sector.set_center(117.0, 40.0));
        assert!(sector.set_radius_m(50_000.0));
        assert!(sector.set_sweep(10.0, 80.0));
        assert!(sector.position()[0] == 117.0);

        let mut cluster = SearchAreaElement::new(
            ElementId(2),
            LayerId(0),
            SearchAreaKind::cluster(116.0, 39.0, 10_000.0),
        );
        assert!(cluster.set_center(118.0, 41.0));
        assert!(cluster.set_radius_m(20_000.0));

        let mut parallel = SearchAreaElement::new(
            ElementId(3),
            LayerId(0),
            SearchAreaKind::parallel(vec![[0.0, 0.0], [1.0, 1.0]], 10_000.0),
        );
        assert!(parallel.set_parallel_width(30_000.0));
    }

    /// 四种形态都能产出非空、有限、带包围盒的环。
    #[test]
    fn every_kind_produces_a_ring() {
        let kinds = [
            SearchAreaKind::polygon(vec![[116.0, 39.0], [117.0, 39.0], [117.0, 40.0]]),
            SearchAreaKind::parallel(vec![[116.0, 39.0], [117.0, 40.0]], 20_000.0),
            SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
            SearchAreaKind::cluster(116.0, 39.0, 50_000.0),
        ];
        for kind in kinds {
            let area = SearchAreaElement::new(ElementId(1), LayerId(0), kind);
            assert!(!area.ring().is_empty());
            assert!(area.bounds().is_some());
            assert!(
                area.ring()
                    .iter()
                    .all(|point| point[0].is_finite() && point[1].is_finite())
            );
        }
        let _ = center();
    }
}
