//! Shared element header, emphasis and label specification.
//!
//! Every plot element (point, line, area, icon, label) embeds an
//! [`ElementCommon`] and implements [`Element`], so the same method names exist
//! on every type: `id`, `kind`, `layer`, `groups`, `enabled`, `visible`,
//! `emphasis`, `label` and their setters. Layer and group membership are data;
//! the resolution rule lives in [`crate::scene::plot::layers`].

use crate::scene::plot::image_pattern::ImagePatternId;
use crate::scene::plot::layers::{GroupId, LayerId};

/// Stable element identifier, unique for the life of a document.
use std::borrow::Borrow;
use std::sync::Arc;

/// Host-owned identifier used to upsert an element without keeping an
/// `ElementId` around.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BusinessId(Arc<str>);

impl BusinessId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for BusinessId {
    fn from(value: &str) -> Self {
        Self(Arc::from(value))
    }
}

impl From<String> for BusinessId {
    fn from(value: String) -> Self {
        Self(Arc::from(value))
    }
}

impl From<Arc<str>> for BusinessId {
    fn from(value: Arc<str>) -> Self {
        Self(value)
    }
}

impl AsRef<str> for BusinessId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for BusinessId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for BusinessId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(pub u64);

/// What an element draws. The value doubles as the draw phase inside a layer:
/// areas first, then lines, then points, then icons, then labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElementKind {
    Area,
    Arrow,
    Rectangle,
    Ellipse,
    Arc,
    Curve,
    SearchArea,
    Sector,
    Line,
    Point,
    Icon,
    Label,
}

impl ElementKind {
    pub const ALL: [Self; 12] = [
        Self::Area,
        Self::Arrow,
        Self::Rectangle,
        Self::Ellipse,
        Self::Arc,
        Self::Curve,
        Self::SearchArea,
        Self::Sector,
        Self::Line,
        Self::Point,
        Self::Icon,
        Self::Label,
    ];

    /// Draw phase inside a layer: lower values are drawn first.
    pub fn phase(self) -> u8 {
        match self {
            Self::Area
            | Self::Arrow
            | Self::Rectangle
            | Self::Ellipse
            | Self::Curve
            | Self::SearchArea
            | Self::Sector => 0,
            Self::Arc => 1,
            Self::Line => 1,
            Self::Point => 2,
            Self::Icon => 3,
            Self::Label => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Area => "area",
            Self::Arrow => "arrow",
            Self::Rectangle => "rectangle",
            Self::Ellipse => "ellipse",
            Self::Arc => "arc",
            Self::Curve => "curve",
            Self::SearchArea => "search_area",
            Self::Sector => "sector",
            Self::Line => "line",
            Self::Point => "point",
            Self::Icon => "icon",
            Self::Label => "label",
        }
    }
}

/// How an element is emphasised by selection or hover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Emphasis {
    #[default]
    None,
    Hover,
    Selected,
    /// Extra emphasis level, used by callers that rank highlights themselves.
    Level(u8),
}

impl Emphasis {
    pub fn is_emphasised(self) -> bool {
        self != Self::None
    }

    /// Fill colour multiplier (and stroke width multiplier) for this emphasis.
    pub fn weight(self) -> f32 {
        match self {
            Self::None => 1.0,
            Self::Hover => 1.35,
            Self::Selected => 2.0,
            Self::Level(level) => 1.0 + level as f32 * 0.2,
        }
    }
}

/// Stroke line pattern, shared by line elements and area/ring outlines. Lengths
/// are in metres so a pattern keeps its meaning as the view zooms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DashStyle {
    Solid,
    /// `dash_m` painted, `gap_m` blank.
    Dashed {
        dash_m: f32,
        gap_m: f32,
    },
    /// Round dots of `dash_m` diameter separated by `gap_m`.
    Dotted {
        dash_m: f32,
        gap_m: f32,
    },
}

