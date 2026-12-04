//! Open/closed curves: cubic Bezier and Catmull-Rom (Cardinal).

use crate::math::geo::distance_m;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::{LineArrow, bounds_of};

/// Sampling mode for a [`CurveElement`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveKind {
    /// Cubic Bezier chains: every four points are one segment.
    Bezier,
    /// Catmull-Rom spline through every point.
    Cardinal,
    /// Closed Catmull-Rom spline, filled like an area.
    Closed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurveElement {
    pub common: ElementCommon,
    pub points: Vec<[f64; 2]>,
    pub kind: CurveKind,
    pub dash: DashStyle,
    pub fill_style: FillStyle,
    pub arrows: LineArrow,
    pub arrow_size_m: f64,
    pub arrow_head_width_m: f64,
}

impl CurveElement {
    pub fn new(id: ElementId, layer: LayerId, points: Vec<[f64; 2]>, kind: CurveKind) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            points,
            kind,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
            arrows: LineArrow::None,
            arrow_size_m: 0.0,
            arrow_head_width_m: 0.0,
        }
    }

    pub fn set_arrows(&mut self, arrows: LineArrow, size_m: f64) {
        self.arrows = arrows;
        self.arrow_size_m = size_m.max(0.0);
    }

    pub fn set_arrow_head_width_m(&mut self, width_m: f64) {
        self.arrow_head_width_m = width_m.max(0.0);
    }

    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    pub fn set_points(&mut self, points: Vec<[f64; 2]>) {
        self.points = points;
    }

    pub fn set_kind(&mut self, kind: CurveKind) {
        self.kind = kind;
    }

    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    pub fn is_closed(&self) -> bool {
        self.kind == CurveKind::Closed
    }

    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// Sampled path. Closed curves omit the duplicated closing point.
    pub fn path(&self) -> Vec<[f64; 2]> {
        if self.points.len() < 2 {
            return Vec::new();
        }
        match self.kind {
            CurveKind::Bezier => bezier_path(&self.points),
            CurveKind::Cardinal => cardinal_path(&self.points, false),
            CurveKind::Closed => cardinal_path(&self.points, true),
        }
    }

    pub fn ring(&self) -> Vec<[f64; 2]> {
        if self.is_closed() {
            self.path()
        } else {
            Vec::new()
        }
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.points {
            point[0] = ((point[0] + dlon + 180.0).rem_euclid(360.0)) - 180.0;
            point[1] = (point[1] + dlat).clamp(-90.0, 90.0);
        }
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.path())
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        let path = self.path();
        path.get(path.len() / 2).copied()
    }
}

impl Element for CurveElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Curve
    }
}

fn cardinal_path(points: &[[f64; 2]], closed: bool) -> Vec<[f64; 2]> {
    let count = points.len();
    if count < 2 {
        return points.to_vec();
    }
    let steps = 12;
    let segments = if closed { count } else { count - 1 };
    let mut path = Vec::with_capacity(segments * steps + 1);
    for segment in 0..segments {
        let i1 = segment;
        let i2 = (segment + 1) % count;
        let i0 = if segment == 0 {
            if closed { count - 1 } else { 0 }
        } else {
            segment - 1
        };
        let i3 = if segment + 2 >= count {
            if closed {
                (segment + 2) % count
            } else {
                count - 1
            }
        } else {
            segment + 2
        };
        let p0 = points[i0];
        let p1 = points[i1];
        let p2 = points[i2];
        let p3 = points[i3];
        for step in 0..steps {
            let t = step as f64 / steps as f64;
            path.push(catmull_rom(p0, p1, p2, p3, t));
        }
    }
    if !closed {
        path.push(points[count - 1]);
    }
    path
}

fn catmull_rom(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> [f64; 2] {
    let reference = p1[0];
    let x0 = nearest(p0[0], reference);
    let x1 = nearest(p1[0], reference);
    let x2 = nearest(p2[0], reference);
    let x3 = nearest(p3[0], reference);
    let t2 = t * t;
    let t3 = t2 * t;
    let x = 0.5
        * ((2.0 * x1)
            + (-x0 + x2) * t
            + (2.0 * x0 - 5.0 * x1 + 4.0 * x2 - x3) * t2
            + (-x0 + 3.0 * x1 - 3.0 * x2 + x3) * t3);
    let y = 0.5
        * ((2.0 * p1[1])
            + (-p0[1] + p2[1]) * t
            + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
            + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3);
    [
        ((x + 180.0).rem_euclid(360.0)) - 180.0,
        y.clamp(-90.0, 90.0),
    ]
}

fn bezier_path(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if points.len() < 4 {
        return points.to_vec();
    }
    let steps = 16;
    let mut path = vec![points[0]];
    let mut start = 0;
    while start + 3 < points.len() {
        let p0 = points[start];
        let p1 = points[start + 1];
        let p2 = points[start + 2];
        let p3 = points[start + 3];
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            let u = 1.0 - t;
            let reference = p1[0];
            let x = u * u * u * p0[0]
                + 3.0 * u * u * t * nearest(p1[0], reference)
                + 3.0 * u * t * t * nearest(p2[0], reference)
                + t * t * t * nearest(p3[0], reference);
            let y = u * u * u * p0[1]
                + 3.0 * u * u * t * p1[1]
                + 3.0 * u * t * t * p2[1]
                + t * t * t * p3[1];
            path.push([
                ((x + 180.0).rem_euclid(360.0)) - 180.0,
                y.clamp(-90.0, 90.0),
            ]);
        }
        start += 3;
    }
    path
}

fn nearest(lon: f64, reference: f64) -> f64 {
    lon + 360.0 * ((reference - lon) / 360.0).round()
}

#[allow(dead_code)]
fn length(path: &[[f64; 2]]) -> f64 {
    path.windows(2)
        .map(|pair| distance_m(pair[0], pair[1]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points() -> Vec<[f64; 2]> {
        vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5], [119.0, 40.5]]
    }

    #[test]
    fn all_kinds_sample_valid_paths() {
        for kind in [CurveKind::Bezier, CurveKind::Cardinal, CurveKind::Closed] {
            let curve = CurveElement::new(ElementId(1), LayerId(0), points(), kind);
            let path = curve.path();
            assert!(path.len() > 8);
            assert!(
                path.iter()
                    .all(|point| point[0].is_finite() && point[1].is_finite())
            );
            assert!(curve.bounds().is_some());
        }
    }

    #[test]
    fn closed_curve_produces_a_ring() {
        let curve = CurveElement::new(ElementId(2), LayerId(0), points(), CurveKind::Closed);
        assert!(curve.is_closed());
        assert_eq!(curve.ring().len(), curve.path().len());
    }
}
