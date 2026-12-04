//! Line element: an open polyline authored as geographic vertices.

use crate::scene::plot::GeoPolyline;
use crate::scene::plot::element::{DashStyle, Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineArrow {
    #[default]
    None,
    Start,
    End,
    Both,
}

impl LineArrow {
    pub fn start(self) -> bool {
        matches!(self, Self::Start | Self::Both)
    }

    pub fn end(self) -> bool {
        matches!(self, Self::End | Self::Both)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineElement {
    pub common: ElementCommon,
    pub points: Vec<[f64; 2]>,
    /// Stroke pattern; `Solid` unless the document asks for a dashed or dotted
    /// line.
    pub dash: DashStyle,
    pub arrows: LineArrow,
    /// Arrowhead length in metres. Zero disables arrowheads.
    pub arrow_size_m: f64,
    /// Arrowhead width in metres; zero derives it from the length.
    pub arrow_head_width_m: f64,
}

impl LineElement {
    pub fn new(id: ElementId, layer: LayerId, points: Vec<[f64; 2]>) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            points,
            dash: DashStyle::Solid,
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

    pub fn insert_vertex(&mut self, index: usize, point: [f64; 2]) -> bool {
        if index > self.points.len() {
            return false;
        }
        self.points.insert(index, point);
        true
    }

    pub fn remove_vertex(&mut self, index: usize) -> bool {
        if self.points.len() <= 2 || index >= self.points.len() {
            return false;
        }
        self.points.remove(index);
        true
    }

    pub fn move_vertex(&mut self, index: usize, point: [f64; 2]) -> bool {
        match self.points.get_mut(index) {
            Some(vertex) => {
                *vertex = point;
                true
            }
            None => false,
        }
    }

    pub fn vertices(&self) -> &[[f64; 2]] {
        &self.points
    }

    pub fn set_points(&mut self, points: Vec<[f64; 2]>) {
        self.points = points;
    }

    pub fn points_mut(&mut self) -> &mut Vec<[f64; 2]> {
        &mut self.points
    }

    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    pub fn to_geo(&self) -> GeoPolyline {
        GeoPolyline {
            points: self.points.clone(),
            width_px: self.resolved_stroke_px(),
            color: self.resolved_stroke(),
        }
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.points {
            point[0] += dlon;
            point[1] += dlat;
        }
    }

    /// Longitude/latitude bounds, used by box selection.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.points)
    }

    /// Label anchor: the middle vertex of the path, so a long line carries its
    /// label along its body rather than at an end.
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        if self.points.is_empty() {
            return None;
        }
        Some(self.points[self.points.len() / 2])
    }
}

impl Element for LineElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Line
    }
}

/// `[lon_min, lat_min, lon_max, lat_max]`; `None` for an empty path.
pub fn bounds_of(points: &[[f64; 2]]) -> Option<[f64; 4]> {
    let first = points.first()?;
    let mut bounds = [first[0], first[1], first[0], first[1]];
    for point in points {
        bounds[0] = bounds[0].min(point[0]);
        bounds[1] = bounds[1].min(point[1]);
        bounds[2] = bounds[2].max(point[0]);
        bounds[3] = bounds[3].max(point[1]);
    }
    Some(bounds)
}
