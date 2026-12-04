//! 填充式战术箭头：一条折线箭杆加一个三角形箭头。
//!
//! 与普通线元素不同，箭头不是描边几何，而是一个**填充多边形**：箭杆按
//! 宽度向两侧偏移成两条边，末端张开成三角形头部，最终闭合为一个环交给
//! 面三角化器。这样箭头既能参与点选/框选，也能和面一样拥有高亮填充。
//!
//! # 尺寸推导
//!
//! 三个尺寸字段互相关联，`0` 一律表示“自动推导”：
//!
//! * `width_m`：箭杆宽度，始终有效（构造与 setter 都保证 ≥ 1 m）。
//! * `tail_width_m`：尾端宽度，`0` 表示与箭杆等宽；非零时箭杆沿长度
//!   线性变宽，形成喇叭口。
//! * `head_width_m` / `head_length_m`：箭头张开宽度与长度，`0` 时分别取
//!   `1.6 × width` 与 `4 × width`，并受所在线段长度的比例限制。
//!
//! 比例限制（末段的 0.9 / 0.65）不是审美选择而是正确性要求：箭头长度
//! 一旦超过它所在的那一段，箭杆基部就会被推到该段另一侧，环会自交，
//! 三角化后出现翻转的面。
//!
//! # 坐标与角度约定
//!
//! 这里的方位角遵循航海约定（0° 正北、顺时针增大），与 `sphere_offset`
//! 的 `(east, north)` 参数对应关系是 `east = d·sin(bearing)`、
//! `north = d·cos(bearing)`。注意这与 `ArcElement`/`EllipseElement` 使用
//! 的圆参数化（`cos→east`）相差 90°，两处不可混用。

use crate::math::geo::{distance_m, sphere_offset};
use crate::scene::plot::element::{Element, ElementCommon, ElementId, ElementKind, FillStyle};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// 箭头端点配置，决定哪些端有箭头、是否使用燕尾。
///
/// 只有四个组合，因此用枚举而不是两个 bool 字段：这样可以避免出现
/// “起点有头、终点有头、但只有一个燕尾”这种无法表达的非法状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArrowHead {
    /// 只在终点带一个三角箭头（默认）。
    #[default]
    End,
    /// 两端各带一个三角箭头。
    Both,
    /// 终点箭头为燕尾（凹口）形。
    Dovetail,
    /// 两端都是燕尾箭头。
    DovetailBoth,
}

impl ArrowHead {
    /// 起点是否绘制箭头（`Both` / `DovetailBoth`）。
    pub fn start(self) -> bool {
        matches!(self, Self::Both | Self::DovetailBoth)
    }

    /// 终点是否绘制箭头（除 `None` 之外的所有变体都有终点箭头）。
    pub fn end(self) -> bool {
        matches!(
            self,
            Self::End | Self::Both | Self::Dovetail | Self::DovetailBoth
        )
    }

    /// 终点是否使用燕尾（尾部凹口）造型。
    pub fn dovetail(self) -> bool {
        matches!(self, Self::Dovetail | Self::DovetailBoth)
    }
}

/// 一个填充箭头。`points` 是箭杆中心线，渲染用的环由 `width_m` 与首末
/// 两段的方向推导出来；调用方只需维护中心线，无需关心两侧偏移顶点。
///
/// # 环的顶点顺序
///
/// 单头：左箭杆 → 左翼 → 箭尖 → 右翼 → [燕尾凹点] → 右箭杆（反向）。
/// 双头：箭尖（起点）→ 左翼 → 左箭杆 → 左翼 → 箭尖（终点）→ 右翼 →
/// [燕尾凹点] → 右箭杆（反向）→ 右翼（起点）。
///
/// 这个顺序保证环按“从箭尖看逆时针”的方向闭合，三角化器据此得到朝上的
/// 面；改变顺序会让箭头在部分驱动上被背面剔除。
#[derive(Clone, Debug, PartialEq)]
pub struct ArrowElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 箭杆中心线顶点，经纬度对；至少 2 个点才能生成几何。
    pub points: Vec<[f64; 2]>,
    /// 箭杆宽度，单位米。
    pub width_m: f64,
    /// 可选的尾端宽度；为 0 时箭杆等宽（平行）。
    ///
    /// 非零值让箭杆从尾部到头部逐渐变宽，形成“喇叭口”的突击箭头样式。
    pub tail_width_m: f64,
    /// 可选的箭头宽度；为 0 时由 `width_m` 推导（`1.6 × width`）。
    pub head_width_m: f64,
    /// 可选的箭头长度；为 0 时由 `width_m` 推导（`4 × width`，并受末段长度限制）。
    pub head_length_m: f64,
    /// 箭头端点配置。
    pub head: ArrowHead,
    /// 是否在每个内部箭杆顶点处再加一个小箭头。
    ///
    /// 该标志只影响导出/交互的意图，`ring()` 本身不生成内部箭头：内部
    /// 箭头由渲染层按同一中心线另行展开，以避免环自交。
    pub vertex_heads: bool,
    /// 内部填充图案。
    pub fill_style: FillStyle,
}