impl Default for DashStyle {
    fn default() -> Self {
        Self::Solid
    }
}

impl DashStyle {
    pub fn is_solid(self) -> bool {
        matches!(self, Self::Solid)
    }

    /// Shader code: `0` solid, `1` dashed, `2` dotted.
    pub fn code(self) -> f32 {
        match self {
            Self::Solid => 0.0,
            Self::Dashed { .. } => 1.0,
            Self::Dotted { .. } => 2.0,
        }
    }

    /// `(dash_m, gap_m)`; `(0, 0)` for a solid stroke.
    pub fn metrics(self) -> (f32, f32) {
        match self {
            Self::Solid => (0.0, 0.0),
            Self::Dashed { dash_m, gap_m } | Self::Dotted { dash_m, gap_m } => {
                (dash_m.max(1.0), gap_m.max(1.0))
            }
        }
    }
}

/// Pattern painted inside an area fill. Spacing and thickness are in screen
/// pixels, so a hatch reads the same at every zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FillStyle {
    Solid,
    /// Parallel lines: `spacing_px` apart, `thickness_px` wide, `angle_deg` from
    /// the screen x axis.
    Hatch {
        spacing_px: f32,
        thickness_px: f32,
        angle_deg: f32,
    },
    /// Two hatch families, the second rotated by 90°.
    CrossHatch {
        spacing_px: f32,
        thickness_px: f32,
        angle_deg: f32,
    },
    /// Dot grid.
    Dots {
        spacing_px: f32,
        radius_px: f32,
    },
    /// Two-color linear gradient. Interpolated per vertex, so it works on any
    /// fill geometry without a second colour attribute.
    LinearGradient {
        start: [f32; 4],
        end: [f32; 4],
        angle_deg: f32,
    },
    /// Screen-space checkerboard texture; `cell_px` is one square.
    Checker {
        cell_px: f32,
    },
    /// Bitmap pattern, authored through `PlotDocument::add_image_pattern_*`.
    Image {
        /// Active document bitmap.
        pattern: ImagePatternId,
        /// Number of texture repeats along each axis; `1.0` is one image.
        tile: f32,
        /// UV offset, in texture units.
        offset: [f32; 2],
        /// UV rotation around the image centre, degrees.
        rotation_deg: f32,
    },
}

impl Default for FillStyle {
    fn default() -> Self {
        Self::Solid
    }
}

impl FillStyle {
    /// Shader code: `0` solid, `1` hatch, `2` cross hatch, `3` dots.
    pub fn code(self) -> f32 {
        match self {
            Self::Solid => 0.0,
            Self::Hatch { .. } => 1.0,
            Self::CrossHatch { .. } => 2.0,
            Self::Dots { .. } => 3.0,
            Self::LinearGradient { .. } => 0.0,
            Self::Checker { .. } => 4.0,
            Self::Image { .. } => 0.0,
        }
    }

    /// `[code, spacing_px, thickness_or_radius_px, angle_radians]` as uploaded
    /// per fill vertex.
    pub fn params(self) -> [f32; 4] {
        match self {
            Self::Solid => [0.0, 0.0, 0.0, 0.0],
            Self::Hatch {
                spacing_px,
                thickness_px,
                angle_deg,
            } => [
                1.0,
                spacing_px.max(2.0),
                thickness_px.clamp(0.5, 8.0),
                angle_deg.to_radians(),
            ],
            Self::CrossHatch {
                spacing_px,
                thickness_px,
                angle_deg,
            } => [
                2.0,
                spacing_px.max(2.0),
                thickness_px.clamp(0.5, 8.0),
                angle_deg.to_radians(),
            ],
            Self::Dots {
                spacing_px,
                radius_px,
            } => [3.0, spacing_px.max(3.0), radius_px.clamp(0.5, 8.0), 0.0],
            Self::LinearGradient { .. } => [0.0, 0.0, 0.0, 0.0],
            Self::Checker { cell_px } => [4.0, cell_px.max(2.0), 0.0, 0.0],
            Self::Image { .. } => [0.0, 0.0, 0.0, 0.0],
        }
    }
}

