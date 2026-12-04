//! 扇区/圆元素：地理中心、米制半径与角度扫掠范围。
//!
//! 扇区与圆共用同一个类型：`end_deg - start_deg` 达到 360° 时就是整圆，
//! 此时环里不包含圆心顶点。环的弧点由 `sector_ring` 统一生成，保证与旧版
//! 演示图形的形状一致。
//!
//! # 为什么复用 `sector_ring`
//!
//! 旧版演示代码已经用它画了成千上万帧，采样密度与角度约定都被验证过。
//! 这里只做“切平面偏移 → 经纬度”的投影，避免两套采样逻辑产生细微差异
//! （例如整圆首尾是否重复）。
//!
//! # 极区行为
//!
//! 圆心靠近极点时，圆的北侧会越过 90°。`sphere_offset` 会在球面几何上
//! 处理这种情形，采样点纬度仍落在合法范围内（见文件末尾的极区测试），
//! 因此不需要在这里做特殊裁剪。

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;
use crate::scene::plot::normalize_lon;
use crate::scene::plot::{GeoSector, sector_ring};

/// 一个扇区或整圆元素。
#[derive(Clone, Debug, PartialEq)]
pub struct SectorElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 圆心经度，单位度。
    pub lon: f64,
    /// 圆心纬度，单位度。
    pub lat: f64,
    /// 半径，单位米；构造与 setter 都保证不小于 1 m。
    pub radius_m: f64,
    /// 起始方位角，单位度。
    pub start_deg: f64,
    /// 结束方位角，单位度。
    pub end_deg: f64,
    /// 描边虚线样式。
    pub dash: DashStyle,
    /// 内部填充图案。
    pub fill_style: FillStyle,
}

impl SectorElement {
    /// 创建扇区元素，半径下限 1 m。
    ///
    /// 起止角原样保留：调用方可以用 `start > end` 表示反向扫掠，或者传
    /// 入 0/360 得到整圆，二者都由 [`Self::is_full_circle`] 与环生成逻辑
    /// 正确处理。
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
            fill_style: FillStyle::Solid,
        }
    }

    /// 扫掠角是否达到整圆。
    ///
    /// 用 359.999 而不是 360.0 作为阈值：调用方常以浮点减法得到扫掠角
    /// （例如 360.0 - 0.0 可能因累积误差略小于 360），留出 0.001° 的容差
    /// 可以避免整圆被误判为“有缺口的扇区”而在圆心多出一个顶点。
    pub fn is_full_circle(&self) -> bool {
        (self.end_deg - self.start_deg).abs() >= 359.999
    }

    /// 移动圆心（绝对经纬度）。
    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 设置半径（米），下限 1 m。
    pub fn set_radius_m(&mut self, radius_m: f64) {
        self.radius_m = radius_m.max(1.0);
    }

    /// 设置起止方位角（度）。
    pub fn set_sweep(&mut self, start_deg: f64, end_deg: f64) {
        self.start_deg = start_deg;
        self.end_deg = end_deg;
    }

    /// 元素的地理位置，取圆心。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 设置内部填充图案。
    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// 闭合的地理环，用于拾取、包围盒与面三角化。
    ///
    /// `sector_ring` 返回的是切平面上的 `[east, north]` 偏移，这里逐点
    /// 投影回椭球；非整圆时把圆心作为首个顶点插在前面，形成“圆心 + 弧”
    /// 的扇形，整圆则不插圆心（否则会退化成一个重复点）。
    /// 复杂度为 O(弧段数)，弧段数由 `sector_ring` 固定上界。
    pub fn ring(&self) -> Vec<[f64; 2]> {
        // 构造一个临时的 GeoSector 只是为了复用 `sector_ring` 的采样逻辑；
        // 颜色与线宽在这里无关紧要，环只需要顶点。
        let sector = GeoSector {
            lon: self.lon,
            lat: self.lat,
            radius_m: self.radius_m,
            start_deg: self.start_deg,
            end_deg: self.end_deg,
            fill: [0.0; 4],
            stroke: [0.0; 4],
            width_px: 0.0,
        };
        let arc = sector_ring(&sector);
        let mut ring: Vec<[f64; 2]> = Vec::with_capacity(arc.len() + 1);
        // 非整圆时先把圆心放进环里，扇形的两条直边由此自然闭合。
        if !self.is_full_circle() {
            ring.push([self.lon, self.lat]);
        }
        ring.extend(arc.into_iter().map(|[east, north]| {
            let (lon, lat) = sphere_offset(self.lon, self.lat, east, north);
            [lon, lat]
        }));
        ring
    }

    /// 平移圆心：经度归一化到 `[-180, 180)`，纬度钳制到 `[-90, 90]`。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = normalize_lon(self.lon + dlon);
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    /// 环的经纬度包围盒。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    /// 标签锚点取圆心，这样扇形标签不会因为缺角而偏向弧线一侧。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }
}

impl Element for SectorElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；扇区在图层内属于面阶段（相位 0）。
    fn kind(&self) -> ElementKind {
        ElementKind::Sector
    }
}

#[cfg(test)]
mod tests {
    // 极区边界用例：圆心 -89.95°、半径 350 km 的整圆，其北半部分越过
    // 北极。断言纬度仍在 [-90, 90] 且确实跨过 -88°，既验证“没有 NaN/
    // 越界”，也验证“半径确实生效、没有塌缩到圆心”。
    use super::*;

    /// 极区附近的大半径整圆：投回椭球后纬度必须仍然落在合法范围。
    ///
    /// 这是一个边界用例：圆心在 -89.95°、半径 350 km 时，圆的北侧越过了
    /// 北极，采样点的纬度理论上可能超过 90°，因此需要确认球面偏移把它
    /// 夹在合法区间内，而不是产生 NaN 或越界值。
    #[test]
    fn should_keep_a_polar_ring_inside_valid_latitudes() {
        let sector =
            SectorElement::new(ElementId(1), LayerId(0), 0.0, -89.95, 350_000.0, 0.0, 360.0);
        let ring = sector.ring();
        assert!(ring.len() > 16);
        assert!(
            ring.iter()
                .all(|point| point[1] >= -90.0 && point[1] <= 90.0)
        );
        assert!(ring.iter().all(|point| point[1] > -90.0));
        // 圆的北半部分应当确实跨过了 -88°，说明半径生效且没有塌缩到圆心。
        assert!(ring.iter().any(|point| point[1] > -88.0));
    }
}