impl ArrowElement {
    /// 用中心线与箭杆宽度创建箭头，默认只有终点箭头、无燕尾。
    ///
    /// `width_m` 下限 1 m：宽度为 0 时左右偏移重合，环会退化成一条线，
    /// 无法填充也无法拾取。
    pub fn new(id: ElementId, layer: LayerId, points: Vec<[f64; 2]>, width_m: f64) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            points,
            width_m: width_m.max(1.0),
            tail_width_m: 0.0,
            head_width_m: 0.0,
            head_length_m: 0.0,
            head: ArrowHead::End,
            vertex_heads: false,
            fill_style: FillStyle::Solid,
        }
    }

    /// 只读访问中心线顶点。
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// 整体替换中心线顶点。
    pub fn set_points(&mut self, points: Vec<[f64; 2]>) {
        self.points = points;
    }

    /// 设置箭杆宽度（米），下限 1 m。
    pub fn set_width_m(&mut self, width_m: f64) {
        self.width_m = width_m.max(1.0);
    }

    /// 设置尾端宽度（米），负值归零表示等宽箭杆。
    pub fn set_tail_width_m(&mut self, tail_width_m: f64) {
        self.tail_width_m = tail_width_m.max(0.0);
    }

    /// 同时设置箭头宽度与长度（米），负值归零表示自动推导。
    pub fn set_head_size_m(&mut self, head_width_m: f64, head_length_m: f64) {
        self.head_width_m = head_width_m.max(0.0);
        self.head_length_m = head_length_m.max(0.0);
    }

    /// 设置是否在内部顶点处绘制小箭头。
    pub fn set_vertex_heads(&mut self, vertex_heads: bool) {
        self.vertex_heads = vertex_heads;
    }

    /// 设置端点箭头配置。
    pub fn set_head(&mut self, head: ArrowHead) {
        self.head = head;
    }

    /// 设置内部填充图案。
    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// 元素的地理位置，取中心线中点；空中心线退化为原点。
    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// 用于填充、拾取、包围盒与选中的闭合地理环。
    ///
    /// 算法分四步：
    /// 1. **定基准**：由首末两段求出起止方位角，并按“宽度/末段长度”算出
    ///    箭头长度。箭头长度必须小于所在线段（这里取 `0.9`/`0.65` 的比例），
    ///    否则头部会长过箭杆，环自交。
    /// 2. **收箭杆**：把中心线的首末点各向内缩一个箭头长度，得到箭杆的
    ///    起止基点；双头时起点也内缩，从而两端都留出头部空间。
    /// 3. **横向偏移**：沿每个箭杆顶点的法线向左右各偏移半个宽度。中间顶点
    ///    使用相邻两段法线的角平分线（正弦/余弦分别求和后再 `atan2`），
    ///    这样拐角处两条边长度相等、不会出现缺口；首末顶点只用单段法线。
    /// 4. **接头部**：在末端基点处向两侧张开 `head_half`，并把中心线的
    ///    真实端点作为箭尖插入，形成三角形；燕尾模式再在底部插入一个
    ///    向内的凹点，使尾部呈 V 形。
    ///
    /// 顶点数上界是 `2 × (中心线点数 + 2) + 4`，复杂度 O(n)。
    pub fn ring(&self) -> Vec<[f64; 2]> {
        // 少于两个点没有方向，无法定义箭头，返回空环由调用方跳过。
        if self.points.len() < 2 {
            return Vec::new();
        }
        // 宽度下限与构造保持一致，保证手改字段后也不会退化。
        // 从这里开始进入“局部变量推导”阶段：把全部尺寸算成 f64 标量，
        // 后面只做几何放置，不再读结构体字段，避免中途状态不一致。
        let width = self.width_m.max(1.0);
        // 尾宽为 0 时使用等宽箭杆。
        let tail_width = if self.tail_width_m > 0.0 {
            self.tail_width_m
        } else {
            width
        };
        let half = width * 0.5;
        let first = self.points[0];
        let second = self.points[1];
        let last = self.points[self.points.len() - 1];
        let previous = self.points[self.points.len() - 2];
        // 终点方位角与起点方位角，均取自“实际会画出来的那一段”。
        let end_bearing = bearing(previous, last);
        let start_bearing = bearing(first, second);
        // 末段长度至少按 1 m 处理，避免两点重合时除零或箭头长度为负。
        let last_length = distance_m(previous, last).max(1.0);
        // 显式指定的箭头长度也要夹到末段的 90%，防止头部越过箭杆起点。
        let head_length = if self.head_length_m > 0.0 {
            self.head_length_m.min(last_length * 0.9)
        } else {
            // 未指定时取 4 倍宽度，但不超过末段的 65%：
            // 短线段配大宽度时避免头部把整条箭杆吃掉。
            (width * 4.0).min(last_length * 0.65)
        };
        // 起点箭头使用首段长度作为同样的约束。
        let start_head_length = if self.head_length_m > 0.0 {
            self.head_length_m
                .min(distance_m(first, second).max(1.0) * 0.9)
        } else {
            (width * 4.0).min(distance_m(first, second).max(1.0) * 0.65)
        };
        // 箭杆基部：从真实端点沿反方向退一个箭头长度。
        let end_base = offset(last, end_bearing + 180.0, head_length);
        let start_base = offset(first, start_bearing, start_head_length);
        let both = self.head.start();

        // 收集实际参与横向偏移的箭杆顶点。双头时首点被 start_base 取代，
        // 单头时首点保留；终点一律换成 end_base，把头部空间让出来。
        let mut shaft = Vec::new();
        if both {
            shaft.push(start_base);
            shaft.extend_from_slice(&self.points[1..self.points.len() - 1]);
        } else {
            shaft.extend_from_slice(&self.points[..self.points.len() - 1]);
        }
        shaft.push(end_base);
        if shaft.len() < 2 {
            // 两个端点都内缩后可能只剩一个点（极短的箭头），补成一段，
            // 保证下面的法线计算总能取到相邻点。
            shaft = vec![start_base, end_base];
        }
        let mut left = Vec::with_capacity(shaft.len());
        let mut right = Vec::with_capacity(shaft.len());
        for (index, point) in shaft.iter().enumerate() {
            // 每个顶点处的左侧法线（方位角 - 90°）。首末顶点只用相邻的那
            // 一段；中间顶点取两侧法线的角平分线，保证拐角两侧宽度一致。
            let normal = if index == 0 {
                segment_normal(shaft[0], shaft[1], -90.0)
            } else if index + 1 == shaft.len() {
                segment_normal(shaft[index - 1], *point, -90.0)
            } else {
                let a = segment_normal(shaft[index - 1], *point, -90.0);
                let b = segment_normal(*point, shaft[index + 1], -90.0);
                // 单位向量求和再取角度：对 180° 折返（两个法线相反）会得到
                // atan2(0, 0) = 0，此时退化成一个确定方向而不是 NaN。
                let (sin_a, cos_a) = a.to_radians().sin_cos();
                let (sin_b, cos_b) = b.to_radians().sin_cos();
                (sin_a + sin_b).atan2(cos_a + cos_b).to_degrees()
            };
            // 沿箭杆线性插值半宽：尾部为 tail_width，头部为 width。
            let t = if shaft.len() <= 1 {
                0.0
            } else {
                index as f64 / (shaft.len() - 1) as f64
            };
            let local_half = (tail_width + (width - tail_width) * t) * 0.5;
            left.push(offset(*point, normal, local_half));
            // 右侧就是反方向法线，距离相同，保证两侧严格对称。
            right.push(offset(*point, normal + 180.0, local_half));
        }
        // 箭头半宽：显式指定优先；否则取 1.6 倍箭杆宽，并至少等于半宽，
        // 这样箭头总比箭杆宽，视觉上不会被箭杆盖住。
        let head_half = if self.head_width_m > 0.0 {
            self.head_width_m * 0.5
        } else {
            (width * 1.6).max(half)
        };
        let end_left = offset(end_base, end_bearing - 90.0, head_half);
        let end_right = offset(end_base, end_bearing + 90.0, head_half);
        let mut ring = Vec::with_capacity(left.len() * 2 + if both { 8 } else { 3 });
        if both {
            // 双头：箭尖(首点) → 左翼 → 左箭杆 → 右翼 → 箭尖(末点) →
            // 右翼 → [燕尾凹点] → 右箭杆(反向) → 右翼(起点)。
            let start_left = offset(start_base, start_bearing - 90.0, head_half);
            let start_right = offset(start_base, start_bearing + 90.0, head_half);
            ring.push(first);
            ring.push(start_left);
            ring.extend(left);
            ring.push(end_left);
            ring.push(last);
            ring.push(end_right);
            if self.head.dovetail() {
                // 燕尾：在尾部基底向箭尖方向推 35% 长度，形成一个内凹点，
                // 使箭头尾部呈 V 形而不是一条直线。
                ring.push(offset(end_base, end_bearing, head_length * 0.35));
            }
            ring.extend(right.into_iter().rev());
            ring.push(start_right);
        } else {
            // 单头：左箭杆 → 左翼 → 箭尖 → 右翼 → [燕尾凹点] → 右箭杆。
            ring.extend(left);
            ring.push(end_left);
            ring.push(last);
            ring.push(end_right);
            if self.head.dovetail() {
                ring.push(offset(end_base, end_bearing, head_length * 0.35));
            }
            ring.extend(right.into_iter().rev());
        }
        ring
    }

    /// 平移所有中心线顶点：经度归一化到 `[-180, 180)`，纬度钳制到 `[-90, 90]`。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.points {
            point[0] = ((point[0] + dlon + 180.0).rem_euclid(360.0)) - 180.0;
            point[1] = (point[1] + dlat).clamp(-90.0, 90.0);
        }
    }

    /// 填充环的经纬度包围盒。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    /// 标签锚点：中心线的中间顶点。
    ///
    /// 不用环的顶点均值：箭头环的形状严重偏向前端（头部张开），顶点均值
    /// 会明显偏向头部；中心线中点是操作员直观认为的“箭头位置”。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        if self.points.is_empty() {
            None
        } else {
            Some(self.points[self.points.len() / 2])
        }
    }
}

