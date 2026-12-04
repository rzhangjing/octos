//! 测地矩形：中心点、米制宽高与旋转角。
//!
//! 矩形只有四个角点：比起在经纬度上直接加减，这里先在中心切平面上构造
//! 四个角，再逐点投回椭球，因此大范围矩形（数百公里）也能保持边长大致
//! 等于设定值，而不会因为经线收敛被压缩。
//!
//! # 边是弦而不是弧
//!
//! 四条边由相邻角点直接连线，因此边长略短于同跨度的测地线（弦高误差
//! 与跨度的平方成正比）。对态势图上几百公里的矩形，误差在米级，视觉
//! 上不可见；若需要严格的测地矩形，应在采样更多点后再投影。
//!
//! # 旋转
//!
//! 旋转在切平面内完成，因此旋转后的“宽/高”仍然对应局部东/北方向，
//! 不随纬度变化。

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// 一个可旋转的测地矩形元素。
#[derive(Clone, Debug, PartialEq)]
pub struct RectangleElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 中心经度，单位度。
    pub lon: f64,
    /// 中心纬度，单位度。
    pub lat: f64,
    /// 东西向边长，单位米；不小于 1 m。
    pub width_m: f64,
    /// 南北向边长，单位米；不小于 1 m。
    pub height_m: f64,
    /// 绕中心的旋转角，单位度。正值把东西轴转向东北方向（即数学正方向，
    /// 在“东-北”切平面里是逆时针）；负值反向。
    pub rotation_deg: f64,
    /// 描边虚线样式。
    pub dash: DashStyle,
    /// 内部填充图案。
    pub fill_style: FillStyle,
}

impl RectangleElement {
    /// 创建矩形元素，宽高下限均为 1 m。
    ///
    /// 下限存在的原因与其它几何元素相同：零尺寸面在三角化后不产生任何
    /// 三角形，包围盒退化为一条线，会破坏拾取与标签布局。
    pub fn new(
        id: ElementId,
        layer: LayerId,
        lon: f64,
        lat: f64,
        width_m: f64,
        height_m: f64,
    ) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            lon,
            lat,
            width_m: width_m.max(1.0),
            height_m: height_m.max(1.0),
            rotation_deg: 0.0,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
        }
    }

    /// 移动中心点（绝对经纬度）。
    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 同时设置宽高（米），各自钳制到至少 1 m。
    pub fn set_size_m(&mut self, width_m: f64, height_m: f64) {
        self.width_m = width_m.max(1.0);
        self.height_m = height_m.max(1.0);
    }

    /// 设置绕中心的旋转角（度）。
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

    /// 元素的地理位置，取中心点。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    /// 四个角点的地理坐标，按逆时针顺序返回。
    ///
    /// 构造顺序为“西南、东南、东北、西北”，即从 -180° 相位开始逆时针；
    /// 旋转后仍然保持这个环绕方向，三角化器据此判断内外。
    /// 每个角点都通过 [`sphere_offset`] 独立投影，所以四条边是测地线
    /// 附近的近似，而不是经纬度网格上的直边。
    pub fn ring(&self) -> Vec<[f64; 2]> {
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        let hw = self.width_m * 0.5;
        let hh = self.height_m * 0.5;
        // 局部切平面坐标：(东, 北)，先取未旋转的四个角。
        let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
        corners
            .into_iter()
            .map(|(east, north)| {
                // 旋转矩阵：[cos -sin; sin cos]。
                let rx = east * cos - north * sin;
                let ry = east * sin + north * cos;
                let (lon, lat) = sphere_offset(self.lon, self.lat, rx, ry);
                [lon, lat]
            })
            .collect()
    }

    /// 平移中心点：经度归一化到 `[-180, 180)`，纬度钳制到 `[-90, 90]`。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = ((self.lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    /// 四个角点的经纬度包围盒。
    ///
    /// 注意这里只取四个角：旋转矩形在中纬度上仍然是凸四边形，四个角
    /// 足以包住整体；但跨越日期变更线时 `bounds_of` 会得到近似全宽的
    /// 盒，调用方需要自行处理环绕。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    /// 标签锚点取中心点。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }
}

impl Element for RectangleElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；矩形在图层内属于面阶段（相位 0）。
    fn kind(&self) -> ElementKind {
        ElementKind::Rectangle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 验证环形始终是四个角，旋转不改变角数，且包围盒存在。
    #[test]
    fn ring_has_four_rotated_corners() {
        let mut rect =
            RectangleElement::new(ElementId(1), LayerId(0), 116.0, 39.0, 100_000.0, 50_000.0);
        assert_eq!(rect.ring().len(), 4);
        rect.set_rotation_deg(45.0);
        assert_eq!(rect.ring().len(), 4);
        assert!(rect.bounds().is_some());
    }
}
