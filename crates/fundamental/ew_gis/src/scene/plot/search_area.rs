//! Tactical search/cluster areas: polygon, parallel corridor, sector, circle.

use crate::math::geo::{distance_m, sphere_offset};
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

#[derive(Clone, Debug, PartialEq)]
pub enum SearchAreaKind {
    Polygon(Vec<[f64; 2]>),
    Parallel {
        points: Vec<[f64; 2]>,
        width_m: f64,
    },
    Sector {
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    },
    Cluster {
        lon: f64,
        lat: f64,
        radius_m: f64,
    },
}

impl SearchAreaKind {
    pub fn polygon(points: Vec<[f64; 2]>) -> Self {
        Self::Polygon(points)
    }

    pub fn parallel(points: Vec<[f64; 2]>, width_m: f64) -> Self {
        Self::Parallel {
            points,
            width_m: width_m.max(1.0),
        }
    }

    pub fn sector(lon: f64, lat: f64, radius_m: f64, start_deg: f64, end_deg: f64) -> Self {
        Self::Sector {
            lon,
            lat,
            radius_m: radius_m.max(1.0),
            start_deg,
            end_deg,
        }
    }

    pub fn cluster(lon: f64, lat: f64, radius_m: f64) -> Self {
        Self::Cluster {
            lon,
            lat,
            radius_m: radius_m.max(1.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchAreaElement {
    pub common: ElementCommon,
    pub kind: SearchAreaKind,
    pub dash: DashStyle,
    pub fill_style: FillStyle,
}

impl SearchAreaElement {
    pub fn new(id: ElementId, layer: LayerId, kind: SearchAreaKind) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            kind,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
        }
    }

    pub fn set_kind(&mut self, kind: SearchAreaKind) {
        self.kind = kind;
    }

    /// Move a Sector/Cluster centre. Returns `false` for other kinds.
    pub fn set_center(&mut self, lon: f64, lat: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Sector {
                lon: center_lon,
                lat: center_lat,
                ..
            }
            | SearchAreaKind::Cluster {
                lon: center_lon,
                lat: center_lat,
                ..
            } => {
                *center_lon = lon;
                *center_lat = lat;
                true
            }
            _ => false,
        }
    }

    /// Set a Sector/Cluster radius, clamped to at least one metre.
    /// Returns `false` for other kinds.
    pub fn set_radius_m(&mut self, radius_m: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Sector {
                radius_m: value, ..
            }
            | SearchAreaKind::Cluster {
                radius_m: value, ..
            } => {
                *value = radius_m.max(1.0);
                true
            }
            _ => false,
        }
    }

    /// Set Sector start/end bearings in degrees. Returns `false` for other kinds.
    pub fn set_sweep(&mut self, start_deg: f64, end_deg: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Sector {
                start_deg: start,
                end_deg: end,
                ..
            } => {
                *start = start_deg;
                *end = end_deg;
                true
            }
            _ => false,
        }
    }

    /// Set Parallel corridor width, clamped to at least one metre.
    /// Returns `false` for other kinds.
    pub fn set_parallel_width(&mut self, width_m: f64) -> bool {
        match &mut self.kind {
            SearchAreaKind::Parallel { width_m: value, .. } => {
                *value = width_m.max(1.0);
                true
            }
            _ => false,
        }
    }

    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    pub fn ring(&self) -> Vec<[f64; 2]> {
        match &self.kind {
            SearchAreaKind::Polygon(points) => points.clone(),
            SearchAreaKind::Parallel { points, width_m } => corridor(points, *width_m),
            SearchAreaKind::Sector {
                lon,
                lat,
                radius_m,
                start_deg,
                end_deg,
            } => {
                let sweep = (end_deg - start_deg).abs();
                let full = sweep >= 359.999;
                let segments = ((sweep / 360.0) * 72.0).ceil().max(8.0) as usize;
                let mut ring = Vec::with_capacity(segments + 2);
                if !full {
                    ring.push([*lon, *lat]);
                }
                for index in 0..=segments {
                    let t = index as f64 / segments as f64;
                    let angle = (start_deg + (end_deg - start_deg) * t).to_radians();
                    let (x, y) =
                        sphere_offset(*lon, *lat, radius_m * angle.cos(), radius_m * angle.sin());
                    if full && index == segments {
                        break;
                    }
                    ring.push([x, y]);
                }
                ring
            }
            SearchAreaKind::Cluster { lon, lat, radius_m } => (0..72)
                .map(|index| {
                    let angle = std::f64::consts::TAU * index as f64 / 72.0;
                    let (x, y) =
                        sphere_offset(*lon, *lat, radius_m * angle.cos(), radius_m * angle.sin());
                    [x, y]
                })
                .collect(),
        }
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        fn shift(point: &mut [f64; 2], dlon: f64, dlat: f64) {
            point[0] = ((point[0] + dlon + 180.0).rem_euclid(360.0)) - 180.0;
            point[1] = (point[1] + dlat).clamp(-90.0, 90.0);
        }
        match &mut self.kind {
            SearchAreaKind::Polygon(points) => {
                for point in points {
                    shift(point, dlon, dlat);
                }
            }
            SearchAreaKind::Parallel { points, .. } => {
                for point in points {
                    shift(point, dlon, dlat);
                }
            }
            SearchAreaKind::Sector { lon, lat, .. } | SearchAreaKind::Cluster { lon, lat, .. } => {
                *lon = ((*lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
                *lat = (*lat + dlat).clamp(-90.0, 90.0);
            }
        }
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        match &self.kind {
            SearchAreaKind::Polygon(points) | SearchAreaKind::Parallel { points, .. } => {
                if points.is_empty() {
                    None
                } else {
                    Some(points[points.len() / 2])
                }
            }
            SearchAreaKind::Sector { lon, lat, .. } | SearchAreaKind::Cluster { lon, lat, .. } => {
                Some([*lon, *lat])
            }
        }
    }

    pub fn control_points(&self) -> Option<&[[f64; 2]]> {
        match &self.kind {
            SearchAreaKind::Polygon(points) | SearchAreaKind::Parallel { points, .. } => {
                Some(points)
            }
            _ => None,
        }
    }

    pub fn set_control_points(&mut self, points: Vec<[f64; 2]>) {
        match &mut self.kind {
            SearchAreaKind::Polygon(existing) => *existing = points,
            SearchAreaKind::Parallel {
                points: existing, ..
            } => *existing = points,
            _ => {}
        }
    }
}

impl Element for SearchAreaElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::SearchArea
    }
}