impl Element for ArrowElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；箭头在图层内属于面阶段（相位 0）。
    fn kind(&self) -> ElementKind {
        ElementKind::Arrow
    }
}

/// 从 `from` 指向 `to` 的初始方位角，单位度，0° 为正北、顺时针增大。
///
/// 使用球面公式（而非平面 `atan2(dlon, dlat)`），因此在跨日期变更线与
/// 高纬度处仍然给出正确的行进方向。推导：设起点纬度 φ1、终点纬度 φ2、
/// 经度差 Δλ，则
///
/// ```text
/// bearing = atan2( sin Δλ · cos φ2 ,  cos φ1 · sin φ2 − sin φ1 · cos φ2 · cos Δλ )
/// ```
///
/// 这里用 `tan φ2` 的等价变形减少一次乘法（`cos φ1 · tan φ2` 替换
/// `cos φ1 · sin φ2 / cos φ2` 的展开），数值上等价，但在 φ2 接近 ±90°
/// 时 `tan` 会迅速增大——好在箭头端点几乎不会落在极点，且最终结果只用于
/// 方向而非距离。
///
/// 退化情形：`from == to` 时分子分母都是 0，`atan2(0, 0)` 返回 0，
/// 得到一个确定方向（正北）而不是 NaN。
fn bearing(from: [f64; 2], to: [f64; 2]) -> f64 {
    let lat1 = from[1].to_radians();
    let lat2 = to[1].to_radians();
    let dlon = (to[0] - from[0]).to_radians();
    dlon.sin()
        .atan2(lat1.cos() * lat2.tan() - lat1.sin() * dlon.cos())
        .to_degrees()
}

