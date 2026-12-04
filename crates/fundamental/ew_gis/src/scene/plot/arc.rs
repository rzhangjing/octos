//! Geodesic circular arc: centre, metric radius and angular sweep.

use crate::math::geo::sphere_offset;
use crate::scene::plot::element::{DashStyle, Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

const SEGMENTS: usize = 72;

#[derive(Clone, Debug, PartialEq)]
pub struct ArcElement {
    pub common: ElementCommon,
    pub lon: f64,
    pub lat: f64,
    pub radius_m: f64,
    pub start_deg: f64,
    pub end_deg: f64,
    pub dash: DashStyle,
}

impl ArcElement {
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

    pub fn set_center(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    pub fn set_radius_m(&mut self, radius_m: f64) {
        self.radius_m = radius_m.max(1.0);
    }

    pub fn set_sweep(&mut self, start_deg: f64, end_deg: f64) {
        self.start_deg = start_deg;
        self.end_deg = end_deg;
    }

    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    /// Open polyline along the arc.
    pub fn path(&self) -> Vec<[f64; 2]> {
        let sweep = (self.end_deg - self.start_deg).abs();
        let segments = ((sweep / 360.0) * SEGMENTS as f64).ceil().max(8.0) as usize;
        (0..=segments)
            .map(|index| {
                let t = index as f64 / segments as f64;
                let angle = (self.start_deg + (self.end_deg - self.start_deg) * t).to_radians();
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

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = ((self.lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.path())
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        let path = self.path();
        path.get(path.len() / 2).copied()
    }
}

impl Element for ArcElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Arc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_samples_the_sweep() {
        let arc = ArcElement::new(ElementId(1), LayerId(0), 116.0, 39.0, 100_000.0, 0.0, 90.0);
        let path = arc.path();
        assert!(path.len() > 8);
        assert!(
            path.iter()
                .all(|point| point[0].is_finite() && point[1].is_finite())
        );
        assert!(arc.bounds().is_some());
    }
}
