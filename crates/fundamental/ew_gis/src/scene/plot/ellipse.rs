//! 测地椭圆：圆心、米制半轴与旋转角。
//!
//! 椭圆环在圆心切平面上按参数方程采样，再逐点投回椭球；旋转角在切平面内
//! 施加，因此“长轴方向”在局部东北坐标系下是稳定的，不会随纬度产生额外
//! 的形变。
//!
//! # 为什么不用经纬度仿射
//!
//! 直接把 `(lon, lat)` 当作平面坐标缩放，会在高纬把东西向压扁（同样经度
//! 差对应的地面距离随 `cos φ` 收缩）。这里改为“切平面取点 → 球面投影”，
//! 保证半轴长度在米制意义上成立，代价是每帧 72 次球面换算——对一个元素
//! 完全可以接受。
//!
//! # 与矩形的差别
//!
//! 矩形只有四个角点（边是直弦），椭圆需要 72 个采样点才能表现曲率；
//! 两者的旋转矩阵相同，只是采样密度不同。

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// 整圈椭圆的采样段数。
///
/// 椭圆没有“扫掠角”可供按比例降采样，因此固定 72 段（每 5° 一段）：
/// 在最大缩放级别下弧弦误差小于 1 px，同时顶点数仍然是常数。
const SEGMENTS: usize = 72;

/// 一个可旋转的测地椭圆元素。
#[derive(Clone, Debug, PartialEq)]
pub struct EllipseElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 圆心经度，单位度。
    pub lon: f64,
    /// 圆心纬度，单位度。
    pub lat: f64,
    /// 长半轴长度，单位米；不小于 1 m。
    pub semi_major_m: f64,
    /// 短半轴长度，单位米；不小于 1 m。
    pub semi_minor_m: f64,
    /// 长轴相对正东方向的旋转角，单位度，逆时针为正。
    pub rotation_deg: f64,
    /// 描边虚线样式。
    pub dash: DashStyle,
    /// 内部填充图案（实心、剖面线、交叉线或点阵）。
    pub fill_style: FillStyle,
}

impl EllipseElement {
    /// 创建椭圆元素，半轴下限均为 1 m。
    ///
    /// 不在这里交换长短轴：调用方可以传 `semi_major < semi_minor`，几何上
    /// 等价于把椭圆旋转 90°，而包围盒与渲染都不依赖两者的顺序。
    pub fn new(
        id: ElementId,
        layer: LayerId,
        lon: f64,
        lat: f64,
        semi_major_m: f64,
        semi_minor_m: f64,
    ) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            lon,
            lat,
            semi_major_m: semi_major_m.max(1.0),
            semi_minor_m: semi_minor_m.max(1.0),
            rotation_deg: 0.0,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
        }
    }

    /// 移动圆心（绝对经纬度）。
    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 同时设置两条半轴，各自钳制到至少 1 m。
    pub fn set_radii_m(&mut self, semi_major_m: f64, semi_minor_m: f64) {
        self.semi_major_m = semi_major_m.max(1.0);
        self.semi_minor_m = semi_minor_m.max(1.0);
    }

    /// 设置长轴旋转角（度），相对正东方向逆时针为正。
    pub fn set_rotation_deg(&mut self, rotation_deg: f64) {
        self.rotation_deg = rotation_deg;
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 设置内部填充图案。
    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// 元素的地理位置，取圆心。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    /// 闭合的椭圆环，按参数角均匀采样 `SEGMENTS` 个顶点。
    ///
    /// 采样流程：先在椭圆自身坐标系里取 `(east, north) = (a·cosθ, b·sinθ)`，
    /// 然后用 2×2 旋转矩阵转到切平面坐标，最后逐点投回椭球。旋转在
    /// 切平面内完成，而不是对经纬度做仿射变换，这样高纬度下椭圆不会
    /// 被经线压缩。
    /// 返回值不重复首点（闭合由三角化器按环绕规则补齐）。
    pub fn ring(&self) -> Vec<[f64; 2]> {
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        (0..SEGMENTS)
            .map(|index| {
                let angle = std::f64::consts::TAU * index as f64 / SEGMENTS as f64;
                // 椭圆参数方程：长轴沿东向，短轴沿北向。
                let east = self.semi_major_m * angle.cos();
                let north = self.semi_minor_m * angle.sin();
                // 绕圆心逆时针旋转：标准 2D 旋转矩阵作用于 (east, north)。
                let rx = east * cos - north * sin;
                let ry = east * sin + north * cos;
                let (lon, lat) = sphere_offset(self.lon, self.lat, rx, ry);
                [lon, lat]
            })
            .collect()
    }

    /// 平移圆心：经度归一化，纬度钳制。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = ((self.lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    /// 椭圆环的经纬度包围盒；环非空时恒为 `Some`。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    /// 标签锚点取圆心，而不是环的几何重心。
    ///
    /// 均匀采样的环重心与圆心重合，直接返回圆心可以避免一次采样。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }
}

impl Element for EllipseElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；椭圆在图层内属于面阶段（相位 0）。
    fn kind(&self) -> ElementKind {
        ElementKind::Ellipse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 验证环的顶点数固定，且旋转只改变顶点位置、不改变数量。
    #[test]
    fn ring_is_closed_and_rotatable() {
        let mut ellipse =
            EllipseElement::new(ElementId(1), LayerId(0), 116.0, 39.0, 100_000.0, 40_000.0);
        // 固定采样，不随半轴或旋转变化。
        assert_eq!(ellipse.ring().len(), SEGMENTS);
        ellipse.set_rotation_deg(30.0);
        assert_eq!(ellipse.ring().len(), SEGMENTS);
        // 旋转后包围盒仍然有效（采样点未退化为 NaN 或空）。
        assert!(ellipse.bounds().is_some());
    }
}
