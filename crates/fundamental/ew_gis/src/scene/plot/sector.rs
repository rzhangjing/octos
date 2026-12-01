//! Sector/circle element: a geographic centre, metric radius and angular sweep.

use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;
use crate::math::geo::sphere_offset;
use crate::scene::plot::normalize_lon;
use crate::scene::plot::{GeoSector, sector_ring};

#[derive(Clone, Debug, PartialEq)]
pub struct SectorElement {
    pub common: ElementCommon,
    pub lon: f64,
    pub lat: f64,
    pub radius_m: f64,
    pub start_deg: f64,
    pub end_deg: f64,
    pub dash: DashStyle,
    pub fill_style: FillStyle,
}

impl SectorElement {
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

    pub fn is_full_circle(&self) -> bool {
        (self.end_deg - self.start_deg).abs() >= 359.999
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

    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }

    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// Closed geographic ring for picking, bounds and the area tessellator.
    pub fn ring(&self) -> Vec<[f64; 2]> {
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
        if !self.is_full_circle() {
            ring.push([self.lon, self.lat]);
        }
        ring.extend(arc.into_iter().map(|[east, north]| {
            let (lon, lat) = sphere_offset(self.lon, self.lat, east, north);
            [lon, lat]
        }));
        ring
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon = normalize_lon(self.lon + dlon);
        self.lat = (self.lat + dlat).clamp(-90.0, 90.0);
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }
}

impl Element for SectorElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Sector
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_a_polar_ring_inside_valid_latitudes() {
        let sector = SectorElement::new(
            ElementId(1),
            LayerId(0),
            0.0,
            -89.95,
            350_000.0,
            0.0,
            360.0,
        );
        let ring = sector.ring();
        assert!(ring.len() > 16);
        assert!(ring.iter().all(|point| point[1] >= -90.0 && point[1] <= 90.0));
        assert!(ring.iter().all(|point| point[1] > -90.0));
        assert!(ring.iter().any(|point| point[1] > -88.0));
    }
}