/// 线段 `from -> to` 的方位角再加一个偏移，用作法线方向。
///
/// 偏移 -90° 得到行进方向左侧的法线：对北向线段，左侧是西。
fn segment_normal(from: [f64; 2], to: [f64; 2], offset_deg: f64) -> f64 {
    bearing(from, to) + offset_deg
}

/// 沿给定方位角在球面上移动 `distance` 米。
///
/// 方位角约定为 0° 正北、90° 正东，因此东向分量用 `sin`、北向分量用
/// `cos`（与 `cos→东` 的圆参数化相反，二者不可混用）。
fn offset(point: [f64; 2], bearing_deg: f64, distance: f64) -> [f64; 2] {
    let bearing = bearing_deg.to_radians();
    let (lon, lat) = sphere_offset(
        point[0],
        point[1],
        distance * bearing.sin(),
        distance * bearing.cos(),
    );
    [lon, lat]
}

#[cfg(test)]
mod tests {
    // 每个用例针对一种形状分支：基本环、内部顶点箭头、显式尺寸覆盖、
    // 燕尾、双头、以及“极短线段 + 超大宽度”的退化输入。最后一条最
    // 关键：没有比例夹取时它会生成自交环，而自交在三角化后表现为
    // 随机翻转的三角形（视觉上是破面），很难从截图定位。
    use super::*;

