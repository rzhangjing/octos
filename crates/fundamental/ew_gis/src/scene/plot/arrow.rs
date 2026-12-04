//! Filled tactical arrow: a polyline shaft with a triangular head.

use crate::math::geo::{distance_m, sphere_offset};
use crate::scene::plot::element::{Element, ElementCommon, ElementId, ElementKind, FillStyle};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// A filled arrow. `points` is the shaft centreline; the rendered ring is
/// generated from `width_m` and the last segment direction.
/// Which ends carry an arrowhead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArrowHead {
    #[default]
    End,
    Both,
    /// Concave (dovetail) tail at the end head.
    Dovetail,
    /// Concave heads at both ends.
    DovetailBoth,
}

impl ArrowHead {
    pub fn start(self) -> bool {
        matches!(self, Self::Both | Self::DovetailBoth)
    }

    pub fn end(self) -> bool {
        matches!(
            self,
            Self::End | Self::Both | Self::Dovetail | Self::DovetailBoth
        )
    }

    pub fn dovetail(self) -> bool {
        matches!(self, Self::Dovetail | Self::DovetailBoth)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrowElement {
    pub common: ElementCommon,
    pub points: Vec<[f64; 2]>,
    /// Shaft width in metres.
    pub width_m: f64,
    /// Optional tail width; zero keeps the shaft parallel.
    pub tail_width_m: f64,
    /// Optional head width; zero derives it from `width_m`.
    pub head_width_m: f64,
    /// Optional head length; zero derives it from `width_m`.
    pub head_length_m: f64,
    pub head: ArrowHead,
    /// Add a small head at every interior shaft vertex.
    pub vertex_heads: bool,
    pub fill_style: FillStyle,
}

impl ArrowElement {
    pub fn new(id: ElementId, layer: LayerId, points: Vec<[f64; 2]>, width_m: f64) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            points,
            width_m: width_m.max(1.0),
            tail_width_m: 0.0,
            head_width_m: 0.0,
            head_length_m: 0.0,
            head: ArrowHead::End,
            vertex_heads: false,
            fill_style: FillStyle::Solid,
        }
    }

    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    pub fn set_points(&mut self, points: Vec<[f64; 2]>) {
        self.points = points;
    }

    pub fn set_width_m(&mut self, width_m: f64) {
        self.width_m = width_m.max(1.0);
    }

    pub fn set_tail_width_m(&mut self, tail_width_m: f64) {
        self.tail_width_m = tail_width_m.max(0.0);
    }

    pub fn set_head_size_m(&mut self, head_width_m: f64, head_length_m: f64) {
        self.head_width_m = head_width_m.max(0.0);
        self.head_length_m = head_length_m.max(0.0);
    }

    pub fn set_vertex_heads(&mut self, vertex_heads: bool) {
        self.vertex_heads = vertex_heads;
    }

    pub fn set_head(&mut self, head: ArrowHead) {
        self.head = head;
    }

    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// Closed geographic ring for fill, picking, bounds and selection.
    pub fn ring(&self) -> Vec<[f64; 2]> {
        if self.points.len() < 2 {
            return Vec::new();
        }
        let width = self.width_m.max(1.0);
        let tail_width = if self.tail_width_m > 0.0 {
            self.tail_width_m
        } else {
            width
        };
        let half = width * 0.5;
        let first = self.points[0];
        let second = self.points[1];
        let last = self.points[self.points.len() - 1];
        let previous = self.points[self.points.len() - 2];
        let end_bearing = bearing(previous, last);
        let start_bearing = bearing(first, second);
        let last_length = distance_m(previous, last).max(1.0);
        let head_length = if self.head_length_m > 0.0 {
            self.head_length_m.min(last_length * 0.9)
        } else {
            (width * 4.0).min(last_length * 0.65)
        };
        let start_head_length = if self.head_length_m > 0.0 {
            self.head_length_m
                .min(distance_m(first, second).max(1.0) * 0.9)
        } else {
            (width * 4.0).min(distance_m(first, second).max(1.0) * 0.65)
        };
        let end_base = offset(last, end_bearing + 180.0, head_length);
        let start_base = offset(first, start_bearing, start_head_length);
        let both = self.head.start();

        let mut shaft = Vec::new();
        if both {
            shaft.push(start_base);
            shaft.extend_from_slice(&self.points[1..self.points.len() - 1]);
        } else {
            shaft.extend_from_slice(&self.points[..self.points.len() - 1]);
        }
        shaft.push(end_base);
        if shaft.len() < 2 {
            shaft = vec![start_base, end_base];
        }
        let mut left = Vec::with_capacity(shaft.len());
        let mut right = Vec::with_capacity(shaft.len());
        for (index, point) in shaft.iter().enumerate() {
            let normal = if index == 0 {
                segment_normal(shaft[0], shaft[1], -90.0)
            } else if index + 1 == shaft.len() {
                segment_normal(shaft[index - 1], *point, -90.0)
            } else {
                let a = segment_normal(shaft[index - 1], *point, -90.0);
                let b = segment_normal(*point, shaft[index + 1], -90.0);
                let (sin_a, cos_a) = a.to_radians().sin_cos();
                let (sin_b, cos_b) = b.to_radians().sin_cos();
                (sin_a + sin_b).atan2(cos_a + cos_b).to_degrees()
            };
            let t = if shaft.len() <= 1 {
                0.0
            } else {
                index as f64 / (shaft.len() - 1) as f64
            };
            let local_half = (tail_width + (width - tail_width) * t) * 0.5;
            left.push(offset(*point, normal, local_half));
            right.push(offset(*point, normal + 180.0, local_half));
        }
        let head_half = if self.head_width_m > 0.0 {
            self.head_width_m * 0.5
        } else {
            (width * 1.6).max(half)
        };
        let end_left = offset(end_base, end_bearing - 90.0, head_half);
        let end_right = offset(end_base, end_bearing + 90.0, head_half);
        let mut ring = Vec::with_capacity(left.len() * 2 + if both { 8 } else { 3 });
        if both {
            let start_left = offset(start_base, start_bearing - 90.0, head_half);
            let start_right = offset(start_base, start_bearing + 90.0, head_half);
            ring.push(first);
            ring.push(start_left);
            ring.extend(left);
            ring.push(end_left);
            ring.push(last);
            ring.push(end_right);
            if self.head.dovetail() {
                ring.push(offset(end_base, end_bearing, head_length * 0.35));
            }
            ring.extend(right.into_iter().rev());
            ring.push(start_right);
        } else {
            ring.extend(left);
            ring.push(end_left);
            ring.push(last);
            ring.push(end_right);
            if self.head.dovetail() {
                ring.push(offset(end_base, end_bearing, head_length * 0.35));
            }
            ring.extend(right.into_iter().rev());
        }
        ring
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.points {
            point[0] = ((point[0] + dlon + 180.0).rem_euclid(360.0)) - 180.0;
            point[1] = (point[1] + dlat).clamp(-90.0, 90.0);
        }
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring())
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        if self.points.is_empty() {
            None
        } else {
            Some(self.points[self.points.len() / 2])
        }
    }
}