/// Per-element style shared by every element type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommonStyle {
    pub fill: [f32; 4],
    pub stroke: [f32; 4],
    pub stroke_px: f32,
}

impl Default for CommonStyle {
    fn default() -> Self {
        Self {
            fill: [0.25, 0.62, 0.92, 0.55],
            stroke: [0.55, 0.85, 1.0, 1.0],
            stroke_px: 2.0,
        }
    }
}

impl CommonStyle {
    /// Emphasised fill: brighter for a selected element, with the alpha kept so
    /// overlapping fills stay readable.
    pub fn emphasised_fill(self, emphasis: Emphasis) -> [f32; 4] {
        let weight = emphasis.weight();
        [
            (self.fill[0] * weight).min(1.0),
            (self.fill[1] * weight).min(1.0),
            (self.fill[2] * weight).min(1.0),
            (self.fill[3] * weight).min(1.0),
        ]
    }

    pub fn emphasised_stroke(self, emphasis: Emphasis) -> [f32; 4] {
        let weight = emphasis.weight();
        [
            (self.stroke[0] * weight).min(1.0),
            (self.stroke[1] * weight).min(1.0),
            (self.stroke[2] * weight).min(1.0),
            self.stroke[3],
        ]
    }

    pub fn emphasised_stroke_px(self, emphasis: Emphasis) -> f32 {
        self.stroke_px * emphasis.weight()
    }
}

/// One row of a detail table.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelRow {
    pub key: String,
    pub value: String,
}

/// How a label is shown: the short tag only, or the full table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelMode {
    #[default]
    Simple,
    Detail,
}

/// A label attached to an element.
///
/// `anchor` is the geographic point the label points at; `offset_px` is a screen
/// space displacement applied after projection (so dragging a label never moves
/// the element). `columns` is the requested number of detail columns.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelSpec {
    pub text: String,
    pub title: String,
    pub rows: Vec<LabelRow>,
    pub columns: u32,
    pub offset_px: [f32; 2],
    /// Higher values win the label declutter pass before lower ones.
    pub priority: i32,
    /// Whole-label rotation in degrees around its centre.
    pub rotation_deg: f32,
    /// Orient the whole label along the attached line/curve direction.
    ///
    /// `path_text` takes precedence when both are set.
    pub follow_path: bool,
    /// Keep only glyphs whose centre is inside the attached filled shape.
    /// Plate and border are suppressed in this mode.
    pub clip_to_shape: bool,
    /// Lay each character along the attached line/curve path.
    ///
    /// This is the per-character variant of `follow_path`; setting it clears
    /// `follow_path`. Plate, border and leader are suppressed.
    pub path_text: bool,
    /// Perpendicular offset from the path for path text.
    pub path_offset_px: f32,
    /// Extra spacing between path-text characters.
    pub path_letter_spacing_px: f32,
    /// Trim each body line with an ellipsis when it exceeds this width.
    ///
    /// Applies to plate/inline labels only; path text uses the path length.
    pub max_width_px: Option<f32>,
    /// Maximum number of rendered lines; later lines are dropped.
    pub max_lines: Option<usize>,
    pub mode: LabelMode,
    pub visible: bool,
    /// Draw the leader line from the label box to `anchor`.
    pub leader: bool,
    /// Inline mode: no plate/border, text is drawn directly at the anchor.
    pub inline: bool,
    /// Element-local style override; `None` inherits the element style.
    pub style: Option<CommonStyle>,
    /// Text size in pixels; `None` uses the pass default (13 px).
    pub font_px: Option<f32>,
    /// Font family name; `None` uses the viewer's loaded family.
    pub font_family: Option<String>,
    /// Detail-table title size in pixels; `None` uses `font_px + 1`.
    pub title_px: Option<f32>,
    /// Plate fill; `None` uses the default glass colour.
    pub plate: Option<[f32; 4]>,
    /// Plate border; `None` uses the default border colour.
    pub border: Option<[f32; 4]>,
    /// Body text colour; `None` uses near-white.
    pub text_color: Option<[f32; 4]>,
    /// Optional glyph outline colour; drawn under the body text.
    pub text_outline: Option<[f32; 4]>,
    /// Glyph outline thickness in pixels; `None` uses 1.5.
    pub outline_px: Option<f32>,
    /// Title colour; `None` uses the body text colour.
    pub title_color: Option<[f32; 4]>,
    /// Inner padding in pixels; `None` uses 6 x 4.
    pub padding: Option<[f32; 2]>,
    /// Leader-line colour; `None` uses the border colour.
    pub leader_color: Option<[f32; 4]>,
    /// Leader-line width in pixels; `None` uses 1 px.
    pub leader_px: Option<f32>,
}

