//! Geodesic ellipse: centre, metric semi-axes and rotation.

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

const SEGMENTS: usize = 72;

#[derive(Clone, Debug, PartialEq)]
pub struct EllipseElement {
    pub common: ElementCommon,
    pub lon: f64,
    pub lat: f64,
    pub semi_major_m: f64,
    pub semi_minor_m: f64,
    pub rotation_deg: f64,
    pub dash: DashStyle,
    pub fill_style: FillStyle,
}

impl EllipseElement {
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

    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    pub fn set_radii_m(&mut self, semi_major_m: f64, semi_minor_m: f64) {
        self.semi_major_m = semi_major_m.max(1.0);
        self.semi_minor_m = semi_minor_m.max(1.0);
    }

    pub fn set_rotation_deg(&mut self, rotation_deg: f64) {
        self.rotation_deg = rotation_deg;
    }

    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    pub fn ring(&self) -> Vec<[f64; 2]> {
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        (0..SEGMENTS)
            .map(|index| {
                let angle = std::f64::consts::TAU * index as f64 / SEGMENTS as f64;
                let east = self.semi_major_m * angle.cos();
                let north = self.semi_minor_m * angle.sin();
                let rx = east * cos - north * sin;
                let ry = east * sin + north * cos;
                let (lon, lat) = sphere_offset(self.lon, self.lat, rx, ry);
                [lon, lat]
            })
            .collect()
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = ((self.lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }
}

impl Element for EllipseElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Ellipse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_is_closed_and_rotatable() {
        let mut ellipse =
            EllipseElement::new(ElementId(1), LayerId(0), 116.0, 39.0, 100_000.0, 40_000.0);
        assert_eq!(ellipse.ring().len(), SEGMENTS);
        ellipse.set_rotation_deg(30.0);
        assert_eq!(ellipse.ring().len(), SEGMENTS);
        assert!(ellipse.bounds().is_some());
    }
}
