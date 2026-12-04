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

    pub fn set_max_lines(&mut self, max_lines: usize) {
        if let Some(label) = self.common.label.as_mut() {
            label.max_lines = Some(max_lines.max(1));
        }
    }

    pub fn set_max_width(&mut self, max_width_px: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.max_width_px = Some(max_width_px.max(1.0));
        }
    }

    pub fn set_path_layout(&mut self, offset_px: f32, letter_spacing_px: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.path_offset_px = offset_px;
            label.path_letter_spacing_px = letter_spacing_px;
        }
    }

    /// Lay text out per character along its path. Clears whole-label follow mode.
    pub fn set_path_text(&mut self, path_text: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.path_text = path_text;
            if path_text {
                label.follow_path = false;
            }
        }
    }

    pub fn set_clip_to_shape(&mut self, clip_to_shape: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.clip_to_shape = clip_to_shape;
        }
    }

    /// Orient the whole label along its path. Clears per-character path text.
    pub fn set_follow_path(&mut self, follow_path: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.follow_path = follow_path;
            if follow_path {
                label.path_text = false;
            }
        }
    }

    pub fn set_rotation(&mut self, rotation_deg: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.rotation_deg = rotation_deg;
        }
    }

    pub fn set_inline(&mut self, inline: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.inline = inline;
            if inline {
                label.leader = false;
            }
        }
    }

    pub fn set_text_outline(&mut self, color: [f32; 4], px: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.text_outline = Some(color);
            label.outline_px = Some(px.max(0.5));
        }
    }

    pub fn set_font_family(&mut self, family: impl Into<String>) {
        if let Some(label) = self.common.label.as_mut() {
            label.font_family = Some(family.into());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_max_lines_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_max_lines(2);
        assert_eq!(label.label().unwrap().max_lines, Some(2));
    }

    #[test]
    fn label_max_width_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_max_width(80.0);
        assert_eq!(label.label().unwrap().max_width_px, Some(80.0));
    }

    #[test]
    fn path_text_layout_has_offset_and_spacing() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_path_layout(3.0, 2.0);
        let spec = label.label().unwrap();
        assert_eq!(spec.path_offset_px, 3.0);
        assert_eq!(spec.path_letter_spacing_px, 2.0);
    }

    #[test]
    fn label_can_layout_text_along_a_path() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_path_text(true);
        assert!(label.label().unwrap().path_text);
    }

    #[test]
    fn path_text_and_follow_path_are_mutually_exclusive() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_follow_path(true);
        label.set_path_text(true);
        assert!(label.label().unwrap().path_text);
        assert!(!label.label().unwrap().follow_path);
        label.set_follow_path(true);
        assert!(!label.label().unwrap().path_text);
    }

    #[test]
    fn label_can_clip_to_the_attached_shape() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_clip_to_shape(true);
        assert!(label.label().unwrap().clip_to_shape);
    }

    #[test]
    fn label_can_follow_the_attached_path() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_follow_path(true);
        assert!(label.label().unwrap().follow_path);
    }

    #[test]
    fn label_rotation_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_rotation(30.0);
        assert_eq!(label.label().unwrap().rotation_deg, 30.0);
    }

    #[test]
    fn label_inline_mode_removes_the_leader() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_inline(true);
        let spec = label.label().unwrap();
        assert!(spec.inline);
        assert!(!spec.leader);
    }

    #[test]
    fn label_text_outline_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_text_outline([0.0, 0.0, 0.0, 1.0], 2.0);
        let spec = label.label().unwrap();
        assert_eq!(spec.text_outline, Some([0.0, 0.0, 0.0, 1.0]));
        assert_eq!(spec.outline_px, Some(2.0));
    }
}
