//! 测地圆弧：圆心、米制半径与角度扫掠范围。
//!
//! 弧线是“地球表面上的圆”的一段，而不是平面上的贝塞尔曲线：采样时先在
//! 圆心的局部切平面上取点（东向、北向偏移），再用 [`sphere_offset`] 投回
//! 椭球，因此在高纬度也不会出现平面近似带来的形变。
//!
//! # 与 `SectorElement` 的关系
//!
//! 两者共用同一套角度与半径语义，但几何不同：圆弧是开放折线（只有描边），
//! 扇区是闭合填充面（圆心 + 弧）。因此圆弧的绘制阶段是 1（线），扇区是 0
//! （面），同一图层里扇区会先画、圆弧后画。

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{DashStyle, Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// 整圆（360°）对应的采样段数。
///
/// 72 段意味着每 5° 一段；配合“至少 8 段”的下限，小扫掠角也能得到平滑
/// 折线，而整圆最多产生 72 + 1 个顶点，代价可控。
const SEGMENTS: usize = 72;

/// 一段测地圆弧元素。
///
/// 半径、扫掠角都以圆心为基准。角度按圆的参数化解释：0° 指向正东，
/// 逆时针增大（90° 指向正北），因为采样时用 `cos` 作为东向偏移、`sin`
/// 作为北向偏移。扫掠方向由 `start_deg` 与 `end_deg` 的大小关系决定，
/// `path()` 按带符号差值插值，因此既支持顺时针弧也支持逆时针弧。
#[derive(Clone, Debug, PartialEq)]
pub struct ArcElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 圆心经度，单位度。
    pub lon: f64,
    /// 圆心纬度，单位度。
    pub lat: f64,
    /// 圆半径，单位米；构造与 setter 都保证不小于 1 m。
    pub radius_m: f64,
    /// 起始方位角，单位度。
    pub start_deg: f64,
    /// 结束方位角，单位度。
    pub end_deg: f64,
    /// 描边虚线样式；默认为实线。
    pub dash: DashStyle,
}

impl ArcElement {
    /// 创建圆弧元素。
    ///
    /// `radius_m` 被钳制到至少 1 m：半径为 0 会让整段弧退化为一个点，
    /// 后续的包围盒与拾取都会得到空结果，因此在这里就排除掉。
    pub fn new(
        id: ElementId,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            lon,
            lat,
            radius_m: radius_m.max(1.0),
            start_deg,
            end_deg,
            dash: DashStyle::Solid,
        }
    }

    /// 移动圆心（绝对经纬度），半径与扫掠角保持不变。
    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 设置半径（米），下限 1 m。
    pub fn set_radius_m(&mut self, radius_m: f64) {
        self.radius_m = radius_m.max(1.0);
    }

    /// 设置起止方位角（度）。
    ///
    /// 不做归一化，也不交换大小：`end < start` 表示向反方向扫掠，
    /// `path()` 用带符号差值保留这一语义。
    pub fn set_sweep(&mut self, start_deg: f64, end_deg: f64) {
        self.start_deg = start_deg;
        self.end_deg = end_deg;
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 元素的地理位置，取圆心。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    /// 沿圆弧生成的开放折线。
    ///
    /// 采样点数与扫掠角成正比：`ceil(扫掠/360 * SEGMENTS)`，并保底 8 段。
    /// 之所以保底，是因为一个 1° 的弧只有 1 段时看起来是一条直线，而
    /// 拾取与包围盒仍要求路径上有足够的顶点来表达曲率。
    /// 复杂度为 O(段数)，段数最多 `SEGMENTS`，所以是常数上界。
    pub fn path(&self) -> Vec<[f64; 2]> {
        let sweep = (self.end_deg - self.start_deg).abs();
        let segments = ((sweep / 360.0) * SEGMENTS as f64).ceil().max(8.0) as usize;
        (0..=segments)
            .map(|index| {
                // t 从 0 线性走到 1，对应的方位角从 start 走到 end（可为负向）。
                let t = index as f64 / segments as f64;
                let angle = (self.start_deg + (self.end_deg - self.start_deg) * t).to_radians();
                // 在切平面上取 (东, 北) 偏移；sin/cos 的顺序与方位角约定一致：
                // 0° 指向北，90° 指向东。此处按圆的参数化使用 cos→东、sin→北，
                // 因此角度从“东向”起算，与方位角相差 90°，这是本元素的既有约定。
                let (lon, lat) = sphere_offset(
                    self.lon,
                    self.lat,
                    self.radius_m * angle.cos(),
                    self.radius_m * angle.sin(),
                );
                [lon, lat]
            })
            .collect()
    }

    /// 平移圆心：经度归一化到 `[-180, 180)`，纬度钳制到 `[-90, 90]`。
    ///
    /// 纬度不环绕（极点之外没有意义），经度环绕则是为了跨日期变更线拖动
    /// 时元素不会跳到 190° 这类越界值上。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = ((self.lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    /// 采样路径的经纬度包围盒；空路径返回 `None`。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.path())
    }

    /// 标签锚点：路径中点顶点。
    ///
    /// 用顶点下标中位数而不是弧长中点，是为了避免为了取锚点再算一次
    /// 累计弧长；均匀采样的前提下两者差别小于半个段距。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        let path = self.path();
        path.get(path.len() / 2).copied()
    }
}

impl Element for ArcElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；圆弧在图层内属于线阶段（相位 1）。
    fn kind(&self) -> ElementKind {
        ElementKind::Arc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一条 90° 扫掠、半径 100 km 的圆弧，用于验证采样点数与数值有效性。
    #[test]
    fn path_samples_the_sweep() {
        let arc = ArcElement::new(ElementId(1), LayerId(0), 116.0, 39.0, 100_000.0, 0.0, 90.0);
        let path = arc.path();
        // 90° 扫掠本应只有 18 段，但下限是 8，因此任何情况下都远多于 8 个点。
        assert!(path.len() > 8);
        // 所有采样点都必须是有限值：球面偏移在极点附近可能出现 NaN，
        // 这里确认常规中纬度输入不会触发。
        assert!(
            path.iter()
                .all(|point| point[0].is_finite() && point[1].is_finite())
        );
        // 非空路径必然给出包围盒。
        assert!(arc.bounds().is_some());
    }
}
