//! Label element: a screen-space tag anchored to a geographic point.
//!
//! The label itself is described by [`LabelSpec`] in the shared header, so a
//! point/line/area/icon can also carry a label; this element exists for labels
//! that stand alone (a place name, a unit marker) and is the one that supports
//! dragging by `offset_px`.

use crate::scene::plot::element::{Element, ElementCommon, ElementId, ElementKind, LabelSpec};
use crate::scene::plot::layers::LayerId;

#[derive(Clone, Debug, PartialEq)]
pub struct LabelElement {
    pub common: ElementCommon,
    pub lon: f64,
    pub lat: f64,
}

impl LabelElement {
    pub fn new(id: ElementId, layer: LayerId, lon: f64, lat: f64, spec: LabelSpec) -> Self {
        let mut common = ElementCommon::new(id, layer);
        common.label = Some(spec);
        Self { common, lon, lat }
    }

    pub fn set_position(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.common
            .label
            .get_or_insert_with(LabelSpec::default)
            .text = text.into();
    }

    pub fn set_priority(&mut self, priority: i32) {
        if let Some(label) = self.common.label.as_mut() {
            label.priority = priority;
        }
    }

    pub fn set_offset_px(&mut self, x: f32, y: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.offset_px = [x, y];
        }
    }

    pub fn bounds(&self) -> Option<[f64; 4]> {
        Some([self.lon, self.lat, self.lon, self.lat])
    }

    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }

    /// Drag the label in screen space, keeping the anchor fixed.
    pub fn drag_by(&mut self, dx: f32, dy: f32) -> bool {
        match self.common.label.as_mut() {
            Some(label) => {
                label.offset_px[0] += dx;
                label.offset_px[1] += dy;
                true
            }
            None => false,
        }
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon += dlon;
        self.lat += dlat;
    }

    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }
}

impl Element for LabelElement {
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    fn kind(&self) -> ElementKind {
        ElementKind::Label
    }
}
