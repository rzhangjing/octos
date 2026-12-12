//! 距离环元素：以某个经纬度为中心的一组等距同心环、30° 辐射线与轴向刻度。
//!
//! 这是“雷达距离圈”的标绘化：中心固定在地理点上，环半径按米制步长递增，
//! 环的几何走 `sphere_offset` 投回椭球，因此在地球模式下贴合曲率，在平面
//! 模式下退化为正圆。
//!
//! 与 [`SectorElement`](crate::scene::plot::SectorElement) 的区别：扇区是单个
//! 填充面，本元素是一组**描边**（环、辐射线、刻度），没有填充，也不参与
//! 面三角化。环的明暗交替由渲染阶段按索引决定，元素本身只描述几何。

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{DashStyle, Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;
use crate::scene::plot::normalize_lon;

/// 距离环元素。
#[derive(Clone, Debug, PartialEq)]
pub struct RangeRingsElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 中心经度，单位度。
    pub lon: f64,
    /// 中心纬度，单位度。
    pub lat: f64,
    /// 环间距，单位米；下限 1 m。
    pub step_m: f64,
    /// 环数（1..=16）。
    pub count: usize,
    /// 辐射线间隔，单位度（默认 30°）。
    pub radial_step_deg: f64,
    /// 辐射线的虚线样式。
    pub dash: DashStyle,
}

/// 单圈环的角向分段数：256 段在 500 km 半径下弦高约 0.2 m，足够贴合。
const RING_SEGMENTS: usize = 256;
/// 辐射线沿半径的最大采样间隔（米），与地球网格的 `MAX_CHORD_M` 同量级。
const SPOKE_SAMPLE_M: f64 = 40_000.0;

impl RangeRingsElement {
    /// 创建距离环元素。`step_m` 至少 1 m，`count` 被夹到 1..=16。
    pub fn new(
        id: ElementId,
        layer: LayerId,
        lon: f64,
        lat: f64,
        step_m: f64,
        count: usize,
    ) -> Self {
        let mut common = ElementCommon::new(id, layer);
        // 默认琥珀色 + 深色描边：浅色底图与深色底图上都能看清。
        common.style.stroke = [1.0, 0.78, 0.32, 1.0];
        common.style.stroke_px = 1.6;
        Self {
            common,
            lon,
            lat,
            step_m: step_m.max(1.0),
            count: count.clamp(1, 16),
            radial_step_deg: 30.0,
            dash: DashStyle::Dashed {
                dash_m: 3_000.0,
                gap_m: 6_000.0,
            },
        }
    }

    /// 最外环半径（米）。
    pub fn outer_radius_m(&self) -> f64 {
        self.step_m * self.count as f64
    }

    /// 设置环间距（米），下限 1 m。
    pub fn set_step_m(&mut self, step_m: f64) {
        self.step_m = step_m.max(1.0);
    }

    /// 设置环数，夹到 1..=16。
    pub fn set_count(&mut self, count: usize) {
        self.count = count.clamp(1, 16);
    }

    /// 设置辐射线间隔（度），夹到 5..=90。
    pub fn set_radial_step_deg(&mut self, deg: f64) {
        self.radial_step_deg = deg.clamp(5.0, 90.0);
    }

    /// 元素的锚点（中心）。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    /// 平移中心：经度归一化，纬度钳制。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = normalize_lon(self.lon + dlon);
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    /// 每一圈的闭合经纬度环（由内到外）。
    pub fn rings(&self) -> Vec<Vec<[f64; 2]>> {
        let mut out = Vec::with_capacity(self.count);
        for k in 1..=self.count {
            let radius = self.step_m * k as f64;
            let mut ring = Vec::with_capacity(RING_SEGMENTS + 1);
            for i in 0..RING_SEGMENTS {
                let az = std::f64::consts::TAU * i as f64 / RING_SEGMENTS as f64;
                let (lon, lat) = sphere_offset(self.lon, self.lat, radius * az.sin(), radius * az.cos());
                ring.push([lon, lat]);
            }
            // 显式闭合，避免渲染阶段依赖首尾自动相连。
            ring.push(ring[0]);
            out.push(ring);
        }
        out
    }

    /// 辐射线：从中心到最外环，按方位角均匀分布。
    pub fn spokes(&self) -> Vec<Vec<[f64; 2]>> {
        let step_deg = if self.radial_step_deg <= 0.0 {
            30.0
        } else {
            self.radial_step_deg
        };
        let outer = self.outer_radius_m();
        let samples = ((outer / SPOKE_SAMPLE_M).ceil() as usize).max(2);
        let mut out = Vec::new();
        let mut az = 0.0_f64;
        while az < 360.0 {
            let rad = az.to_radians();
            let (dx, dy) = (rad.sin(), rad.cos());
            let mut line = Vec::with_capacity(samples + 1);
            for i in 0..=samples {
                let d = outer * i as f64 / samples as f64;
                let (lon, lat) = sphere_offset(self.lon, self.lat, d * dx, d * dy);
                line.push([lon, lat]);
            }
            out.push(line);
            az += step_deg;
        }
        out
    }