impl Default for LabelSpec {
    fn default() -> Self {
        Self {
            text: String::new(),
            title: String::new(),
            rows: Vec::new(),
            columns: 1,
            offset_px: [0.0, 0.0],
            priority: 0,
            rotation_deg: 0.0,
            follow_path: false,
            clip_to_shape: false,
            path_text: false,
            path_offset_px: 0.0,
            path_letter_spacing_px: 0.0,
            max_width_px: None,
            max_lines: None,
            mode: LabelMode::Simple,
            visible: true,
            leader: true,
            inline: false,
            style: None,
            font_px: None,
            font_family: None,
            title_px: None,
            plate: None,
            border: None,
            text_color: None,
            text_outline: None,
            outline_px: None,
            title_color: None,
            padding: None,
            leader_color: None,
            leader_px: None,
        }
    }
}

impl LabelSpec {
    pub fn simple(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn table(
        title: impl Into<String>,
        rows: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        columns: u32,
    ) -> Self {
        let title = title.into();
        let rows: Vec<LabelRow> = rows
            .into_iter()
            .map(|(key, value)| LabelRow {
                key: key.into(),
                value: value.into(),
            })
            .collect();
        Self {
            text: title.clone(),
            title,
            rows,
            columns: columns.max(1),
            mode: LabelMode::Detail,
            ..Self::default()
        }
    }

    pub fn has_detail(&self) -> bool {
        !self.title.is_empty() || !self.rows.is_empty()
    }

    /// Number of rows per column for the detail layout.
    pub fn rows_per_column(&self) -> usize {
        if self.columns == 0 {
            return self.rows.len();
        }
        self.rows.len().div_ceil(self.columns as usize)
    }
}

/// The header every element carries.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementCommon {
    pub id: ElementId,
    /// Host-owned upsert key, when the element was created through an upsert.
    pub business: Option<BusinessId>,
    pub layer: LayerId,
    /// Draw order inside the layer; lower values are drawn first.
    pub order: i32,
    pub groups: Vec<GroupId>,
    /// Turned on by the caller; a disabled element never draws or picks.
    pub enabled: bool,
    /// Per-element visibility, independent of the layer and groups.
    pub visible: bool,
    pub emphasis: Emphasis,
    pub style: CommonStyle,
    pub label: Option<LabelSpec>,
}

impl ElementCommon {
    pub fn new(id: ElementId, layer: LayerId) -> Self {
        Self {
            id,
            business: None,
            layer,
            order: 0,
            groups: Vec::new(),
            enabled: true,
            visible: true,
            emphasis: Emphasis::None,
            style: CommonStyle::default(),
            label: None,
        }
    }
}

/// The API every element type shares, with identical method names.
///
/// The trait deliberately exposes only the header. Geometry stays on each
/// concrete type, so adding an element type cannot change the shared surface.
pub trait Element {
    fn common(&self) -> &ElementCommon;
    fn common_mut(&mut self) -> &mut ElementCommon;
    fn kind(&self) -> ElementKind;