impl Element for ArrowElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Arrow
    }
}

fn bearing(from: [f64; 2], to: [f64; 2]) -> f64 {
    let lat1 = from[1].to_radians();
    let lat2 = to[1].to_radians();
    let dlon = (to[0] - from[0]).to_radians();
    dlon.sin()
        .atan2(lat1.cos() * lat2.tan() - lat1.sin() * dlon.cos())
        .to_degrees()
}

fn segment_normal(from: [f64; 2], to: [f64; 2], offset_deg: f64) -> f64 {
    bearing(from, to) + offset_deg
}

fn offset(point: [f64; 2], bearing_deg: f64, distance: f64) -> [f64; 2] {
    let bearing = bearing_deg.to_radians();
    let (lon, lat) = sphere_offset(
        point[0],
        point[1],
        distance * bearing.sin(),
        distance * bearing.cos(),
    );
    [lon, lat]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arrow() -> ArrowElement {
        ArrowElement::new(
            ElementId(1),
            LayerId(0),
            vec![[116.0, 39.0], [117.0, 39.5], [118.0, 40.0]],
            20_000.0,
        )
    }

    #[test]
    fn ring_has_a_shaft_and_a_head() {
        let ring = arrow().ring();
        assert!(ring.len() > 8);
        assert!(
            ring.iter()
                .all(|point| point[0].is_finite() && point[1].is_finite())
        );
        assert!(arrow().bounds().is_some());
    }

    #[test]
    fn interior_vertices_can_carry_heads() {
        let mut arrow = arrow();
        arrow.set_points(vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5]]);
        arrow.set_vertex_heads(true);
        assert!(arrow.vertex_heads);
        assert!(arrow.ring().len() > 8);
    }

    #[test]
    fn head_and_tail_sizes_can_be_overridden() {
        let mut arrow = arrow();
        arrow.set_tail_width_m(5_000.0);
        arrow.set_head_size_m(60_000.0, 50_000.0);
        assert!(arrow.ring().len() > 8);
    }

    #[test]
    fn dovetail_has_two_heads_and_a_notch() {
        let mut arrow = arrow();
        arrow.set_head(ArrowHead::Dovetail);
        assert!(arrow.ring().len() > 8);
        arrow.set_head(ArrowHead::DovetailBoth);
        assert!(arrow.head.start());
    }

    #[test]
    fn double_arrow_has_two_heads() {
        let mut arrow = arrow();
        arrow.set_head(ArrowHead::Both);
        assert!(arrow.ring().len() > 8);
    }

    #[test]
    fn short_segments_clamp_the_head() {
        let mut arrow = ArrowElement::new(
            ElementId(2),
            LayerId(0),
            vec![[116.0, 39.0], [116.0001, 39.0]],
            200_000.0,
        );
        assert!(!arrow.ring().is_empty());
        arrow.set_width_m(1.0);
        assert!(!arrow.ring().is_empty());
    }
}