    /// 轴向刻度：在水平/垂直轴的每个环交点处，画一段垂直于轴的短刻度。
    ///
    /// 刻度长度取环间距的 1/20，这样它随着环距缩放，视觉上始终是“小刻度”。
    pub fn ticks(&self) -> Vec<[[f64; 2]; 2]> {
        let len = (self.step_m / 20.0).max(1.0);
        let mut out = Vec::with_capacity(self.count * 4);
        for k in 1..=self.count {
            let r = self.step_m * k as f64;
            // 水平轴（东/西）：刻度沿南北方向。
            for sx in [1.0, -1.0] {
                let (lon_a, lat_a) = sphere_offset(self.lon, self.lat, sx * r, -len);
                let (lon_b, lat_b) = sphere_offset(self.lon, self.lat, sx * r, len);
                out.push([[lon_a, lat_a], [lon_b, lat_b]]);
            }
            // 垂直轴（南/北）：刻度沿东西方向。
            for sy in [1.0, -1.0] {
                let (lon_a, lat_a) = sphere_offset(self.lon, self.lat, -len, sy * r);
                let (lon_b, lat_b) = sphere_offset(self.lon, self.lat, len, sy * r);
                out.push([[lon_a, lat_a], [lon_b, lat_b]]);
            }
        }
        out
    }

    /// 经纬度包围盒，取最外环。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        let outer = self.rings().pop()?;
        bounds_of(&outer)
    }

    /// 标签锚点取中心。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }
}

impl Element for RangeRingsElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::RangeRings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::geo::EARTH_RADIUS;

    fn element() -> RangeRingsElement {
        RangeRingsElement::new(ElementId(1), LayerId(0), 115.0, 27.5, 100_000.0, 5)
    }

    /// 五环、每环闭合、半径依次递增。
    #[test]
    fn should_build_one_closed_ring_per_step() {
        let rings = element().rings();
        assert_eq!(rings.len(), 5);
        for ring in &rings {
            assert!(ring.len() >= 64);
            assert_eq!(ring.first(), ring.last(), "ring must be closed");
        }
    }

    /// 每个环上的点到中心的球面距离等于环半径（容差 2 km）。
    #[test]
    fn should_keep_each_ring_at_its_radius() {
        let element = element();
        for (index, ring) in element.rings().iter().enumerate() {
            let expected = element.step_m * (index + 1) as f64;
            let sample = ring[7];
            let distance = crate::math::geo::distance_m(
                [element.lon, element.lat],
                sample,
            );
            assert!(
                (distance - expected).abs() < 2_000.0,
                "ring {index}: {distance} m vs {expected} m"
            );
        }
    }

    /// 辐射线数量 = 360 / 30，且每条从中心出发。
    #[test]
    fn should_build_twelve_spokes() {
        let spokes = element().spokes();
        assert_eq!(spokes.len(), 12);
        for spoke in &spokes {
            let start = spoke.first().unwrap();
            let distance = crate::math::geo::distance_m(
                [element().lon, element().lat],
                *start,
            );
            assert!(distance < 1_000.0, "spoke must start at the centre");
        }
    }

    /// 平移后中心跟随，半径不变。
    #[test]
    fn should_translate_the_centre() {
        let mut element = element();
        element.translate(1.0, -0.5);
        assert!((element.lon - 116.0).abs() < 1e-9);
        assert!((element.lat - 27.0).abs() < 1e-9);
        assert_eq!(element.step_m, 100_000.0);
    }

    /// 包围盒覆盖最外环，至少跨过 2°。
    #[test]
    fn should_cover_the_outer_ring_in_bounds() {
        let bounds = element().bounds().expect("bounds");
        assert!(bounds[2] - bounds[0] > 2.0);
        assert!(bounds[3] - bounds[1] > 2.0);
        assert!(bounds[3] <= 90.0 && bounds[1] >= -90.0);
    }

    /// 半径远小于地球半径时不应塌缩（> 0）。
    #[test]
    fn should_not_collapse_small_radii() {
        let element = RangeRingsElement::new(ElementId(2), LayerId(0), 0.0, 0.0, 1.0, 1);
        let ring = &element.rings()[0];
        let d = crate::math::geo::distance_m([0.0, 0.0], ring[0]);
        assert!(d > 0.0 && d < EARTH_RADIUS);
    }
}