fn corridor(points: &[[f64; 2]], width_m: f64) -> Vec<[f64; 2]> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let half = width_m.max(1.0) * 0.5;
    let mut left = Vec::with_capacity(points.len());
    let mut right = Vec::with_capacity(points.len());
    for index in 0..points.len() {
        let normal = if index == 0 {
            bearing(points[0], points[1]) - 90.0
        } else if index + 1 == points.len() {
            bearing(points[index - 1], points[index]) - 90.0
        } else {
            let a = bearing(points[index - 1], points[index]) - 90.0;
            let b = bearing(points[index], points[index + 1]) - 90.0;
            (a.to_radians().sin() + b.to_radians().sin())
                .atan2(a.to_radians().cos() + b.to_radians().cos())
                .to_degrees()
        };
        let (sin, cos) = normal.to_radians().sin_cos();
        left.push(offset(points[index], sin, cos, half));
        right.push(offset(points[index], -sin, -cos, half));
    }
    left.extend(right.into_iter().rev());
    left
}

fn bearing(from: [f64; 2], to: [f64; 2]) -> f64 {
    let lat1 = from[1].to_radians();
    let lat2 = to[1].to_radians();
    let dlon = (to[0] - from[0]).to_radians();
    dlon.sin()
        .atan2(lat1.cos() * lat2.tan() - lat1.sin() * dlon.cos())
        .to_degrees()
}

fn offset(point: [f64; 2], sin: f64, cos: f64, distance: f64) -> [f64; 2] {
    let (lon, lat) = sphere_offset(point[0], point[1], distance * sin, distance * cos);
    [lon, lat]
}

#[allow(dead_code)]
fn corridor_length(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|pair| distance_m(pair[0], pair[1]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center() -> [f64; 2] {
        [116.0, 39.0]
    }

    #[test]
    fn setters_update_sector_cluster_and_corridor() {
        let mut sector = SearchAreaElement::new(
            ElementId(1),
            LayerId(0),
            SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
        );
        assert!(sector.set_center(117.0, 40.0));
        assert!(sector.set_radius_m(50_000.0));
        assert!(sector.set_sweep(10.0, 80.0));
        assert!(sector.position()[0] == 117.0);

        let mut cluster = SearchAreaElement::new(
            ElementId(2),
            LayerId(0),
            SearchAreaKind::cluster(116.0, 39.0, 10_000.0),
        );
        assert!(cluster.set_center(118.0, 41.0));
        assert!(cluster.set_radius_m(20_000.0));

        let mut parallel = SearchAreaElement::new(
            ElementId(3),
            LayerId(0),
            SearchAreaKind::parallel(vec![[0.0, 0.0], [1.0, 1.0]], 10_000.0),
        );
        assert!(parallel.set_parallel_width(30_000.0));
    }

    #[test]
    fn every_kind_produces_a_ring() {
        let kinds = [
            SearchAreaKind::polygon(vec![[116.0, 39.0], [117.0, 39.0], [117.0, 40.0]]),
            SearchAreaKind::parallel(vec![[116.0, 39.0], [117.0, 40.0]], 20_000.0),
            SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
            SearchAreaKind::cluster(116.0, 39.0, 50_000.0),
        ];
        for kind in kinds {
            let area = SearchAreaElement::new(ElementId(1), LayerId(0), kind);
            assert!(!area.ring().is_empty());
            assert!(area.bounds().is_some());
            assert!(
                area.ring()
                    .iter()
                    .all(|point| point[0].is_finite() && point[1].is_finite())
            );
        }
        let _ = center();
    }
}