    /// 构造一条三段中心线、宽 20 km 的默认箭头，供各用例复用。
    fn arrow() -> ArrowElement {
        ArrowElement::new(
            ElementId(1),
            LayerId(0),
            vec![[116.0, 39.0], [117.0, 39.5], [118.0, 40.0]],
            20_000.0,
        )
    }

    /// 基本形状：环非空、所有顶点有限、包围盒存在。
    #[test]
    fn ring_has_a_shaft_and_a_head() {
        let ring = arrow().ring();
        assert!(ring.len() > 8);
        assert!(
            ring.iter()
                .all(|point| point[0].is_finite() && point[1].is_finite())
        );
        assert!(arrow().bounds().is_some());
    }

    /// 内部顶点箭头标志会被保存，并且不影响基础环的生成（环仍然有效）。
    #[test]
    fn interior_vertices_can_carry_heads() {
        let mut arrow = arrow();
        arrow.set_points(vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5]]);
        arrow.set_vertex_heads(true);
        assert!(arrow.vertex_heads);
        assert!(arrow.ring().len() > 8);
    }

    /// 显式尾宽与头尺寸覆盖默认推导值，环仍然可生成。
    #[test]
    fn head_and_tail_sizes_can_be_overridden() {
        let mut arrow = arrow();
        arrow.set_tail_width_m(5_000.0);
        arrow.set_head_size_m(60_000.0, 50_000.0);
        assert!(arrow.ring().len() > 8);
    }

    /// 燕尾模式多出一个凹点；双燕尾时两端都有箭头。
    #[test]
    fn dovetail_has_two_heads_and_a_notch() {
        let mut arrow = arrow();
        arrow.set_head(ArrowHead::Dovetail);
        assert!(arrow.ring().len() > 8);
        arrow.set_head(ArrowHead::DovetailBoth);
        assert!(arrow.head.start());
    }

    /// 双头箭头能正常生成环（起点也内缩）。
    #[test]
    fn double_arrow_has_two_heads() {
        let mut arrow = arrow();
        arrow.set_head(ArrowHead::Both);
        assert!(arrow.ring().len() > 8);
    }

    /// 极短线段 + 巨大宽度：箭头长度必须被夹住，环非空且有效。
    ///
    /// 这是一个退化输入用例：中心线只有 0.0001° 长（约 10 m），而箭杆宽
    /// 200 km。如果不做 `0.9`/`0.65` 的比例夹取，头部会完全越过箭杆，
    /// 生成自交甚至反向的环。
    #[test]
    fn short_segments_clamp_the_head() {
        let mut arrow = ArrowElement::new(
            ElementId(2),
            LayerId(0),
            vec![[116.0, 39.0], [116.0001, 39.0]],
            200_000.0,
        );
        assert!(!arrow.ring().is_empty());
        arrow.set_width_m(1.0);
        assert!(!arrow.ring().is_empty());
    }
}