    fn id(&self) -> ElementId {
        self.common().id
    }

    fn layer(&self) -> LayerId {
        self.common().layer
    }

    fn set_layer(&mut self, layer: LayerId) {
        self.common_mut().layer = layer;
    }

    fn order(&self) -> i32 {
        self.common().order
    }

    fn set_order(&mut self, order: i32) {
        self.common_mut().order = order;
    }

    fn groups(&self) -> &[GroupId] {
        &self.common().groups
    }

    fn set_groups(&mut self, groups: impl IntoIterator<Item = GroupId>) {
        self.common_mut().groups = groups.into_iter().collect();
    }

    fn add_group(&mut self, group: GroupId) {
        let common = self.common_mut();
        if !common.groups.contains(&group) {
            common.groups.push(group);
        }
    }

    fn remove_group(&mut self, group: GroupId) {
        self.common_mut()
            .groups
            .retain(|candidate| *candidate != group);
    }

    fn clear_groups(&mut self) {
        self.common_mut().groups.clear();
    }

    fn enabled(&self) -> bool {
        self.common().enabled
    }

    fn is_enabled(&self) -> bool {
        self.common().enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.common_mut().enabled = enabled;
    }

    fn is_visible(&self) -> bool {
        self.common().visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.common_mut().visible = visible;
    }

    fn emphasis(&self) -> Emphasis {
        self.common().emphasis
    }

    fn set_emphasis(&mut self, emphasis: Emphasis) {
        self.common_mut().emphasis = emphasis;
    }

    fn label(&self) -> Option<&LabelSpec> {
        self.common().label.as_ref()
    }

    fn label_mut(&mut self) -> Option<&mut LabelSpec> {
        self.common_mut().label.as_mut()
    }

    fn set_label(&mut self, label: Option<LabelSpec>) {
        self.common_mut().label = label;
    }

    fn style(&self) -> CommonStyle {
        self.common().style
    }

    fn set_style(&mut self, style: CommonStyle) {
        self.common_mut().style = style;
    }

    fn style_mut(&mut self) -> &mut CommonStyle {
        &mut self.common_mut().style
    }

    fn set_fill(&mut self, fill: [f32; 4]) {
        self.common_mut().style.fill = fill;
    }

    fn set_stroke(&mut self, stroke: [f32; 4]) {
        self.common_mut().style.stroke = stroke;
    }

    fn set_stroke_px(&mut self, stroke_px: f32) {
        self.common_mut().style.stroke_px = stroke_px;
    }

    fn business_id(&self) -> Option<&BusinessId> {
        self.common().business.as_ref()
    }

    /// Fill and stroke resolved for the current emphasis.
    fn resolved_fill(&self) -> [f32; 4] {
        self.common().style.emphasised_fill(self.common().emphasis)
    }

    fn resolved_stroke(&self) -> [f32; 4] {
        self.common()
            .style
            .emphasised_stroke(self.common().emphasis)
    }

    fn resolved_stroke_px(&self) -> f32 {
        self.common()
            .style
            .emphasised_stroke_px(self.common().emphasis)
    }
}

#[cfg(test)]
mod priority_tests {
    use super::*;

    #[test]
    fn labels_can_select_a_font_family() {
        let mut label = LabelSpec::simple("target");
        assert_eq!(label.font_family, None);
        label.font_family = Some("Microsoft YaHei".to_owned());
        assert_eq!(label.font_family.as_deref(), Some("Microsoft YaHei"));
    }

    #[test]
    fn labels_default_to_zero_priority_and_can_be_ranked() {
        let mut label = LabelSpec::simple("target");
        assert_eq!(label.priority, 0);
        label.priority = 10;
        assert_eq!(label.priority, 10);
    }
}
