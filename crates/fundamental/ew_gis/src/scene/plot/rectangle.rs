//! Geodesic rectangle: centre, metric width/height and rotation.

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

#[derive(Clone, Debug, PartialEq)]
pub struct RectangleElement {
    pub common: ElementCommon,
    pub lon: f64,
    pub lat: f64,
    pub width_m: f64,
    pub height_m: f64,
    /// Clockwise rotation around the centre, degrees.
    pub rotation_deg: f64,
    pub dash: DashStyle,
    pub fill_style: FillStyle,
}

impl RectangleElement {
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

    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    pub fn set_size_m(&mut self, width_m: f64, height_m: f64) {
        self.width_m = width_m.max(1.0);
        self.height_m = height_m.max(1.0);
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

    /// Four corners in geographic coordinates, counter-clockwise.
    pub fn ring(&self) -> Vec<[f64; 2]> {
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        let hw = self.width_m * 0.5;
        let hh = self.height_m * 0.5;
        let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
        corners
            .into_iter()
            .map(|(east, north)| {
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

impl Element for RectangleElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Rectangle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
