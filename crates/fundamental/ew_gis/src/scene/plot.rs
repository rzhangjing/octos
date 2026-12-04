//! Batched vector plotting: point markers, polylines, polygon fills, circles
//! and sectors, authored in geographic coordinates and drawn both on the 2D
//! plane and on the 3D globe.
//!
//! One geographic description ([`DemoShapes`]) is projected into the render
//! space of the active mode:
//!
//! * `Plane` 閳?equirectangular plane metres relative to a fixed demo anchor,
//!   with `z = 0` for every vertex (the tile plane is exactly coplanar).
//! * `Globe` 閳?absolute WGS84 ECEF on the same ellipsoid the globe mesh uses,
//!   lifted a few hundred metres so the shell never wins the depth test.
//!
//! The overlay is exactly three GPU batches 閳?fill triangles, instanced line
//! segments, instanced point quads 閳?so it costs three draw calls. The geometry
//! is rebuilt only when the scene mode (or the reference ellipsoid) changes or
//! the document is edited (selection, drag, delete, undo); camera motion only
//! rewrites the shared plot uniform, the same policy the globe mesh follows.
//!
//! ## Curvature and the 3D lift
//!
//! A flat triangle cannot hug an ellipsoid. Fills are therefore tessellated in
//! *geographic* space with [`FILL_RADIAL_STEPS`] concentric rings, and long line
//! segments are split every [`MAX_CHORD_M`] metres, so the deepest chord sag for
//! the demo shapes (~250 km radius) stays around 100 m. The three layers are
//! lifted by [`LIFT_FILL_M`] / [`LIFT_LINE_M`] / [`LIFT_POINT_M`] on the globe;
//! the tradeoff is up to that much parallax when orbiting at the closest allowed
//! altitude, where shapes of this size are off screen anyway. A denser,
//! screen-space-adaptive tessellation is deliberately deferred.
//!
//! ## Document, selection and editing
//!
//! [`PlotDocument`] owns the authoring data ([`DemoShapes`]) plus a stable
//! [`ShapeId`] per shape, the current selection and an undo stack. Every edit
//! (drag, delete) is a whole-document snapshot at demo scale, which is cheap
//! and cannot desynchronise the parallel id tables. The render geometry is
//! rebuilt from the document (3 draw calls, ~0.3-0.5 ms for the demo); picking
//! and drag conversion live in [`crate::scene::pick`] and never touch the GPU.

use std::collections::{HashMap, HashSet};
use std::mem::size_of;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::gpu::GpuContext;
use crate::math::camera::{GlobeView, PlaneCamera};
use crate::math::geo::{
    EARTH_CIRCUMFERENCE, Ellipsoid, distance_m, lonlat_to_plane, plane_to_lonlat, sphere_offset,
};
use crate::scene::SceneMode;
use crate::scene::icons::demo_altitude;

pub mod arc;
pub mod area;
pub mod curve;
pub mod ellipse;
pub mod arrow;
pub mod element;
pub use element::BusinessId;
pub mod icon;
pub mod icon_image;
pub mod image_pattern;
pub mod label;
pub mod layers;
pub mod line;
pub mod point;
pub mod rectangle;
pub mod search_area;
pub mod sector;

pub use arc::ArcElement;
pub use area::AreaElement;
pub use curve::{CurveElement, CurveKind};
pub use ellipse::EllipseElement;
pub use arrow::{ArrowElement, ArrowHead};
pub use element::{
    CommonStyle, DashStyle, Element, ElementCommon, ElementId, ElementKind, Emphasis, FillStyle,
    LabelMode, LabelRow, LabelSpec,
};
pub use icon::IconElement;
pub use image_pattern::ImagePattern;
pub use label::LabelElement;
pub use layers::{BlendMode, Group, GroupId, Layer, LayerId, Layers};
pub use line::{LineArrow, LineElement};
pub use point::{PointElement, PointShape};
pub use rectangle::RectangleElement;
pub use search_area::{SearchAreaElement, SearchAreaKind};
pub use sector::SectorElement;

/// Maximum number of parent edges above an element.
pub const MAX_HIERARCHY_DEPTH: usize = 8;

/// Why a parent relationship could not be established.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HierarchyError {
    NotFound,
    SelfParent,
    Cycle,
    TooDeep,
}

/// How a set of element ids updates the current selection.
/// Errors from line/area vertex editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexEditError {
    NotFound,
    WrongKind,
    IndexOutOfBounds,
    TooFewVertices,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    Replace,
    Add,
    Toggle,
}

/// An element-level undo step. Only the elements touched by a transaction are
/// cloned, so a style/vertex edit does not snapshot the whole scene.
#[derive(Clone, Debug)]
struct ElementEdit {
    before: Vec<PlotElement>,
    after: Vec<PlotElement>,
}

/// A batch of elements that was added or removed as one undo step.
#[derive(Clone, Debug)]
struct ElementSetEdit {
    elements: Vec<PlotElement>,
    parents: Vec<(ElementId, Option<ElementId>)>,
    business: Vec<(BusinessId, ElementId)>,
    selection_before: Vec<ElementId>,
    selection_after: Vec<ElementId>,
    added: bool,
}

#[derive(Clone, Debug)]
struct GroupEdit {
    group: Group,
    before: Vec<PlotElement>,
    after: Vec<PlotElement>,
    selection_before: Vec<ElementId>,
    selection_after: Vec<ElementId>,
    added: bool,
}

#[derive(Clone, Debug)]
enum ElementCommand {
    Modified(ElementEdit),
    Set(ElementSetEdit),
    Group(GroupEdit),
}

#[derive(Clone, Debug, Default)]
struct ElementHierarchy {
    parent: HashMap<ElementId, ElementId>,
    children: HashMap<ElementId, Vec<ElementId>>,
}

impl ElementHierarchy {
    fn clear(&mut self) {
        self.parent.clear();
        self.children.clear();
    }

    fn detach(&mut self, child: ElementId) {
        if let Some(old_parent) = self.parent.remove(&child)
            && let Some(children) = self.children.get_mut(&old_parent)
        {
            children.retain(|candidate| *candidate != child);
            if children.is_empty() {
                self.children.remove(&old_parent);
            }
        }
    }

    fn attach(&mut self, child: ElementId, parent: ElementId) {
        self.parent.insert(child, parent);
        self.children.entry(parent).or_default().push(child);
    }

    fn descendants(&self, id: ElementId) -> Vec<ElementId> {
        let mut result = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if let Some(children) = self.children.get(&current) {
                for child in children {
                    result.push(*child);
                    stack.push(*child);
                }
            }
        }
        result
    }

    fn depth(&self, mut id: ElementId) -> usize {
        let mut depth = 0;
        while let Some(parent) = self.parent.get(&id) {
            depth += 1;
            id = *parent;
            if depth > MAX_HIERARCHY_DEPTH {
                break;
            }
        }
        depth
    }

    fn subtree_depth(&self, id: ElementId) -> usize {
        let mut max_depth = 0;
        let mut stack = vec![(id, 0usize)];
        while let Some((current, depth)) = stack.pop() {
            max_depth = max_depth.max(depth);
            if let Some(children) = self.children.get(&current) {
                for child in children {
                    stack.push((*child, depth + 1));
                }
            }
        }
        max_depth
    }
}

/// One authoring element. Each type keeps its own struct and file; the enum is
/// only the storage slot so a document can hold a mixed list without dyn
/// dispatch on the hot tessellation path.
#[derive(Clone, Debug)]
pub enum PlotElement {
    Point(PointElement),
    Line(LineElement),
    Area(AreaElement),
    Arrow(ArrowElement),
    Rectangle(RectangleElement),
    Ellipse(EllipseElement),
    Arc(ArcElement),
    Curve(CurveElement),
    SearchArea(SearchAreaElement),
    Sector(SectorElement),
    Icon(IconElement),
    Label(LabelElement),
}

impl Element for PlotElement {
    fn common(&self) -> &ElementCommon {
        match self {
            Self::Point(element) => element.common(),
            Self::Line(element) => element.common(),
            Self::Area(element) => element.common(),
            Self::Arrow(element) => element.common(),
            Self::Rectangle(element) => element.common(),
            Self::Ellipse(element) => element.common(),
            Self::Arc(element) => element.common(),
            Self::Curve(element) => element.common(),
            Self::SearchArea(element) => element.common(),
            Self::Sector(element) => element.common(),
            Self::Icon(element) => element.common(),
            Self::Label(element) => element.common(),
        }
    }

    fn common_mut(&mut self) -> &mut ElementCommon {
        match self {
            Self::Point(element) => element.common_mut(),
            Self::Line(element) => element.common_mut(),
            Self::Area(element) => element.common_mut(),
            Self::Arrow(element) => element.common_mut(),
            Self::Rectangle(element) => element.common_mut(),
            Self::Ellipse(element) => element.common_mut(),
            Self::Arc(element) => element.common_mut(),
            Self::Curve(element) => element.common_mut(),
            Self::SearchArea(element) => element.common_mut(),
            Self::Sector(element) => element.common_mut(),
            Self::Icon(element) => element.common_mut(),
            Self::Label(element) => element.common_mut(),
        }
    }

    fn kind(&self) -> ElementKind {
        match self {
            Self::Point(element) => element.kind(),
            Self::Line(element) => element.kind(),
            Self::Area(element) => element.kind(),
            Self::Arrow(element) => element.kind(),
            Self::Rectangle(element) => element.kind(),
            Self::Ellipse(element) => element.kind(),
            Self::Arc(element) => element.kind(),
            Self::Curve(element) => element.kind(),
            Self::SearchArea(element) => element.kind(),
            Self::Sector(element) => element.kind(),
            Self::Icon(element) => element.kind(),
            Self::Label(element) => element.kind(),
        }
    }
}

impl PlotElement {
    /// Longitude/latitude anchor a label is attached to: the element position
    /// for points/icons/labels, the ring centre for areas and the midpoint of
    /// the polyline for lines.
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        match self {
            Self::Point(element) => Some(element.position()),
            Self::Icon(element) => Some(element.position()),
            Self::Label(element) => Some(element.position()),
            Self::Line(element) => element.label_anchor(),
            Self::Area(element) => element.label_anchor(),
            Self::Arrow(element) => element.label_anchor(),
            Self::Rectangle(element) => element.label_anchor(),
            Self::Ellipse(element) => element.label_anchor(),
            Self::Arc(element) => element.label_anchor(),
            Self::Curve(element) => element.label_anchor(),
            Self::SearchArea(element) => element.label_anchor(),
            Self::Sector(element) => element.label_anchor(),
        }
    }

    /// Longitude/latitude bounds `[lon_min, lat_min, lon_max, lat_max]`, used by
    /// box selection. Points, icons and labels are a single position.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        match self {
            Self::Point(element) => {
                let [lon, lat] = element.position();
                Some([lon, lat, lon, lat])
            }
            Self::Line(element) => element.bounds(),
            Self::Area(element) => element.bounds(),
            Self::Arrow(element) => element.bounds(),
            Self::Rectangle(element) => element.bounds(),
            Self::Ellipse(element) => element.bounds(),
            Self::Arc(element) => element.bounds(),
            Self::Curve(element) => element.bounds(),
            Self::SearchArea(element) => element.bounds(),
            Self::Sector(element) => element.bounds(),
            Self::Icon(element) => {
                let [lon, lat] = element.position();
                Some([lon, lat, lon, lat])
            }
            Self::Label(element) => {
                let [lon, lat] = element.position();
                Some([lon, lat, lon, lat])
            }
        }
    }

    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        match self {
            Self::Point(element) => element.translate(dlon, dlat),
            Self::Line(element) => element.translate(dlon, dlat),
            Self::Area(element) => element.translate(dlon, dlat),
            Self::Arrow(element) => element.translate(dlon, dlat),
            Self::Rectangle(element) => element.translate(dlon, dlat),
            Self::Ellipse(element) => element.translate(dlon, dlat),
            Self::Arc(element) => element.translate(dlon, dlat),
            Self::Curve(element) => element.translate(dlon, dlat),
            Self::SearchArea(element) => element.translate(dlon, dlat),
            Self::Sector(element) => element.translate(dlon, dlat),
            Self::Icon(element) => element.translate(dlon, dlat),
            Self::Label(element) => element.translate(dlon, dlat),
        }
    }
}

/// Geographic centre of the demo group. It sits between the two default views
/// (2D centre 120E 30N, 3D sub-camera 110E 25N) so the shapes are visible in
/// both without moving the camera.
pub const DEMO_CENTER_LON: f64 = 115.0;
pub const DEMO_CENTER_LAT: f64 = 27.5;
/// Number of demo point markers (a 20 x 10 jittered grid).
pub const DEMO_POINT_COUNT: usize = 200;
pub const DEMO_LINE_WIDTH_PX: f32 = 3.0;
pub const DEMO_CIRCLE_RADIUS_M: f64 = 200_000.0;
pub const DEMO_SECTOR_RADIUS_M: f64 = 250_000.0;
pub const DEMO_SECTOR_START_DEG: f64 = 30.0;
pub const DEMO_SECTOR_END_DEG: f64 = 120.0;

/// Full-circle fill tessellation (angular samples).
const CIRCLE_SEGMENTS: usize = 72;
/// Concentric rings per fill fan; keeps the chord sag of a 250 km shape near
/// 100 m instead of ~800 m for a single fan.
const FILL_RADIAL_STEPS: usize = 3;
/// Longest line chord on the globe before it is subdivided.
const MAX_CHORD_M: f64 = 40_000.0;

/// Metric lift of the three plot layers above the ellipsoid surface. Larger
/// than the deepest chord sag, far smaller than the icon overlay's altitude.
const LIFT_FILL_M: f64 = 250.0;
const LIFT_LINE_M: f64 = 320.0;
const LIFT_POINT_M: f64 = 420.0;

/// 2D clip-space depth bias bounds, see [`plane_depth_bias`].
const PLANE_BIAS_MIN: f32 = 2.5e-7;
const PLANE_BIAS_MAX: f32 = 5.0e-7;
const PLANE_BIAS_STEP: f32 = 3.0e-7;
/// 3D clip-space depth bias for fill / line / point, ordered so each higher
/// layer wins over the one below it. A constant clip bias scales with distance,
/// which keeps a 250 m fill lift visible at a 9,000 km eye altitude where one
/// f32 depth step is kilometres of ground; at close range it is only metres.
const GLOBE_BIAS: [f32; 3] = [1.0e-3, 2.0e-3, 3.0e-3];

/// One instanced point marker. `center.w` is the marker diameter in pixels,
/// which keeps it constant on screen at any zoom. `params.x` selects the marker
/// shape (`0` disc, `1` square, `2` diamond) so one pipeline covers all three.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotPointInstance {
    pub center: [f32; 4],
    pub color: [f32; 4],
    pub params: [f32; 4],
}

/// One instanced screen-space line segment. `a.w` is the half width in pixels;
/// `params` carries the dash pattern: `x` = style (0 solid, 1 dashed, 2 dotted),
/// `y` = dash length in metres, `z` = gap length in metres, `w` = phase in metres
/// accumulated along the polyline so the pattern runs on across joins.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotLineInstance {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub color: [f32; 4],
    pub params: [f32; 4],
}

/// One fill vertex: world position, a per-vertex colour and the fill pattern:
/// `x` = style (0 solid, 1 hatch, 2 cross hatch, 3 dots), `y` = spacing in
/// pixels, `z` = line thickness / dot radius in pixels, `w` = angle in radians.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
    pub params: [f32; 4],
    /// Atlas/texture coordinates for image fills; unused by pattern styles.
    pub uv: [f32; 2],
}

/// Reporting counters for one built frame of plot geometry.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlotStats {
    pub points: usize,
    pub segments: usize,
    pub fill_triangles: usize,
    pub fill_vertices: usize,
    /// Number of completed geometry rebuilds since startup.
    pub rebuilds: u64,
    /// CPU time of the most recent rebuild (tessellation + buffer upload).
    pub rebuild_ms: f64,
    /// The tessellation part of `rebuild_ms` (no buffer allocation/upload).
    pub tessellate_ms: f64,
}

/// Per-frame inputs the three plot pipelines share.
pub struct PlotCamera {
    pub view_proj: Mat4,
    pub eye: [f32; 3],
    /// Viewport size in physical pixels.
    pub screen: [f32; 2],
    /// Clip-space depth bias (fraction of `w`) for fill / line / point.
    pub depth_bias: [f32; 3],
}

/// A point marker authored in geographic coordinates.
#[derive(Clone, Copy, Debug)]
pub struct GeoPoint {
    pub lon: f64,
    pub lat: f64,
    /// Marker diameter in pixels.
    pub size_px: f32,
    pub color: [f32; 4],
}

/// An open polyline authored in geographic coordinates.
#[derive(Clone, Debug)]
pub struct GeoPolyline {
    pub points: Vec<[f64; 2]>,
    pub width_px: f32,
    pub color: [f32; 4],
}

/// A filled polygon with an outline, authored as a geographic ring.
#[derive(Clone, Debug)]
pub struct GeoPolygon {
    pub ring: Vec<[f64; 2]>,
    pub fill: [f32; 4],
    pub stroke: [f32; 4],
    pub width_px: f32,
}

/// A circle or sector: a geographic centre, a metric radius and an angular
/// sweep in degrees. `start = 0, end = 360` is a full disc.
#[derive(Clone, Copy, Debug)]
pub struct GeoSector {
    pub lon: f64,
    pub lat: f64,
    pub radius_m: f64,
    pub start_deg: f64,
    pub end_deg: f64,
    pub fill: [f32; 4],
    pub stroke: [f32; 4],
    pub width_px: f32,
}

impl GeoSector {
    pub fn is_full_circle(&self) -> bool {
        (self.end_deg - self.start_deg).abs() >= 359.999
    }
}

/// The demo plot group. Kept separate from the GPU build so a future tactical
/// overlay can hand in its own shapes: `PlotGeometry::from_shapes` is the only
/// entry point.
#[derive(Clone, Debug)]
pub struct DemoShapes {
    pub points: Vec<GeoPoint>,
    pub polylines: Vec<GeoPolyline>,
    pub polygons: Vec<GeoPolygon>,
    pub sectors: Vec<GeoSector>,
}

impl DemoShapes {
    pub fn demo() -> Self {
        Self {
            points: demo_points(),
            polylines: vec![demo_polyline()],
            polygons: vec![demo_polygon()],
            sectors: vec![
                // The 200 km circle: a full sweep is the disc case.
                GeoSector {
                    lon: DEMO_CENTER_LON + 4.0,
                    lat: DEMO_CENTER_LAT + 2.7,
                    radius_m: DEMO_CIRCLE_RADIUS_M,
                    start_deg: 0.0,
                    end_deg: 360.0,
                    fill: [0.20, 0.95, 0.75, 0.22],
                    stroke: [0.38, 1.00, 0.86, 0.95],
                    width_px: 2.0,
                },
                // The 30..120 degree sector.
                GeoSector {
                    lon: DEMO_CENTER_LON + 2.2,
                    lat: DEMO_CENTER_LAT - 3.8,
                    radius_m: DEMO_SECTOR_RADIUS_M,
                    start_deg: DEMO_SECTOR_START_DEG,
                    end_deg: DEMO_SECTOR_END_DEG,
                    fill: [0.62, 0.55, 1.00, 0.26],
                    stroke: [0.82, 0.76, 1.00, 0.95],
                    width_px: 2.0,
                },
            ],
        }
    }

    /// No shapes at all. Tests build a document from this and push exactly the
    /// shapes they need.
    pub fn empty() -> Self {
        Self {
            points: Vec::new(),
            polylines: Vec::new(),
            polygons: Vec::new(),
            sectors: Vec::new(),
        }
    }

    /// Shape count per kind, in [`ShapeKind::ALL`] order.
    pub fn counts(&self) -> [usize; ShapeKind::COUNT] {
        [
            self.points.len(),
            self.polylines.len(),
            self.polygons.len(),
            self.sectors.len(),
        ]
    }
}

impl Default for DemoShapes {
    fn default() -> Self {
        Self::empty()
    }
}

/// Stable identity of one plotted shape.
///
/// Ids are allocated once when a document is created and never reused, so a
/// selection or a drag target can never silently move to a different shape when
/// a sibling is deleted or an edit is undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeId(u64);

impl ShapeId {
    /// Raw id, for logging and scripted selection.
    pub fn raw(self) -> u64 {
        self.0
    }
}

/// The four vector layers, in picking priority order (points, then lines, then
/// areas).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShapeKind {
    Point,
    Polyline,
    Polygon,
    Sector,
}

impl ShapeKind {
    pub const COUNT: usize = 4;
    /// Priority order: earlier kinds win a tie in picking.
    pub const ALL: [ShapeKind; Self::COUNT] = [
        ShapeKind::Point,
        ShapeKind::Polyline,
        ShapeKind::Polygon,
        ShapeKind::Sector,
    ];

    /// Index into the document's per-kind tables (also the picking priority).
    pub fn slot(self) -> usize {
        match self {
            ShapeKind::Point => 0,
            ShapeKind::Polyline => 1,
            ShapeKind::Polygon => 2,
            ShapeKind::Sector => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Point => "point",
            ShapeKind::Polyline => "polyline",
            ShapeKind::Polygon => "polygon",
            ShapeKind::Sector => "sector",
        }
    }
}

/// Position of a shape inside the authoring vectors of [`DemoShapes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeRef {
    pub kind: ShapeKind,
    pub index: usize,
}

impl ShapeRef {
    pub fn new(kind: ShapeKind, index: usize) -> Self {
        Self { kind, index }
    }
}

/// One shape detached from the document: the payload of a drag or a scripted
/// edit.
#[derive(Clone, Debug)]
pub enum ShapeData {
    Point(GeoPoint),
    Polyline(GeoPolyline),
    Polygon(GeoPolygon),
    Sector(GeoSector),
}

impl ShapeData {
    pub fn kind(&self) -> ShapeKind {
        match self {
            ShapeData::Point(_) => ShapeKind::Point,
            ShapeData::Polyline(_) => ShapeKind::Polyline,
            ShapeData::Polygon(_) => ShapeKind::Polygon,
            ShapeData::Sector(_) => ShapeKind::Sector,
        }
    }

    /// Pan every coordinate of the shape by a geographic delta.
    ///
    /// Points and sector centres move their anchor; polylines and polygons move
    /// every vertex. The longitude is wrapped into `[-180, 180)` at the end only,
    /// so a small drag never changes a coordinate by a whole turn.
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        match self {
            ShapeData::Point(point) => {
                point.lon = normalize_lon(point.lon + dlon);
                point.lat += dlat;
            }
            ShapeData::Polyline(polyline) => translate_path(&mut polyline.points, dlon, dlat),
            ShapeData::Polygon(polygon) => translate_path(&mut polygon.ring, dlon, dlat),
            ShapeData::Sector(sector) => {
                sector.lon = normalize_lon(sector.lon + dlon);
                sector.lat = (sector.lat + dlat).clamp(-90.0, 90.0);
            }
        }
    }
}

/// Selection highlight colours. The document's own colours are kept in the
/// geometry; a selected shape is re-styled to these instead.
pub const SELECT_STROKE: [f32; 4] = [1.00, 0.88, 0.36, 1.00];
pub const SELECT_FILL: [f32; 4] = [1.00, 0.80, 0.28, 0.42];
pub const SELECT_POINT: [f32; 4] = [1.00, 0.95, 0.66, 1.00];
/// Wide, translucent pass under the crisp highlight (lines and area outlines).
pub const SELECT_GLOW: [f32; 4] = [1.00, 0.82, 0.30, 0.30];
/// Halo ring diameter multiplier for a selected point marker.
const SELECT_POINT_HALO_SCALE: f32 = 2.6;
const SELECT_POINT_SCALE: f32 = 1.35;
const SELECT_WIDTH_BONUS_PX: f32 = 2.5;
const SELECT_GLOW_BONUS_PX: f32 = 6.0;

/// Undo depth. Every entry is one whole-document clone; the demo document is a
/// few hundred kilobytes at most, and the stack is bounded so a long editing
/// session cannot grow without limit.
pub const UNDO_DEPTH: usize = 64;

/// A whole-document snapshot: the undo unit and the drag origin.
/// Snapshot of the authoring shapes, their ids and the selection, used by the
/// undo stack. Layers, groups and elements are authoring metadata rather than
/// edits, so they are intentionally not part of an undo step yet (P1 keeps the
/// undo behaviour of the legacy shapes byte-identical).
#[derive(Clone, Debug)]
pub struct PlotSnapshot {
    shapes: DemoShapes,
    ids: [Vec<ShapeId>; ShapeKind::COUNT],
    selected: Option<ShapeId>,
}

/// Elements, layers and draw order.
///
/// The legacy [`DemoShapes`] store stays the edit target for the demo shapes
/// (drag, delete, undo). Elements are a second, independent authoring store:
/// each one carries a layer, any number of groups, its own `enabled`/`visible`
/// flags and an optional label. Rendering walks the two stores in draw order,
/// so a document with no elements behaves exactly as before.
impl PlotDocument {
    pub fn layers(&self) -> &Layers {
        &self.layers
    }

    pub fn layers_mut(&mut self) -> &mut Layers {
        &mut self.layers
    }

    pub fn elements(&self) -> &[PlotElement] {
        &self.elements
    }

    pub fn add_image_pattern(&mut self, bytes: &[u8]) -> Option<u16> {
        let image = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (width, height) = image.dimensions();
        self.add_image_pattern_rgba(width, height, image.into_raw())
    }

    pub fn add_image_pattern_rgba(
        &mut self,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Option<u16> {
        let pattern = ImagePattern::from_rgba(width, height, rgba)?;
        // The GPU fill pass uploads one active image texture per frame. Keeping
        // a single slot makes every `FillStyle::Image` reference unambiguous;
        // adding a new pattern replaces the previous one.
        let id = 0;
        self.image_patterns.clear();
        self.image_patterns.insert(id, pattern);
        self.next_image_pattern = 1;
        Some(id)
    }

    pub fn image_pattern(&self, id: u16) -> Option<&ImagePattern> {
        self.image_patterns.get(&id)
    }

    pub fn first_image_pattern(&self) -> Option<(u16, &ImagePattern)> {
        self.image_patterns.iter().next().map(|(id, image)| (*id, image))
    }

    pub fn element(&self, id: ElementId) -> Option<&PlotElement> {
        self.index.get(&id).and_then(|index| self.elements.get(*index))
    }

    pub fn element_mut(&mut self, id: ElementId) -> Option<&mut PlotElement> {
        self.dirty = true;
        let index = self.index.get(&id).copied()?;
        self.elements.get_mut(index)
    }

    fn push_element(&mut self, element: PlotElement) -> ElementId {
        let id = element.id();
        self.index.insert(id, self.elements.len());
        self.elements.push(element);
        id
    }

    fn rebuild_index(&mut self) {
        self.index.clear();
        for (index, element) in self.elements.iter().enumerate() {
            self.index.insert(element.id(), index);
        }
    }

    /// Set or clear the parent of `child`.
    ///
    /// The tree is display-only: child geometry stays in absolute lon/lat.
    pub fn set_parent(
        &mut self,
        child: ElementId,
        parent: Option<ElementId>,
    ) -> Result<(), HierarchyError> {
        if self.element(child).is_none() {
            return Err(HierarchyError::NotFound);
        }
        let Some(parent) = parent else {
            self.hierarchy.detach(child);
            self.dirty = true;
            return Ok(());
        };
        if self.element(parent).is_none() {
            return Err(HierarchyError::NotFound);
        }
        if child == parent {
            return Err(HierarchyError::SelfParent);
        }
        // Walking up from the prospective parent must never reach the child.
        let mut ancestor = Some(parent);
        let mut steps = 0;
        while let Some(current) = ancestor {
            if current == child {
                return Err(HierarchyError::Cycle);
            }
            steps += 1;
            if steps > MAX_HIERARCHY_DEPTH {
                return Err(HierarchyError::TooDeep);
            }
            ancestor = self.hierarchy.parent.get(&current).copied();
        }
        let new_depth = self.hierarchy.depth(parent) + 1;
        if new_depth + self.hierarchy.subtree_depth(child) > MAX_HIERARCHY_DEPTH {
            return Err(HierarchyError::TooDeep);
        }
        self.hierarchy.detach(child);
        self.hierarchy.attach(child, parent);
        self.dirty = true;
        Ok(())
    }

    pub fn parent(&self, child: ElementId) -> Option<ElementId> {
        self.hierarchy.parent.get(&child).copied()
    }

    pub fn children(&self, parent: ElementId) -> &[ElementId] {
        self.hierarchy
            .children
            .get(&parent)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn descendants(&self, parent: ElementId) -> Vec<ElementId> {
        self.hierarchy.descendants(parent)
    }

    pub fn roots(&self) -> Vec<ElementId> {
        self.elements
            .iter()
            .filter(|element| !self.hierarchy.parent.contains_key(&element.id()))
            .map(|element| element.id())
            .collect()
    }

    /// Whether the element's own layer/group and every ancestor's layer/group
    /// allow drawing.
    pub fn is_effectively_visible(&self, id: ElementId) -> bool {
        let Some(element) = self.element(id) else {
            return false;
        };
        if !self.layers.is_drawable(element.common()) {
            return false;
        }
        let mut ancestor = self.hierarchy.parent.get(&id).copied();
        let mut steps = 0;
        while let Some(parent) = ancestor {
            let Some(element) = self.element(parent) else {
                return false;
            };
            if !self.layers.is_drawable(element.common()) {
                return false;
            }
            steps += 1;
            if steps > MAX_HIERARCHY_DEPTH {
                return false;
            }
            ancestor = self.hierarchy.parent.get(&parent).copied();
        }
        true
    }

    fn is_effectively_visible_element(&self, element: &PlotElement) -> bool {
        if !self.layers.is_drawable(element.common()) {
            return false;
        }
        let mut ancestor = self.hierarchy.parent.get(&element.id()).copied();
        let mut steps = 0;
        while let Some(parent) = ancestor {
            let Some(parent_element) = self.element(parent) else {
                return false;
            };
            if !self.layers.is_drawable(parent_element.common()) {
                return false;
            }
            steps += 1;
            if steps > MAX_HIERARCHY_DEPTH {
                return false;
            }
            ancestor = self.hierarchy.parent.get(&parent).copied();
        }
        true
    }

    pub fn is_effectively_enabled(&self, id: ElementId) -> bool {
        let Some(element) = self.element(id) else {
            return false;
        };
        if !element.common().enabled {
            return false;
        }
        let mut ancestor = self.hierarchy.parent.get(&id).copied();
        while let Some(parent) = ancestor {
            let Some(element) = self.element(parent) else {
                return false;
            };
            if !element.common().enabled {
                return false;
            }
            ancestor = self.hierarchy.parent.get(&parent).copied();
        }
        true
    }

    /// Element registered under a host business id.
    pub fn element_by_business(&self, business: impl AsRef<str>) -> Option<ElementId> {
        self.business.get(business.as_ref()).copied()
    }

    /// Remove one element and all of its descendants.
    pub fn remove_element(&mut self, id: ElementId) -> bool {
        if self.element(id).is_none() {
            return false;
        }
        let selection_before = self.selection_snapshot();
        let mut removed: HashSet<ElementId> = self.hierarchy.descendants(id).into_iter().collect();
        removed.insert(id);
        let removed_elements: Vec<PlotElement> = removed
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        self.elements.retain(|element| !removed.contains(&element.id()));
        self.rebuild_index();
        self.selection.retain(|element| !removed.contains(element));
        self.business.retain(|_, element| !removed.contains(element));
        for removed_id in &removed {
            self.hierarchy.parent.remove(removed_id);
            self.hierarchy.children.remove(removed_id);
        }
        if !removed_elements.is_empty() {
            self.record_set_edit(removed_elements, false, selection_before);
        }
        self.dirty = true;
        true
    }

    pub fn visible_elements(&self) -> Vec<ElementId> {
        self.draw_list()
    }

    /// Update the element selection. Ids that do not exist are ignored.
    pub fn select_elements(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        mode: SelectionMode,
    ) {
        let existing: HashSet<ElementId> = self.elements.iter().map(|element| element.id()).collect();
        let incoming: Vec<ElementId> = ids
            .into_iter()
            .filter(|id| existing.contains(id))
            .collect();
        match mode {
            SelectionMode::Replace => {
                self.selection.clear();
                self.selection.extend(incoming);
            }
            SelectionMode::Add => self.selection.extend(incoming),
            SelectionMode::Toggle => {
                for id in incoming {
                    if !self.selection.remove(&id) {
                        self.selection.insert(id);
                    }
                }
            }
        }
    }

    pub fn selected_elements(&self) -> Vec<ElementId> {
        self.elements
            .iter()
            .filter(|element| self.selection.contains(&element.id()))
            .map(|element| element.id())
            .collect()
    }

    fn selection_snapshot(&self) -> Vec<ElementId> {
        self.selection.iter().copied().collect()
    }

    pub fn is_element_selected(&self, id: ElementId) -> bool {
        self.selection.contains(&id)
    }

    pub fn clear_element_selection(&mut self) {
        self.selection.clear();
    }

    /// Delete every selected element; parent deletion also removes descendants.
    /// Returns the number of elements that disappeared.
    pub fn delete_selected_elements(&mut self) -> usize {
        let selected: Vec<ElementId> = self.selection.iter().copied().collect();
        self.selection.clear();
        let before = self.elements.len();
        for id in selected {
            self.remove_element(id);
        }
        before - self.elements.len()
    }

    /// Duplicate elements with fresh ids. Parent links are preserved only when
    /// the parent is part of the copied set; business ids are intentionally not
    /// copied so a duplicate cannot collide with the host's upsert key.
    pub fn duplicate_elements(
        &mut self,
        ids: &[ElementId],
        offset: [f64; 2],
    ) -> Vec<ElementId> {
        let wanted: HashSet<ElementId> = ids.iter().copied().collect();
        let sources: Vec<PlotElement> = self
            .elements
            .iter()
            .filter(|element| wanted.contains(&element.id()))
            .cloned()
            .collect();
        if sources.is_empty() {
            return Vec::new();
        }
        let selection_before = self.selection_snapshot();
        let mut mapping = HashMap::new();
        for element in &sources {
            mapping.insert(element.id(), self.allocate_element());
        }
        let mut created = Vec::with_capacity(sources.len());
        for mut element in sources {
            let old_id = element.id();
            let new_id = mapping[&old_id];
            element.common_mut().id = new_id;
            element.common_mut().business = None;
            if offset != [0.0, 0.0] {
                element.translate(offset[0], offset[1]);
            }
            let old_parent = self.hierarchy.parent.get(&old_id).copied();
            self.push_element(element);
            created.push(new_id);
            if let Some(parent) = old_parent
                && let Some(mapped) = mapping.get(&parent).copied()
            {
                self.hierarchy.attach(new_id, mapped);
            }
        }
        self.selection.clear();
        self.selection.extend(created.iter().copied());
        let added: Vec<PlotElement> = created
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        self.record_set_edit(added, true, selection_before);
        self.dirty = true;
        created
    }

    /// Copy the current selection into the internal clipboard.
    pub fn copy_selected(&mut self) -> usize {
        self.clipboard = self
            .elements
            .iter()
            .filter(|element| self.selection.contains(&element.id()))
            .cloned()
            .collect();
        self.clipboard.len()
    }

    /// Paste the clipboard with fresh ids and an optional geographic offset.
    pub fn paste_clipboard(&mut self, offset: [f64; 2]) -> Vec<ElementId> {
        if self.clipboard.is_empty() {
            return Vec::new();
        }
        let selection_before = self.selection_snapshot();
        let sources = self.clipboard.clone();
        let mut mapping = HashMap::new();
        for element in &sources {
            mapping.insert(element.id(), self.allocate_element());
        }
        let old_parents: HashMap<ElementId, ElementId> = sources
            .iter()
            .filter_map(|element| {
                self.hierarchy
                    .parent
                    .get(&element.id())
                    .copied()
                    .map(|parent| (element.id(), parent))
            })
            .collect();
        let mut created = Vec::with_capacity(sources.len());
        for mut element in sources {
            let old_id = element.id();
            let new_id = mapping[&old_id];
            element.common_mut().id = new_id;
            element.common_mut().business = None;
            if offset != [0.0, 0.0] {
                element.translate(offset[0], offset[1]);
            }
            self.push_element(element);
            if let Some(parent) = old_parents.get(&old_id).copied()
                && let Some(mapped) = mapping.get(&parent).copied()
            {
                self.hierarchy.attach(new_id, mapped);
            }
            created.push(new_id);
        }
        self.selection.clear();
        self.selection.extend(created.iter().copied());
        let added: Vec<PlotElement> = created
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        self.record_set_edit(added, true, selection_before);
        self.dirty = true;
        created
    }

    /// Put every given element into a new editing group. Groups are also the
    /// existing visibility tag, so hiding the group hides all members.
    pub fn group_elements(&mut self, ids: &[ElementId]) -> Option<GroupId> {
        let existing: HashSet<ElementId> = self.elements.iter().map(|element| element.id()).collect();
        let valid: Vec<ElementId> = ids
            .iter()
            .copied()
            .filter(|id| existing.contains(id))
            .collect();
        if valid.is_empty() {
            return None;
        }
        let selection_before = self.selection_snapshot();
        let before: Vec<PlotElement> = valid
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        let group = self
            .layers
            .add_group(format!("group {}", self.layers.groups().len() + 1));
        for id in valid {
            if let Some(element) = self.element_mut(id) {
                element.add_group(group);
            }
        }
        let after: Vec<PlotElement> = before
            .iter()
            .filter_map(|element| self.element(element.id()).cloned())
            .collect();
        if let Some(group_def) = self.layers.group(group).cloned() {
            self.record_group_edit(group_def, before, after, selection_before, true);
        }
        self.dirty = true;
        Some(group)
    }

    /// Remove a group from every element and from the layer table.
    pub fn ungroup_elements(&mut self, group: GroupId) -> usize {
        let selection_before = self.selection_snapshot();
        let before: Vec<PlotElement> = self
            .elements
            .iter()
            .filter(|element| element.groups().contains(&group))
            .cloned()
            .collect();
        if before.is_empty() {
            return 0;
        }
        let Some(group_def) = self.layers.group(group).cloned() else {
            return 0;
        };
        let mut count = 0;
        for element in &mut self.elements {
            let prior = element.groups().len();
            element.common_mut().groups.retain(|candidate| *candidate != group);
            if element.groups().len() != prior {
                count += 1;
            }
        }
        let after: Vec<PlotElement> = before
            .iter()
            .filter_map(|element| self.element(element.id()).cloned())
            .collect();
        self.layers.remove_group(group);
        self.record_group_edit(group_def, before, after, selection_before, false);
        self.dirty = true;
        count
    }

    /// Start a transaction over the given elements. Wrap style, geometry or
    /// order edits; `commit_element_edit` records one undo step.
    pub fn begin_element_edit(&mut self, ids: impl IntoIterator<Item = ElementId>) -> usize {
        if self.pending_element_edit.is_some() {
            return 0;
        }
        let mut seen = HashSet::new();
        let mut before = Vec::new();
        for id in ids {
            if seen.insert(id)
                && let Some(element) = self.element(id)
            {
                before.push(element.clone());
            }
        }
        if before.is_empty() {
            return 0;
        }
        let count = before.len();
        self.pending_element_edit = Some(before);
        count
    }

    pub fn commit_element_edit(&mut self) -> bool {
        let Some(before) = self.pending_element_edit.take() else {
            return false;
        };
        let mut after = Vec::with_capacity(before.len());
        for element in &before {
            let Some(current) = self.element(element.id()) else {
                return false;
            };
            after.push(current.clone());
        }
        self.element_undo.push(ElementCommand::Modified(ElementEdit { before, after }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
        true
    }

    pub fn cancel_element_edit(&mut self) {
        self.pending_element_edit = None;
    }

    pub fn undo_element_edit(&mut self) -> bool {
        let Some(command) = self.element_undo.pop() else {
            return false;
        };
        match &command {
            ElementCommand::Modified(edit) => {
                for element in &edit.before {
                    if let Some(index) = self.index.get(&element.id()).copied() {
                        self.elements[index] = element.clone();
                    }
                }
            }
            ElementCommand::Set(edit) => self.apply_set_edit(edit, true),
            ElementCommand::Group(edit) => self.apply_group_edit(edit, true),
        }
        self.element_redo.push(command);
        self.dirty = true;
        true
    }

    pub fn redo_element_edit(&mut self) -> bool {
        let Some(command) = self.element_redo.pop() else {
            return false;
        };
        match &command {
            ElementCommand::Modified(edit) => {
                for element in &edit.after {
                    if let Some(index) = self.index.get(&element.id()).copied() {
                        self.elements[index] = element.clone();
                    }
                }
            }
            ElementCommand::Set(edit) => self.apply_set_edit(edit, false),
            ElementCommand::Group(edit) => self.apply_group_edit(edit, false),
        }
        self.element_undo.push(command);
        self.dirty = true;
        true
    }

    fn apply_set_edit(&mut self, edit: &ElementSetEdit, undo: bool) {
        let remove = if edit.added { undo } else { !undo };
        let ids: HashSet<ElementId> = edit.elements.iter().map(|element| element.id()).collect();
        if remove {
            self.elements.retain(|element| !ids.contains(&element.id()));
            self.rebuild_index();
            for id in &ids {
                self.hierarchy.parent.remove(id);
                self.hierarchy.children.remove(id);
                self.business.retain(|_, value| value != id);
            }
            self.selection = if undo { edit.selection_before.iter().copied().collect() } else { edit.selection_after.iter().copied().collect() };
        } else {
            for (element, parent) in edit.elements.iter().zip(&edit.parents) {
                let id = element.id();
                if self.index.contains_key(&id) {
                    continue;
                }
                self.push_element(element.clone());
                if let Some(parent) = parent.1 {
                    self.hierarchy.attach(id, parent);
                }
            }
            for (business, id) in &edit.business {
                self.business.insert(business.clone(), *id);
            }
            self.selection = if undo { edit.selection_before.iter().copied().collect() } else { edit.selection_after.iter().copied().collect() };
        }
    }

    fn record_set_edit(
        &mut self,
        elements: Vec<PlotElement>,
        added: bool,
        selection_before: Vec<ElementId>,
    ) {
        if !self.record_history || self.pending_element_edit.is_some() || elements.is_empty() {
            return;
        }
        let parents = elements
            .iter()
            .map(|element| (element.id(), self.hierarchy.parent.get(&element.id()).copied()))
            .collect();
        let business = elements
            .iter()
            .filter_map(|element| element.common().business.clone().map(|business| (business, element.id())))
            .collect();
        let selection_after = self.selection_snapshot();
        self.element_undo.push(ElementCommand::Set(ElementSetEdit {
            elements,
            parents,
            business,
            selection_before,
            selection_after,
            added,
        }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
    }

    pub fn element_undo_depth(&self) -> usize {
        self.element_undo.len()
    }

    pub fn element_redo_depth(&self) -> usize {
        self.element_redo.len()
    }

    pub fn clear_element_history(&mut self) {
        self.element_undo.clear();
        self.element_redo.clear();
        self.pending_element_edit = None;
    }

    /// Control points for a line or area; `None` for other kinds.
    pub fn element_vertices(&self, id: ElementId) -> Option<Vec<[f64; 2]>> {
        match self.element(id)? {
            PlotElement::Line(line) => Some(line.vertices().to_vec()),
            PlotElement::Area(area) => Some(area.vertices().to_vec()),
            PlotElement::Arrow(arrow) => Some(arrow.points().to_vec()),
            PlotElement::Curve(curve) => Some(curve.points().to_vec()),
            PlotElement::SearchArea(area) => area.control_points().map(|points| points.to_vec()),
            _ => None,
        }
    }

    pub fn insert_element_vertex(
        &mut self,
        id: ElementId,
        index: usize,
        point: [f64; 2],
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        let done = match element {
            PlotElement::Line(line) => line.insert_vertex(index, point),
            PlotElement::Area(area) => area.insert_vertex(index, point),
            PlotElement::Arrow(arrow) => {
                if index > arrow.points().len() {
                    false
                } else {
                    let mut points = arrow.points().to_vec();
                    points.insert(index, point);
                    arrow.set_points(points);
                    true
                }
            }
            PlotElement::Curve(curve) => {
                if index > curve.points().len() {
                    false
                } else {
                    let mut points = curve.points().to_vec();
                    points.insert(index, point);
                    curve.set_points(points);
                    true
                }
            }
            PlotElement::SearchArea(area) => {
                let Some(points) = area.control_points() else {
                    return Err(VertexEditError::WrongKind);
                };
                if index > points.len() {
                    false
                } else {
                    let mut points = points.to_vec();
                    points.insert(index, point);
                    area.set_control_points(points);
                    true
                }
            }
            _ => return Err(VertexEditError::WrongKind),
        };
        if done {
            Ok(())
        } else {
            Err(VertexEditError::IndexOutOfBounds)
        }
    }

    pub fn remove_element_vertex(
        &mut self,
        id: ElementId,
        index: usize,
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element(id) else {
            return Err(VertexEditError::NotFound);
        };
        let (len, minimum) = match element {
            PlotElement::Line(line) => (line.vertices().len(), 2),
            PlotElement::Area(area) => (area.vertices().len(), 3),
            PlotElement::Arrow(arrow) => (arrow.points().len(), 2),
            PlotElement::Curve(curve) => (curve.points().len(), 2),
            _ => return Err(VertexEditError::WrongKind),
        };
        if index >= len {
            return Err(VertexEditError::IndexOutOfBounds);
        }
        if len <= minimum {
            return Err(VertexEditError::TooFewVertices);
        }
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        let done = match element {
            PlotElement::Line(line) => line.remove_vertex(index),
            PlotElement::Area(area) => area.remove_vertex(index),
            PlotElement::Arrow(arrow) => {
                if arrow.points().len() <= 2 || index >= arrow.points().len() {
                    false
                } else {
                    let mut points = arrow.points().to_vec();
                    points.remove(index);
                    arrow.set_points(points);
                    true
                }
            }
            PlotElement::Curve(curve) => {
                if curve.points().len() <= 2 || index >= curve.points().len() {
                    false
                } else {
                    let mut points = curve.points().to_vec();
                    points.remove(index);
                    curve.set_points(points);
                    true
                }
            }
            PlotElement::SearchArea(area) => {
                let Some(points) = area.control_points() else {
                    return Err(VertexEditError::WrongKind);
                };
                if points.len() <= 3 || index >= points.len() {
                    false
                } else {
                    let mut points = points.to_vec();
                    points.remove(index);
                    area.set_control_points(points);
                    true
                }
            }
            _ => return Err(VertexEditError::WrongKind),
        };
        if done {
            Ok(())
        } else {
            Err(VertexEditError::IndexOutOfBounds)
        }
    }

    pub fn move_element_vertex(
        &mut self,
        id: ElementId,
        index: usize,
        point: [f64; 2],
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        let done = match element {
            PlotElement::Line(line) => line.move_vertex(index, point),
            PlotElement::Area(area) => area.move_vertex(index, point),
            PlotElement::Arrow(arrow) => {
                let mut points = arrow.points().to_vec();
                match points.get_mut(index) {
                    Some(vertex) => {
                        *vertex = point;
                        arrow.set_points(points);
                        true
                    }
                    None => false,
                }
            }
            PlotElement::Curve(curve) => {
                let mut points = curve.points().to_vec();
                match points.get_mut(index) {
                    Some(vertex) => {
                        *vertex = point;
                        curve.set_points(points);
                        true
                    }
                    None => false,
                }
            }
            PlotElement::SearchArea(area) => {
                let Some(existing) = area.control_points() else {
                    return Err(VertexEditError::WrongKind);
                };
                let mut points = existing.to_vec();
                match points.get_mut(index) {
                    Some(vertex) => {
                        *vertex = point;
                        area.set_control_points(points);
                        true
                    }
                    None => false,
                }
            }
            _ => return Err(VertexEditError::WrongKind),
        };
        if done {
            Ok(())
        } else {
            Err(VertexEditError::IndexOutOfBounds)
        }
    }

    fn apply_group_edit(&mut self, edit: &GroupEdit, undo: bool) {
        let target = if undo { &edit.before } else { &edit.after };
        for element in target {
            if let Some(index) = self.index.get(&element.id()).copied() {
                self.elements[index] = element.clone();
            }
        }
        let group_present = if edit.added { !undo } else { undo };
        if group_present {
            self.layers.insert_group(edit.group.clone());
        } else {
            self.layers.remove_group(edit.group.id);
        }
        self.selection = if undo {
            edit.selection_before.iter().copied().collect()
        } else {
            edit.selection_after.iter().copied().collect()
        };
        self.dirty = true;
    }

    fn record_group_edit(
        &mut self,
        group: Group,
        before: Vec<PlotElement>,
        after: Vec<PlotElement>,
        selection_before: Vec<ElementId>,
        added: bool,
    ) {
        if !self.record_history || self.pending_element_edit.is_some() {
            return;
        }
        self.element_undo.push(ElementCommand::Group(GroupEdit {
            group,
            before,
            after,
            selection_before,
            selection_after: self.selection_snapshot(),
            added,
        }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
    }

    fn record_modified(&mut self, before: Vec<PlotElement>) {
        if !self.record_history || self.pending_element_edit.is_some() || before.is_empty() {
            return;
        }
        let mut after = Vec::with_capacity(before.len());
        for element in &before {
            if let Some(current) = self.element(element.id()) {
                after.push(current.clone());
            }
        }
        self.element_undo
            .push(ElementCommand::Modified(ElementEdit { before, after }));
        if self.element_undo.len() > UNDO_DEPTH {
            self.element_undo.remove(0);
        }
        self.element_redo.clear();
    }

    fn finish_added(&mut self, id: ElementId, selection_before: Vec<ElementId>) {
        if let Some(element) = self.element(id).cloned() {
            self.record_set_edit(vec![element], true, selection_before);
        }
    }

    /// Replace the whole vertex list of a line or area.
    pub fn replace_element_vertices(
        &mut self,
        id: ElementId,
        vertices: Vec<[f64; 2]>,
    ) -> Result<(), VertexEditError> {
        let Some(element) = self.element_mut(id) else {
            return Err(VertexEditError::NotFound);
        };
        match element {
            PlotElement::Line(line) => line.set_points(vertices),
            PlotElement::Area(area) => area.set_ring(vertices),
            PlotElement::Arrow(arrow) => arrow.set_points(vertices),
            PlotElement::Curve(curve) => curve.set_points(vertices),
            PlotElement::SearchArea(area) => area.set_control_points(vertices),
            _ => return Err(VertexEditError::WrongKind),
        }
        Ok(())
    }

    pub fn set_element_order(&mut self, id: ElementId, order: i32) -> bool {
        let before = self.element(id).cloned();
        match self.element_mut(id) {
            Some(element) => {
                element.set_order(order);
                if let Some(before) = before {
                    self.record_modified(vec![before]);
                }
                true
            }
            None => false,
        }
    }

    /// Remove the element registered under `business`.
    pub fn remove_by_business(&mut self, business: impl AsRef<str>) -> bool {
        let Some(id) = self.element_by_business(business) else {
            return false;
        };
        self.remove_element(id)
    }

    /// Remove every authored element on a layer. Returns the removed count.
    pub fn clear_layer(&mut self, layer: LayerId) -> usize {
        let roots: Vec<ElementId> = self
            .elements
            .iter()
            .filter(|element| element.layer() == layer)
            .map(|element| element.id())
            .collect();
        let mut removed: HashSet<ElementId> = roots.iter().copied().collect();
        for root in roots {
            removed.extend(self.hierarchy.descendants(root));
        }
        if removed.is_empty() {
            return 0;
        }
        let count = removed.len();
        self.elements.retain(|element| !removed.contains(&element.id()));
        self.rebuild_index();
        self.selection.retain(|element| !removed.contains(element));
        self.business.retain(|_, element| !removed.contains(element));
        for removed_id in &removed {
            self.hierarchy.parent.remove(removed_id);
            self.hierarchy.children.remove(removed_id);
        }
        self.dirty = true;
        count
    }

    /// Remove every authored element and legacy shape.
    pub fn clear_document(&mut self) {
        self.elements.clear();
        self.index.clear();
        self.business.clear();
        self.image_patterns.clear();
        self.next_image_pattern = 0;
        self.hierarchy.clear();
        self.selection.clear();
        self.clipboard.clear();
        self.element_undo.clear();
        self.element_redo.clear();
        self.pending_element_edit = None;
        self.shapes = DemoShapes::empty();
        self.ids = std::array::from_fn(|_| Vec::new());
        self.selected = None;
        self.drag = None;
        self.pending_undo = None;
        self.dirty = true;
    }

    fn upsert_element<F>(&mut self, business: BusinessId, make: F) -> ElementId
    where
        F: FnOnce(ElementId) -> PlotElement,
    {
        if let Some(existing) = self.business.get(&business).copied()
            && let Some(index) = self.index.get(&existing).copied()
        {
            let before = self.elements[index].clone();
            let mut element = make(existing);
            element.common_mut().business = Some(business);
            self.elements[index] = element;
            self.record_modified(vec![before]);
            self.dirty = true;
            return existing;
        }
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        let mut element = make(id);
        element.common_mut().business = Some(business.clone());
        self.push_element(element);
        self.business.insert(business, id);
        self.finish_added(id, selection_before);
        id
    }

    pub fn upsert_point(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Point(PointElement::new(id, layer, lon, lat, size_px))
        })
    }

    pub fn upsert_line(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Line(LineElement::new(id, layer, points))
        })
    }

    pub fn upsert_area(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        ring: Vec<[f64; 2]>,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Area(AreaElement::new(id, layer, ring))
        })
    }

    pub fn upsert_search_area(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        kind: SearchAreaKind,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::SearchArea(SearchAreaElement::new(id, layer, kind))
        })
    }

    pub fn upsert_curve(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        kind: CurveKind,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Curve(CurveElement::new(id, layer, points, kind))
        })
    }

    pub fn upsert_arc(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Arc(ArcElement::new(
                id, layer, lon, lat, radius_m, start_deg, end_deg,
            ))
        })
    }

    pub fn upsert_ellipse(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        semi_major_m: f64,
        semi_minor_m: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Ellipse(EllipseElement::new(
                id,
                layer,
                lon,
                lat,
                semi_major_m,
                semi_minor_m,
            ))
        })
    }

    pub fn upsert_rectangle(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        width_m: f64,
        height_m: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Rectangle(RectangleElement::new(
                id, layer, lon, lat, width_m, height_m,
            ))
        })
    }

    pub fn upsert_arrow_with_head(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
        head: ArrowHead,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            let mut arrow = ArrowElement::new(id, layer, points, width_m);
            arrow.set_head(head);
            PlotElement::Arrow(arrow)
        })
    }

    pub fn upsert_arrow(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Arrow(ArrowElement::new(id, layer, points, width_m))
        })
    }

    pub fn upsert_sector(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Sector(SectorElement::new(
                id, layer, lon, lat, radius_m, start_deg, end_deg,
            ))
        })
    }

    pub fn upsert_icon(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
        icon: u32,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Icon(IconElement::new(id, layer, lon, lat, size_px, icon))
        })
    }

    pub fn upsert_label(
        &mut self,
        business: impl Into<BusinessId>,
        layer: LayerId,
        lon: f64,
        lat: f64,
        spec: LabelSpec,
    ) -> ElementId {
        self.upsert_element(business.into(), |id| {
            PlotElement::Label(LabelElement::new(id, layer, lon, lat, spec))
        })
    }

    /// Flag an authoring change so the next [`PlotScene::update`] rebuilds the
    /// three batches. Callers that edit through `elements_mut`/`layers_mut`
    /// must call this themselves.
    pub fn touch(&mut self) {
        self.dirty = true;
    }

    /// Consume the pending authoring change.
    fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    fn allocate_element(&mut self) -> ElementId {
        let id = ElementId(self.next_element);
        self.next_element += 1;
        self.dirty = true;
        id
    }

    /// Insert an element, assigning it a fresh id. The caller-built id is
    /// overwritten so two documents can never share one.
    /// Insert many elements as one undo step. Each element is assigned a fresh
    /// id; host business ids and parent links are left untouched.
    pub fn add_elements(
        &mut self,
        elements: impl IntoIterator<Item = PlotElement>,
    ) -> Vec<ElementId> {
        let selection_before = self.selection_snapshot();
        let mut created = Vec::new();
        for mut element in elements {
            let id = self.allocate_element();
            element.common_mut().id = id;
            self.push_element(element);
            created.push(id);
        }
        if !created.is_empty() {
            let added: Vec<PlotElement> = created
                .iter()
                .filter_map(|id| self.element(*id).cloned())
                .collect();
            self.record_set_edit(added, true, selection_before);
            self.dirty = true;
        }
        created
    }

    /// Remove many elements and their descendants as one undo step.
    pub fn remove_elements(&mut self, ids: impl IntoIterator<Item = ElementId>) -> usize {
        let selection_before = self.selection_snapshot();
        let mut removed: HashSet<ElementId> = HashSet::new();
        for id in ids {
            if self.element(id).is_none() {
                continue;
            }
            removed.insert(id);
            removed.extend(self.hierarchy.descendants(id));
        }
        if removed.is_empty() {
            return 0;
        }
        let removed_elements: Vec<PlotElement> = removed
            .iter()
            .filter_map(|id| self.element(*id).cloned())
            .collect();
        let count = removed_elements.len();
        self.elements.retain(|element| !removed.contains(&element.id()));
        self.rebuild_index();
        self.selection.retain(|id| !removed.contains(id));
        self.business.retain(|_, id| !removed.contains(id));
        for id in &removed {
            self.hierarchy.parent.remove(id);
            self.hierarchy.children.remove(id);
        }
        self.record_set_edit(removed_elements, false, selection_before);
        self.dirty = true;
        count
    }

    pub fn add_element(&mut self, mut element: PlotElement) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        element.common_mut().id = id;
        self.push_element(element);
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_point(&mut self, layer: LayerId, lon: f64, lat: f64, size_px: f32) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Point(PointElement::new(
            id, layer, lon, lat, size_px,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_line(&mut self, layer: LayerId, points: Vec<[f64; 2]>) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Line(LineElement::new(id, layer, points)));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_area(&mut self, layer: LayerId, ring: Vec<[f64; 2]>) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Area(AreaElement::new(id, layer, ring)));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_search_area(
        &mut self,
        layer: LayerId,
        kind: SearchAreaKind,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::SearchArea(SearchAreaElement::new(
            id, layer, kind,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_curve(
        &mut self,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        kind: CurveKind,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Curve(CurveElement::new(
            id, layer, points, kind,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_arc(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Arc(ArcElement::new(
            id, layer, lon, lat, radius_m, start_deg, end_deg,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_ellipse(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        semi_major_m: f64,
        semi_minor_m: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Ellipse(EllipseElement::new(
            id,
            layer,
            lon,
            lat,
            semi_major_m,
            semi_minor_m,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_rectangle(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        width_m: f64,
        height_m: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Rectangle(RectangleElement::new(
            id, layer, lon, lat, width_m, height_m,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_arrow_with_head(
        &mut self,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
        head: ArrowHead,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        let mut arrow = ArrowElement::new(id, layer, points, width_m);
        arrow.set_head(head);
        self.push_element(PlotElement::Arrow(arrow));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_arrow(
        &mut self,
        layer: LayerId,
        points: Vec<[f64; 2]>,
        width_m: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Arrow(ArrowElement::new(
            id, layer, points, width_m,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_sector(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        radius_m: f64,
        start_deg: f64,
        end_deg: f64,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Sector(SectorElement::new(
            id, layer, lon, lat, radius_m, start_deg, end_deg,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_icon(
        &mut self,
        layer: LayerId,
        lon: f64,
        lat: f64,
        size_px: f32,
        icon: u32,
    ) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Icon(IconElement::new(
            id, layer, lon, lat, size_px, icon,
        )));
        self.finish_added(id, selection_before);
        id
    }

    pub fn add_label(&mut self, layer: LayerId, lon: f64, lat: f64, spec: LabelSpec) -> ElementId {
        let selection_before = self.selection_snapshot();
        let id = self.allocate_element();
        self.push_element(PlotElement::Label(LabelElement::new(
            id, layer, lon, lat, spec,
        )));
        self.finish_added(id, selection_before);
        id
    }

    /// Convert the legacy shape lists into elements on their own layer, so an
    /// imported Shapefile/GeoJSON/MVT scene uses the same authoring model
    /// (layers, groups, labels, picking) as hand-authored elements.
    pub fn import_shapes(&mut self, shapes: &DemoShapes) {
        let history_was = self.record_history;
        self.record_history = false;
        let imported = self.layers.add_layer("imported", 0);
        for point in &shapes.points {
            let id = self.add_point(imported, point.lon, point.lat, point.size_px);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: point.color,
                    stroke_px: point.size_px,
                });
            }
        }
        for line in &shapes.polylines {
            if line.points.len() < 2 {
                continue;
            }
            let id = self.add_line(imported, line.points.clone());
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: line.color,
                    stroke_px: line.width_px,
                });
            }
        }
        for polygon in &shapes.polygons {
            if polygon.ring.len() < 3 {
                continue;
            }
            let id = self.add_area(imported, polygon.ring.clone());
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: polygon.fill,
                    stroke: polygon.stroke,
                    stroke_px: polygon.width_px,
                });
            }
        }
        for sector in &shapes.sectors {
            // `sector_ring` yields local east/north metres, not degrees; the
            // element model stores lon/lat, so lift it back onto the plane.
            let ring = sector_ring(sector)
                .into_iter()
                .map(|[east, north]| {
                    let (lon, lat) = plane_offset([sector.lon, sector.lat], east, north);
                    [lon, lat]
                })
                .collect();
            let id = self.add_area(imported, ring);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: sector.fill,
                    stroke: sector.stroke,
                    stroke_px: sector.width_px,
                });
            }
        }
        if log::log_enabled!(log::Level::Debug) {
            let (mut min_lon, mut max_lon) = (f64::INFINITY, f64::NEG_INFINITY);
            for element in &self.elements {
                if let Some(anchor) = element.label_anchor() {
                    min_lon = min_lon.min(anchor[0]);
                    max_lon = max_lon.max(anchor[0]);
                }
            }
            log::debug!(
                "imported shapes: {} elements, anchors lon {min_lon:.4} .. {max_lon:.4}",
                self.elements.len()
            );
        }
        self.record_history = history_was;
    }
    /// one emphasised element. Used by `EW_GIS_PLOT_LAYERS=1` and the tests.
    pub fn populate_layer_demo(&mut self) {
        let bases = self.layers.add_layer("bases", -10);
        let markers = self.layers.add_layer("markers", 5);
        let alerts = self.layers.add_group("alerts");

        let area = self.add_area(
            bases,
            vec![[112.0, 20.0], [124.0, 20.0], [124.0, 34.0], [112.0, 34.0]],
        );
        if let Some(element) = self.element_mut(area) {
            element.set_style(CommonStyle {
                fill: [0.16, 0.42, 0.85, 0.35],
                stroke: [0.42, 0.72, 1.0, 1.0],
                stroke_px: 2.0,
            });
            if let PlotElement::Area(area) = element {
                area.set_fill_style(FillStyle::Hatch {
                    spacing_px: 18.0,
                    thickness_px: 1.5,
                    angle_deg: 45.0,
                });
            }
            element.set_label(Some(LabelSpec::simple("AOR")));
        }

        let corridor = self.add_line(bases, vec![[108.0, 18.0], [118.0, 24.0], [126.0, 30.0]]);
        if let Some(element) = self.element_mut(corridor) {
            element.set_style(CommonStyle {
                fill: [0.0, 0.0, 0.0, 0.0],
                stroke: [0.85, 0.62, 1.0, 1.0],
                stroke_px: 3.0,
            });
            if let PlotElement::Line(line) = element {
                line.set_dash(DashStyle::Dashed {
                    dash_m: 9_000.0,
                    gap_m: 6_000.0,
                });
            }
            element.set_emphasis(Emphasis::Hover);
        }

        for index in 0..6 {
            let lon = 112.5 + index as f64 * 2.2;
            let lat = 21.5 + (index % 3) as f64 * 3.4;
            let id = self.add_point(markers, lon, lat, 16.0);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: [0.35, 1.0, 0.62, 1.0],
                    stroke_px: 10.0,
                });
                if index % 2 == 0 {
                    element.add_group(alerts);
                }
                if let PlotElement::Point(point) = element {
                    point.set_shape(match index % 3 {
                        0 => PointShape::Disc,
                        1 => PointShape::Square,
                        _ => PointShape::Diamond,
                    });
                }
            }
        }

        // A second area on the higher-order layer proves layer ordering: it must
        // paint on top of the big AOR area even though areas share one batch.
        let overlay = self.add_area(
            markers,
            vec![[116.0, 25.0], [119.5, 25.0], [119.5, 29.0], [116.0, 29.0]],
        );
        if let Some(element) = self.element_mut(overlay) {
            element.set_style(CommonStyle {
                fill: [0.62, 0.25, 0.85, 0.90],
                stroke: [0.85, 0.62, 1.0, 1.0],
                stroke_px: 3.0,
            });
            if let PlotElement::Area(area) = element {
                area.set_fill_style(FillStyle::CrossHatch {
                    spacing_px: 12.0,
                    thickness_px: 1.5,
                    angle_deg: 30.0,
                });
                area.set_dash(DashStyle::Dotted {
                    dash_m: 2_000.0,
                    gap_m: 3_000.0,
                });
            }
        }

        if let Some(first) = self.elements.first().map(|element| element.id()) {
            // The demo starts unselected so a screenshot reads as data rather
            // than as a selection; `--select-at` and `--box-drag` show emphasis.
            self.set_element_emphasis(first, Emphasis::None);
        }

        // The detail table shows the per-label style surface: larger text, an
        // amber title/border and roomier padding than the pass default.
        let mut unit = LabelSpec::table(
            "Unit A",
            [("strength", "120"), ("state", "ready"), ("range", "240 km")],
            2,
        );
        unit.font_px = Some(14.0);
        unit.title_px = Some(16.0);
        unit.title_color = Some([1.0, 0.86, 0.45, 1.0]);
        unit.border = Some([1.0, 0.72, 0.25, 0.95]);
        unit.leader_color = Some([1.0, 0.72, 0.25, 0.85]);
        unit.padding = Some([8.0, 6.0]);
        self.add_label(markers, 118.0, 26.0, unit);

        for (index, (lon, lat, icon)) in [(113.5, 30.0, 0u32), (120.5, 31.5, 4), (122.0, 22.5, 6)]
            .into_iter()
            .enumerate()
        {
            let id = self.add_icon(markers, lon, lat, 28.0, icon);
            if let Some(element) = self.element_mut(id) {
                element.set_style(CommonStyle {
                    fill: [0.0, 0.0, 0.0, 0.0],
                    stroke: [1.0, 0.55, 0.35, 1.0],
                    stroke_px: 28.0,
                });
                // The third icon shows the tint path: its resource is multiplied
                // by red while the first two keep their authored colours.
                if let PlotElement::Icon(icon) = element {
                    if index == 2 {
                        icon.set_tint(Some([1.0, 0.45, 0.45, 1.0]));
                    }
                    icon.set_label(Some(LabelSpec::simple(match index {
                        0 => "SAM",
                        1 => "CVN",
                        _ => "WING",
                    })));
                }
            }
        }
    }

    /// Set a layer blend mode and mark the document dirty.
    pub fn set_layer_blend_mode(&mut self, layer: LayerId, blend: BlendMode) -> bool {
        let changed = self.layers.set_layer_blend_mode(layer, blend);
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// Set a layer opacity and mark the document dirty.
    pub fn set_layer_opacity(&mut self, layer: LayerId, opacity: f32) -> bool {
        let changed = self.layers.set_layer_opacity(layer, opacity);
        if changed {
            self.dirty = true;
        }
        changed
    }

    pub fn set_element_enabled(&mut self, id: ElementId, enabled: bool) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_enabled(enabled);
                true
            }
            None => false,
        }
    }

    /// Screen-space hit test, topmost element first.
    ///
    /// `project` maps a lon/lat pair to pixels; labels are hit-tested by the
    /// caller from their layout boxes. Box selection uses [`Self::box_select`].
    pub fn pick_element<F>(&self, point: [f32; 2], project: F) -> Option<ElementId>
    where
        F: Fn([f64; 2]) -> Option<[f32; 2]>,
    {
        for id in self.draw_list().into_iter().rev() {
            let Some(element) = self.element(id) else {
                continue;
            };
            let hit = match element {
                PlotElement::Point(marker) => project(marker.position()).is_some_and(|screen| {
                    distance_px(screen, point) <= (marker.size_px * 0.5).max(6.0)
                }),
                PlotElement::Icon(icon) => project([icon.lon, icon.lat]).is_some_and(|screen| {
                    distance_px(screen, point) <= (icon.size_px * 0.6).max(8.0)
                }),
                PlotElement::Line(line) => polyline_hit(
                    &line.points,
                    point,
                    &project,
                    line.resolved_stroke_px() * 0.5 + 4.0,
                ),
                PlotElement::Area(area) => area_hit(&area.ring, point, &project),
                PlotElement::Arrow(arrow) => area_hit(&arrow.ring(), point, &project),
                PlotElement::Rectangle(rectangle) => {
                    area_hit(&rectangle.ring(), point, &project)
                }
                PlotElement::Ellipse(ellipse) => area_hit(&ellipse.ring(), point, &project),
                PlotElement::Arc(arc) => polyline_hit(
                    &arc.path(),
                    point,
                    &project,
                    arc.resolved_stroke_px() * 0.5 + 4.0,
                ),
                PlotElement::SearchArea(area) => area_hit(&area.ring(), point, &project),
                PlotElement::Curve(curve) => {
                    if curve.is_closed() {
                        area_hit(&curve.ring(), point, &project)
                    } else {
                        polyline_hit(
                            &curve.path(),
                            point,
                            &project,
                            curve.resolved_stroke_px() * 0.5 + 4.0,
                        )
                    }
                }
                PlotElement::Sector(sector) => {
                    area_hit(&sector.ring(), point, &project)
                }
                PlotElement::Label(_) => false,
            };
            if hit {
                return Some(id);
            }
        }
        None
    }

    pub fn set_element_visible(&mut self, id: ElementId, visible: bool) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_visible(visible);
                true
            }
            None => false,
        }
    }

    pub fn set_element_layer(&mut self, id: ElementId, layer: LayerId) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_layer(layer);
                true
            }
            None => false,
        }
    }

    pub fn set_element_groups(&mut self, id: ElementId, groups: Vec<GroupId>) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_groups(groups);
                true
            }
            None => false,
        }
    }

    pub fn set_element_emphasis(&mut self, id: ElementId, emphasis: Emphasis) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_emphasis(emphasis);
                true
            }
            None => false,
        }
    }

    pub fn set_element_label(&mut self, id: ElementId, label: Option<LabelSpec>) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_label(label);
                true
            }
            None => false,
        }
    }

    /// Apply an arbitrary mutation to many elements as one undo step. Only the
    /// touched elements are cloned, so bulk style/vertex updates stay cheap.
    pub fn update_elements<F>(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        mut update: F,
    ) -> usize
    where
        F: FnMut(&mut PlotElement),
    {
        let wanted: HashSet<ElementId> = ids.into_iter().collect();
        let before: Vec<PlotElement> = self
            .elements
            .iter()
            .filter(|element| wanted.contains(&element.id()))
            .cloned()
            .collect();
        if before.is_empty() {
            return 0;
        }
        for element in &mut self.elements {
            if wanted.contains(&element.id()) {
                update(element);
            }
        }
        self.record_modified(before);
        self.dirty = true;
        wanted.len()
    }

    /// Translate many elements as one undo step. Parent/child display
    /// relationships are preserved; geometry remains absolute.
    pub fn translate_elements(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        dlon: f64,
        dlat: f64,
    ) -> usize {
        self.update_elements(ids, |element| element.translate(dlon, dlat))
    }

    pub fn set_elements_style(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        style: CommonStyle,
    ) -> usize {
        self.update_elements(ids, |element| element.set_style(style))
    }

    pub fn set_elements_visible(
        &mut self,
        ids: impl IntoIterator<Item = ElementId>,
        visible: bool,
    ) -> usize {
        self.update_elements(ids, |element| element.set_visible(visible))
    }

    pub fn set_element_style(&mut self, id: ElementId, style: CommonStyle) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_style(style);
                true
            }
            None => false,
        }
    }

    pub fn set_element_fill(&mut self, id: ElementId, fill: [f32; 4]) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_fill(fill);
                true
            }
            None => false,
        }
    }

    pub fn set_element_stroke(&mut self, id: ElementId, stroke: [f32; 4]) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_stroke(stroke);
                true
            }
            None => false,
        }
    }

    pub fn set_element_stroke_px(&mut self, id: ElementId, stroke_px: f32) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.set_stroke_px(stroke_px);
                true
            }
            None => false,
        }
    }

    /// Drag a label in screen space without moving its anchor.
    pub fn drag_label(&mut self, id: ElementId, dx: f32, dy: f32) -> bool {
        match self.element_mut(id) {
            Some(PlotElement::Label(element)) => element.drag_by(dx, dy),
            Some(element) => match element.label_mut() {
                Some(label) => {
                    label.offset_px[0] += dx;
                    label.offset_px[1] += dy;
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    pub fn translate_element(&mut self, id: ElementId, dlon: f64, dlat: f64) -> bool {
        match self.element_mut(id) {
            Some(element) => {
                element.translate(dlon, dlat);
                true
            }
            None => false,
        }
    }

    /// Ids of the elements that may draw, in draw order:
    /// `(layer.order, kind phase, id)`.
    pub fn draw_list(&self) -> Vec<ElementId> {
        self.draw_order()
            .into_iter()
            .map(|index| self.elements[index].id())
            .collect()
    }

    /// Indices into [`Self::elements`] in draw order (layer order, then kind
    /// phase, then id). Building the key once per element keeps this linear
    /// after the sort; a 10k-element document otherwise spends hundreds of
    /// milliseconds in repeated linear id lookups.
    pub fn draw_order(&self) -> Vec<usize> {
        let mut entries: Vec<(i32, i32, u8, u64, usize)> = self
            .elements
            .iter()
            .enumerate()
            .filter(|(_, element)| self.is_effectively_visible_element(element))
            .map(|(index, element)| {
                (
                    self.layers.order_of(element.layer()),
                    element.order(),
                    element.kind().phase(),
                    element.id().0,
                    index,
                )
            })
            .collect();
        entries.sort_unstable_by_key(|entry| (entry.0, entry.1, entry.2, entry.3));
        entries.into_iter().map(|entry| entry.4).collect()
    }

    /// Elements whose bounding box intersects `rect`
    /// (`[lon_min, lat_min, lon_max, lat_max]`), regardless of visibility: box
    /// selection reports what the rectangle covers, and the caller decides what
    /// to do with hidden hits.
    pub fn box_select(&self, rect: [f64; 4]) -> Vec<ElementId> {
        let (lon_min, lat_min) = (rect[0].min(rect[2]), rect[1].min(rect[3]));
        let (lon_max, lat_max) = (rect[0].max(rect[2]), rect[1].max(rect[3]));
        self.elements
            .iter()
            .filter(|element| match element.bounds() {
                Some(bounds) => {
                    bounds[2] >= lon_min
                        && bounds[0] <= lon_max
                        && bounds[3] >= lat_min
                        && bounds[1] <= lat_max
                }
                None => false,
            })
            .map(|element| element.id())
            .collect()
    }
}

/// In-progress drag: the shape as it was when the button went down, plus the
/// geographic anchor under the cursor at that moment.
#[derive(Clone, Debug)]
struct ShapeDrag {
    id: ShapeId,
    at: ShapeRef,
    origin: ShapeData,
    anchor: [f64; 2],
    delta: [f64; 2],
    moved: bool,
}

/// The editable plot document: authoring shapes, stable ids, selection, undo.
///
/// All edits take effect immediately (the scene rebuilds the next frame); the
/// undo stack only records *committed* edits, so an in-progress drag is not
/// undone mid-gesture and a click that never moved is not an undo step.
#[derive(Clone, Debug)]
pub struct PlotDocument {
    shapes: DemoShapes,
    ids: [Vec<ShapeId>; ShapeKind::COUNT],
    selected: Option<ShapeId>,
    undo: Vec<PlotSnapshot>,
    drag: Option<ShapeDrag>,
    /// Pre-drag snapshot, pushed onto the undo stack only if the drag moved.
    pending_undo: Option<PlotSnapshot>,
    /// Number of committed edits (drags + deletes), for logging and tests.
    edits: u64,
    /// Flat layers with two-dimensional draw order.
    layers: Layers,
    /// Mixed element list; each type keeps its own struct and file.
    elements: Vec<PlotElement>,
    /// Element id -> index in `elements`, for O(1) authoring lookups.
    index: HashMap<ElementId, usize>,
    /// Host business id -> element, maintained by the upsert methods.
    business: HashMap<BusinessId, ElementId>,
    image_patterns: HashMap<u16, ImagePattern>,
    next_image_pattern: u16,
    /// Parent/child display tree.
    hierarchy: ElementHierarchy,
    /// Currently selected element ids.
    selection: HashSet<ElementId>,
    /// Copy buffer for host copy/paste actions.
    clipboard: Vec<PlotElement>,
    element_undo: Vec<ElementCommand>,
    element_redo: Vec<ElementCommand>,
    record_history: bool,
    pending_element_edit: Option<Vec<PlotElement>>,
    /// Monotonic element id source, never reused.
    next_element: u64,
    /// Set by every authoring mutation; [`PlotScene::update`] consumes it so an
    /// emphasis or visibility change reaches the GPU buffers.
    dirty: bool,
}

impl PlotDocument {
    /// Wrap authoring shapes, assigning one id per shape in [`ShapeKind::ALL`]
    /// order (all points first, then polylines, polygons, sectors). Ids are never
    /// reused, so they stay stable for the life of the document.
    pub fn new(shapes: DemoShapes) -> Self {
        let mut next_id = 0u64;
        let mut ids: [Vec<ShapeId>; ShapeKind::COUNT] = std::array::from_fn(|_| Vec::new());
        for kind in ShapeKind::ALL {
            let count = shapes.counts()[kind.slot()];
            let mut table = Vec::with_capacity(count);
            for _ in 0..count {
                table.push(ShapeId(next_id));
                next_id += 1;
            }
            ids[kind.slot()] = table;
        }
        Self {
            shapes,
            ids,
            selected: None,
            undo: Vec::new(),
            drag: None,
            pending_undo: None,
            edits: 0,
            layers: Layers::new(),
            elements: Vec::new(),
            index: HashMap::new(),
            business: HashMap::new(),
            image_patterns: HashMap::new(),
            next_image_pattern: 0,
            hierarchy: ElementHierarchy::default(),
            selection: HashSet::new(),
            clipboard: Vec::new(),
            element_undo: Vec::new(),
            element_redo: Vec::new(),
            record_history: true,
            pending_element_edit: None,
            next_element: 0,
            dirty: false,
        }
    }

    pub fn demo() -> Self {
        Self::new(DemoShapes::demo())
    }

    pub fn shapes(&self) -> &DemoShapes {
        &self.shapes
    }

    pub fn len(&self) -> usize {
        self.shapes.counts().iter().sum()
    }

    pub fn edits(&self) -> u64 {
        self.edits
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn selected(&self) -> Option<ShapeId> {
        self.selected
    }

    /// Number of shapes per kind, in [`ShapeKind::ALL`] order.
    pub fn counts(&self) -> [usize; ShapeKind::COUNT] {
        self.shapes.counts()
    }

    /// Id of the shape at `index` in a kind's authoring vector.
    pub fn id_at(&self, at: ShapeRef) -> Option<ShapeId> {
        self.ids
            .get(at.kind.slot())
            .and_then(|table| table.get(at.index).copied())
    }

    /// Where a shape id currently lives.
    pub fn locate(&self, id: ShapeId) -> Option<ShapeRef> {
        for kind in ShapeKind::ALL {
            let table = &self.ids[kind.slot()];
            if let Ok(index) = table.binary_search(&id) {
                return Some(ShapeRef::new(kind, index));
            }
        }
        None
    }

    pub fn selected_ref(&self) -> Option<ShapeRef> {
        self.selected.and_then(|id| self.locate(id))
    }

    /// Flattened position of a shape (points, polylines, polygons, sectors), the
    /// index space `--select-plot` speaks.
    pub fn ordinal_of(&self, id: ShapeId) -> Option<usize> {
        let at = self.locate(id)?;
        let mut ordinal = 0;
        for kind in ShapeKind::ALL {
            if kind == at.kind {
                return Some(ordinal + at.index);
            }
            ordinal += self.ids[kind.slot()].len();
        }
        None
    }

    /// Shape id at a flattened position, see [`Self::ordinal_of`].
    pub fn id_by_ordinal(&self, ordinal: usize) -> Option<ShapeId> {
        let mut remaining = ordinal;
        for kind in ShapeKind::ALL {
            let table = &self.ids[kind.slot()];
            if remaining < table.len() {
                return Some(table[remaining]);
            }
            remaining -= table.len();
        }
        None
    }

    /// Clone one shape out of the document.
    pub fn data(&self, id: ShapeId) -> Option<ShapeData> {
        let at = self.locate(id)?;
        Some(match at.kind {
            ShapeKind::Point => ShapeData::Point(self.shapes.points[at.index]),
            ShapeKind::Polyline => ShapeData::Polyline(self.shapes.polylines[at.index].clone()),
            ShapeKind::Polygon => ShapeData::Polygon(self.shapes.polygons[at.index].clone()),
            ShapeKind::Sector => ShapeData::Sector(self.shapes.sectors[at.index]),
        })
    }

    /// Geographic anchor of a shape: the marker position, the sector centre, or
    /// the average of a path's vertices.
    pub fn shape_center(&self, id: ShapeId) -> Option<[f64; 2]> {
        let at = self.locate(id)?;
        Some(match at.kind {
            ShapeKind::Point => {
                let point = &self.shapes.points[at.index];
                [point.lon, point.lat]
            }
            ShapeKind::Polyline => ring_center(&self.shapes.polylines[at.index].points),
            ShapeKind::Polygon => ring_center(&self.shapes.polygons[at.index].ring),
            ShapeKind::Sector => {
                let sector = &self.shapes.sectors[at.index];
                [sector.lon, sector.lat]
            }
        })
    }

    /// Select a shape, or clear the selection with `None`. Returns true when the
    /// selection changed. Selecting an unknown id clears the selection.
    pub fn select(&mut self, id: Option<ShapeId>) -> bool {
        let id = match id {
            Some(id) if self.locate(id).is_some() => Some(id),
            _ => None,
        };
        if self.selected == id {
            return false;
        }
        self.selected = id;
        true
    }

    pub fn snapshot(&self) -> PlotSnapshot {
        PlotSnapshot {
            shapes: self.shapes.clone(),
            ids: self.ids.clone(),
            selected: self.selected,
        }
    }

    pub fn restore(&mut self, snapshot: &PlotSnapshot) {
        self.shapes = snapshot.shapes.clone();
        self.ids = snapshot.ids.clone();
        self.selected = snapshot.selected;
    }

    /// Delete the selected shape. Returns the removed id (for logging) and clears
    /// the selection; pushes one undo step.
    pub fn delete_selected(&mut self) -> Option<ShapeId> {
        let id = self.selected?;
        let at = self.locate(id)?;
        let snapshot = self.snapshot();
        match at.kind {
            ShapeKind::Point => {
                self.shapes.points.remove(at.index);
            }
            ShapeKind::Polyline => {
                self.shapes.polylines.remove(at.index);
            }
            ShapeKind::Polygon => {
                self.shapes.polygons.remove(at.index);
            }
            ShapeKind::Sector => {
                self.shapes.sectors.remove(at.index);
            }
        }
        self.ids[at.kind.slot()].remove(at.index);
        self.selected = None;
        self.push_undo(snapshot);
        self.edits += 1;
        Some(id)
    }

    /// Start dragging `id` from the geographic point under the cursor.
    pub fn begin_drag(&mut self, id: ShapeId, anchor: [f64; 2]) -> bool {
        let Some(at) = self.locate(id) else {
            return false;
        };
        let Some(origin) = self.data(id) else {
            return false;
        };
        self.pending_undo = Some(self.snapshot());
        self.drag = Some(ShapeDrag {
            id,
            at,
            origin,
            anchor,
            delta: [0.0; 2],
            moved: false,
        });
        true
    }

    /// Geographic anchor of the active drag (the point under the press).
    pub fn drag_anchor(&self) -> Option<[f64; 2]> {
        self.drag.as_ref().map(|drag| drag.anchor)
    }

    /// Move the dragged shape to `origin + delta`. Deltas are geographic degrees
    /// relative to the press position, so re-applying a delta is idempotent and
    /// the shape cannot drift over a long gesture.
    pub fn drag_to(&mut self, delta: [f64; 2]) -> bool {
        if self.drag.as_ref().is_none_or(|drag| drag.delta == delta) {
            // No grab, or the pointer did not actually move: no rebuild.
            return false;
        }
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        let mut changed = false;
        if delta[0].is_finite()
            && delta[1].is_finite()
            && let Some(at) = self.locate(drag.id)
        {
            let mut data = drag.origin.clone();
            data.translate(delta[0], delta[1]);
            drag.at = at;
            drag.delta = delta;
            if delta[0] != 0.0 || delta[1] != 0.0 {
                drag.moved = true;
            }
            self.write(at, data);
            changed = true;
        }
        self.drag = Some(drag);
        changed
    }

    /// Finish the drag. Returns the shape id when the gesture actually moved the
    /// shape (i.e. when one undo step was committed).
    pub fn end_drag(&mut self) -> Option<ShapeId> {
        let drag = self.drag.take()?;
        let snapshot = self.pending_undo.take();
        if !drag.moved {
            return None;
        }
        if let Some(snapshot) = snapshot {
            self.push_undo(snapshot);
        }
        self.edits += 1;
        Some(drag.id)
    }

    /// Undo the most recent committed edit. Returns false when the stack is
    /// empty (the selection is left alone in that case).
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.drag = None;
        self.pending_undo = None;
        self.restore(&snapshot);
        self.edits += 1;
        true
    }

    /// Translate a shape in one shot as a committed edit (scripted edits and
    /// tests; the interactive path uses [`Self::begin_drag`] + [`Self::drag_to`]).
    pub fn translate_shape(&mut self, id: ShapeId, delta: [f64; 2]) -> bool {
        if !self.begin_drag(id, [0.0, 0.0]) {
            return false;
        }
        self.drag_to(delta);
        self.end_drag().is_some()
    }

    fn write(&mut self, at: ShapeRef, data: ShapeData) {
        if data.kind() != at.kind {
            log::warn!(
                "plot document: refusing to write a {} into the {} slot",
                data.kind().label(),
                at.kind.label()
            );
            return;
        }
        match data {
            ShapeData::Point(point) => self.shapes.points[at.index] = point,
            ShapeData::Polyline(polyline) => self.shapes.polylines[at.index] = polyline,
            ShapeData::Polygon(polygon) => self.shapes.polygons[at.index] = polygon,
            ShapeData::Sector(sector) => self.shapes.sectors[at.index] = sector,
        }
    }

    fn push_undo(&mut self, snapshot: PlotSnapshot) {
        if self.undo.len() == UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
    }
}

impl Default for PlotDocument {
    fn default() -> Self {
        Self::demo()
    }
}

fn translate_path(points: &mut [[f64; 2]], dlon: f64, dlat: f64) {
    for point in points {
        point[0] = normalize_lon(point[0] + dlon);
        point[1] += dlat;
    }
}

/// Wrap a longitude into `[-180, 180)`.
fn normalize_lon(lon: f64) -> f64 {
    let wrapped = (lon + 180.0).rem_euclid(360.0) - 180.0;
    // `rem_euclid` can return exactly 360.0 for a tiny negative input.
    if wrapped >= 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

/// The equivalent of `lon` closest to `reference`: the longitude unwrapping a
/// shape needs so a ring crossing the antimeridian is built from continuous
/// degrees instead of being drawn the long way round.
fn nearest_lon(lon: f64, reference: f64) -> f64 {
    lon + 360.0 * ((reference - lon) / 360.0).round()
}

/// One contiguous run of plot batches that belongs to the same layer and draw
/// phase. Drawing the groups in order is what makes a low-order layer paint
/// underneath a high-order one, even when both use different primitives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawGroup {
    pub layer: u32,
    pub phase: u8,
    pub blend: BlendMode,
    /// `fill` vertex range, `lines`/`points` instance ranges.
    pub fill: (u32, u32),
    pub lines: (u32, u32),
    pub points: (u32, u32),
}

impl DrawGroup {
    fn is_empty(&self) -> bool {
        self.fill.0 == self.fill.1 && self.lines.0 == self.lines.1 && self.points.0 == self.points.1
    }
}

/// CPU-side tessellation result: three batches, ready for one upload each.
#[derive(Clone, Debug, Default)]
pub struct PlotGeometry {
    pub fill: Vec<PlotVertex>,
    pub lines: Vec<PlotLineInstance>,
    pub points: Vec<PlotPointInstance>,
    /// Batch ranges in draw order (one per layer/phase run).
    pub groups: Vec<DrawGroup>,
}

impl PlotGeometry {
    /// X extent `[min, max]` of the three batches in anchored plane metres.
    /// Only meaningful for [`SceneMode::Plane`] geometry (`z = 0`); globe
    /// vertices are absolute ECEF.
    fn x_bounds(&self) -> [f64; 2] {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut include = |x: f32| {
            min = min.min(x as f64);
            max = max.max(x as f64);
        };
        for vertex in &self.fill {
            include(vertex.position[0]);
        }
        for line in &self.lines {
            include(line.a[0]);
            include(line.b[0]);
        }
        for point in &self.points {
            include(point.center[0]);
        }
        if min.is_finite() {
            [min, max]
        } else {
            [0.0, 0.0]
        }
    }

    /// The demo batches, without a document. Kept as the shape-only entry point
    /// (acceptance tooling and the tests use it); [`Self::from_document`] is what
    /// the live scene rebuilds through.
    #[allow(dead_code)]
    pub fn demo(mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        Self::from_shapes(&DemoShapes::demo(), mode, ellipsoid)
    }

    /// Tessellate authoring shapes with no selection highlight.
    #[allow(dead_code)]
    pub fn from_shapes(shapes: &DemoShapes, mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        Self::from_shapes_selected(shapes, None, mode, ellipsoid)
    }

    /// Tessellate the document, re-styling the selected shape.
    pub fn from_document(document: &PlotDocument, mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        let mut geometry =
            Self::from_shapes_selected(document.shapes(), document.selected_ref(), mode, ellipsoid);
        geometry.push_elements(&Projector::new(mode, ellipsoid), document);
        geometry
    }

    /// Append the layered elements in draw order.
    ///
    /// Points, lines and areas reuse the three existing batches. Icons and
    /// labels are carried by the model but their GPU passes are not wired yet,
    /// so they add no geometry and no draw calls.
    fn push_elements(&mut self, projector: &Projector, document: &PlotDocument) {
        let mut current: Option<(u32, i32, u8, BlendMode)> = None;
        for index in document.draw_order() {
            let element = &document.elements()[index];
            let emphasis = element.emphasis();
            // A new layer/phase run starts a new draw group, so the batch is a
            // concatenation of contiguous groups that can be replayed in order.
            let layer = document.layers().layer(element.layer());
            let blend = layer
                .map(|layer| layer.blend_mode)
                .unwrap_or(BlendMode::Normal);
            let key = (
                element.layer().0,
                element.order(),
                element.kind().phase(),
                blend,
            );
            if current != Some(key) {
                self.close_group();
                self.groups.push(DrawGroup {
                    layer: key.0,
                    phase: key.2,
                    blend: key.3,
                    fill: (self.fill.len() as u32, self.fill.len() as u32),
                    lines: (self.lines.len() as u32, self.lines.len() as u32),
                    points: (self.points.len() as u32, self.points.len() as u32),
                });
                current = Some(key);
            }
            if let PlotElement::Icon(_) | PlotElement::Label(_) = element {
                continue;
            }
            let opacity = layer
                .map(|layer| layer.opacity.clamp(0.0, 1.0))
                .unwrap_or(1.0);
            let dim = |color: [f32; 4]| [color[0], color[1], color[2], color[3] * opacity];
            match element {
                PlotElement::Point(point) => {
                    let position = point.position();
                    let projected =
                        projector.project(position[0], position[1], 0.0, 0.0, LIFT_POINT_M);
                    self.points.push(PlotPointInstance {
                        center: [
                            projected[0],
                            projected[1],
                            projected[2],
                            point.size_px * emphasis.weight(),
                        ],
                        color: dim(point.resolved_stroke()),
                        params: [point.shape.code(), 0.0, 0.0, 0.0],
                    });
                }
                PlotElement::Line(line) => {
                    if line.points.len() < 2 {
                        continue;
                    }
                    let center = ring_center(&line.points);
                    let local = local_path(projector, &line.points, center);
                    self.push_segments_styled(
                        projector,
                        center,
                        &local,
                        line.resolved_stroke_px(),
                        dim(line.resolved_stroke()),
                        line.dash,
                    );
                    if line.arrow_size_m > 0.0 && line.arrows != LineArrow::None {
                        let color = dim(line.resolved_stroke());
                        if line.arrows.end() {
                            self.push_line_arrowhead(
                                projector,
                                center,
                                &local,
                                false,
                                line.arrow_size_m,
                                line.arrow_head_width_m,
                                color,
                            );
                        }
                        if line.arrows.start() {
                            self.push_line_arrowhead(
                                projector,
                                center,
                                &local,
                                true,
                                line.arrow_size_m,
                                line.arrow_head_width_m,
                                color,
                            );
                        }
                    }
                }
                PlotElement::Area(area) => {
                    if area.ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&area.ring);
                    let local = local_path(projector, &area.ring, center);
                    if let Some((_image, tile, offset, rotation)) = Self::image_for_fill(area.fill_style, document) {
                        self.push_polygon_image_gpu(projector, center, &local, tile, offset, rotation);
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(area.resolved_fill()),
                            area.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        area.resolved_stroke_px(),
                        dim(area.resolved_stroke()),
                        area.dash,
                    );
                }
                PlotElement::Arrow(arrow) => {
                    let ring = arrow.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let Some((_image, tile, offset, rotation)) = Self::image_for_fill(arrow.fill_style, document) {
                        self.push_polygon_image_gpu(projector, center, &local, tile, offset, rotation);
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(arrow.resolved_fill()),
                            arrow.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        arrow.resolved_stroke_px(),
                        dim(arrow.resolved_stroke()),
                        DashStyle::Solid,
                    );
                    if arrow.vertex_heads && arrow.points.len() > 2 {
                        let color = dim(arrow.resolved_fill());
                        let size = arrow.head_length_m.max(arrow.width_m * 4.0);
                        let width = arrow.head_width_m.max(arrow.width_m * 1.6);
                        for index in 1..arrow.points.len() - 1 {
                            let pair = [arrow.points[index - 1], arrow.points[index]];
                            self.push_line_arrowhead(
                                projector,
                                center,
                                &pair,
                                false,
                                size,
                                width,
                                color,
                            );
                        }
                    }
                }
                PlotElement::Rectangle(rectangle) => {
                    let ring = rectangle.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let FillStyle::Image { pattern, tile, offset, rotation_deg } = rectangle.fill_style
                        && document.image_pattern(pattern).is_some()
                    {
                        self.push_rectangle_image_gpu(
                            projector,
                            [rectangle.lon, rectangle.lat],
                            rectangle.width_m,
                            rectangle.height_m,
                            rectangle.rotation_deg,
                            tile,
                            offset,
                            rotation_deg,
                        );
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(rectangle.resolved_fill()),
                            rectangle.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        rectangle.resolved_stroke_px(),
                        dim(rectangle.resolved_stroke()),
                        rectangle.dash,
                    );
                }
                PlotElement::Ellipse(ellipse) => {
                    let ring = ellipse.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let Some((_image, tile, offset, rotation)) = Self::image_for_fill(ellipse.fill_style, document) {
                        self.push_polygon_image_gpu(projector, center, &local, tile, offset, rotation);
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(ellipse.resolved_fill()),
                            ellipse.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        ellipse.resolved_stroke_px(),
                        dim(ellipse.resolved_stroke()),
                        ellipse.dash,
                    );
                }
                PlotElement::Arc(arc) => {
                    let path = arc.path();
                    if path.len() < 2 {
                        continue;
                    }
                    let center = arc.position();
                    let local = local_path(projector, &path, center);
                    self.push_segments_styled(
                        projector,
                        center,
                        &local,
                        arc.resolved_stroke_px(),
                        dim(arc.resolved_stroke()),
                        arc.dash,
                    );
                }
                PlotElement::Curve(curve) => {
                    let path = curve.path();
                    if path.len() < 2 {
                        continue;
                    }
                    let center = curve.position();
                    let local = local_path(projector, &path, center);
                    if curve.is_closed() {
                        if let Some((_image, tile, offset, rotation)) = Self::image_for_fill(curve.fill_style, document) {
                            self.push_polygon_image_gpu(projector, center, &local, tile, offset, rotation);
                        } else {
                            self.push_fill_styled(
                                projector,
                                center,
                                &local,
                                true,
                                dim(curve.resolved_fill()),
                                curve.fill_style,
                            );
                        }
                        let mut outline = local.clone();
                        outline.push(local[0]);
                        self.push_segments_styled(
                            projector,
                            center,
                            &outline,
                            curve.resolved_stroke_px(),
                            dim(curve.resolved_stroke()),
                            curve.dash,
                        );
                    } else {
                        self.push_segments_styled(
                            projector,
                            center,
                            &local,
                            curve.resolved_stroke_px(),
                            dim(curve.resolved_stroke()),
                            curve.dash,
                        );
                        if curve.arrow_size_m > 0.0 && curve.arrows != LineArrow::None {
                            let color = dim(curve.resolved_stroke());
                            if curve.arrows.end() {
                                self.push_line_arrowhead(
                                    projector,
                                    center,
                                    &local,
                                    false,
                                    curve.arrow_size_m,
                                    curve.arrow_head_width_m,
                                    color,
                                );
                            }
                            if curve.arrows.start() {
                                self.push_line_arrowhead(
                                    projector,
                                    center,
                                    &local,
                                    true,
                                    curve.arrow_size_m,
                                    curve.arrow_head_width_m,
                                    color,
                                );
                            }
                        }
                    }
                }
                PlotElement::SearchArea(area) => {
                    let ring = area.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    if let Some((_image, tile, offset, rotation)) = Self::image_for_fill(area.fill_style, document) {
                        self.push_polygon_image_gpu(projector, center, &local, tile, offset, rotation);
                    } else {
                        self.push_fill_styled(
                            projector,
                            center,
                            &local,
                            true,
                            dim(area.resolved_fill()),
                            area.fill_style,
                        );
                    }
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        area.resolved_stroke_px(),
                        dim(area.resolved_stroke()),
                        area.dash,
                    );
                }
                PlotElement::Sector(sector) => {
                    let ring = sector.ring();
                    if ring.len() < 3 {
                        continue;
                    }
                    if let Some((_image, tile, offset, rotation)) = Self::image_for_fill(sector.fill_style, document) {
                        let center = ring_center(&ring);
                        let local = local_path(projector, &ring, center);
                        self.push_polygon_image_gpu(projector, center, &local, tile, offset, rotation);
                        let mut outline = local.clone();
                        outline.push(local[0]);
                        self.push_segments_styled(
                            projector,
                            center,
                            &outline,
                            sector.resolved_stroke_px(),
                            dim(sector.resolved_stroke()),
                            sector.dash,
                        );
                        continue;
                    }
                    if projector.mode == SceneMode::Globe {
                        // The local east/north frame is singular at the poles
                        // and badly distorted around them. Draw globe sectors
                        // from their geographic ring directly in ECEF instead.
                        self.push_globe_sector(
                            projector,
                            [sector.lon, sector.lat],
                            &ring,
                            sector.is_full_circle(),
                            dim(sector.resolved_fill()),
                            sector.fill_style,
                            dim(sector.resolved_stroke()),
                            sector.resolved_stroke_px(),
                            sector.dash,
                        );
                        continue;
                    }
                    let center = ring_center(&ring);
                    let local = local_path(projector, &ring, center);
                    self.push_fill_styled(
                        projector,
                        center,
                        &local,
                        true,
                        dim(sector.resolved_fill()),
                        sector.fill_style,
                    );
                    let mut outline = local.clone();
                    outline.push(local[0]);
                    self.push_segments_styled(
                        projector,
                        center,
                        &outline,
                        sector.resolved_stroke_px(),
                        dim(sector.resolved_stroke()),
                        sector.dash,
                    );
                }
                PlotElement::Icon(_) | PlotElement::Label(_) => {}
            }
        }
        self.close_group();
        self.groups.retain(|group| !group.is_empty());
    }

    /// Extend the batch ranges of the group being filled to the current lengths.
    fn close_group(&mut self) {
        if let Some(group) = self.groups.last_mut() {
            group.fill.1 = self.fill.len() as u32;
            group.lines.1 = self.lines.len() as u32;
            group.points.1 = self.points.len() as u32;
        }
    }

    /// Tessellate `shapes` into the three batches, with `selected` highlighted.
    ///
    /// Highlighting never adds a draw call: a selected area re-colours its fill
    /// and outline, a selected line gains a wider translucent pass plus a crisp
    /// stroke, and a selected point marker gains a halo instance. All of it stays
    /// inside the same three instance/vertex buffers.
    pub fn from_shapes_selected(
        shapes: &DemoShapes,
        selected: Option<ShapeRef>,
        mode: SceneMode,
        ellipsoid: Ellipsoid,
    ) -> Self {
        let projector = Projector::new(mode, ellipsoid);
        let mut geometry = Self::default();
        let is_selected =
            |kind: ShapeKind, index: usize| selected == Some(ShapeRef::new(kind, index));

        for (index, point) in shapes.points.iter().enumerate() {
            let position = projector.project(point.lon, point.lat, 0.0, 0.0, LIFT_POINT_M);
            if is_selected(ShapeKind::Point, index) {
                // Halo first: the point pipeline blends in instance order, so the
                // bright marker lands on top of its own glow.
                geometry.points.push(PlotPointInstance {
                    center: [
                        position[0],
                        position[1],
                        position[2],
                        point.size_px * SELECT_POINT_HALO_SCALE,
                    ],
                    color: SELECT_GLOW,
                    params: [0.0, 0.0, 0.0, 0.0],
                });
                geometry.points.push(PlotPointInstance {
                    center: [
                        position[0],
                        position[1],
                        position[2],
                        point.size_px * SELECT_POINT_SCALE,
                    ],
                    color: SELECT_POINT,
                    params: [0.0, 0.0, 0.0, 0.0],
                });
            } else {
                geometry.points.push(PlotPointInstance {
                    center: [position[0], position[1], position[2], point.size_px],
                    color: point.color,
                    params: [0.0, 0.0, 0.0, 0.0],
                });
            }
        }

        for (index, polyline) in shapes.polylines.iter().enumerate() {
            let center = ring_center(&polyline.points);
            let local = local_path(&projector, &polyline.points, center);
            if is_selected(ShapeKind::Polyline, index) {
                geometry.push_segments(
                    &projector,
                    center,
                    &local,
                    polyline.width_px + SELECT_GLOW_BONUS_PX,
                    SELECT_GLOW,
                );
                geometry.push_segments(
                    &projector,
                    center,
                    &local,
                    polyline.width_px + SELECT_WIDTH_BONUS_PX,
                    SELECT_STROKE,
                );
            } else {
                geometry.push_segments(
                    &projector,
                    center,
                    &local,
                    polyline.width_px,
                    polyline.color,
                );
            }
        }

        for (index, polygon) in shapes.polygons.iter().enumerate() {
            let center = ring_center(&polygon.ring);
            let local = local_path(&projector, &polygon.ring, center);
            let highlighted = is_selected(ShapeKind::Polygon, index);
            let fill = if highlighted {
                SELECT_FILL
            } else {
                polygon.fill
            };
            geometry.push_fill(&projector, center, &local, true, fill);
            // Closed outline, drawn one layer above the fill.
            let mut outline = local.clone();
            outline.push(local[0]);
            if highlighted {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    polygon.width_px + SELECT_GLOW_BONUS_PX,
                    SELECT_GLOW,
                );
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    polygon.width_px + SELECT_WIDTH_BONUS_PX,
                    SELECT_STROKE,
                );
            } else {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    polygon.width_px,
                    polygon.stroke,
                );
            }
        }

        for (index, sector) in shapes.sectors.iter().enumerate() {
            let full = sector.is_full_circle();
            let center = [sector.lon, sector.lat];
            let highlighted = is_selected(ShapeKind::Sector, index);
            let fill = if highlighted {
                SELECT_FILL
            } else {
                sector.fill
            };
            let geographic = geosector_ring(sector);
            if projector.mode == SceneMode::Globe {
                geometry.push_globe_sector_fill(
                    &projector,
                    center,
                    &geographic,
                    full,
                    fill,
                    FillStyle::Solid,
                );
                if highlighted {
                    geometry.push_globe_sector_stroke(
                        &projector,
                        &geographic,
                        sector.width_px + SELECT_GLOW_BONUS_PX,
                        SELECT_GLOW,
                        DashStyle::Solid,
                    );
                    geometry.push_globe_sector_stroke(
                        &projector,
                        &geographic,
                        sector.width_px + SELECT_WIDTH_BONUS_PX,
                        SELECT_STROKE,
                        DashStyle::Solid,
                    );
                } else {
                    geometry.push_globe_sector_stroke(
                        &projector,
                        &geographic,
                        sector.width_px,
                        sector.stroke,
                        DashStyle::Solid,
                    );
                }
                continue;
            }

            let ring = sector_ring(sector);
            geometry.push_fill(&projector, center, &ring, full, fill);

            // Outline: closed ring for a disc, arc plus both radii for a sector.
            let mut outline: Vec<[f64; 2]> = Vec::with_capacity(ring.len() + 2);
            if !full {
                outline.push([0.0, 0.0]);
            }
            outline.extend_from_slice(&ring);
            if full {
                outline.push(ring[0]);
            } else {
                outline.push([0.0, 0.0]);
            }
            if highlighted {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    sector.width_px + SELECT_GLOW_BONUS_PX,
                    SELECT_GLOW,
                );
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    sector.width_px + SELECT_WIDTH_BONUS_PX,
                    SELECT_STROKE,
                );
            } else {
                geometry.push_segments(
                    &projector,
                    center,
                    &outline,
                    sector.width_px,
                    sector.stroke,
                );
            }
        }

        geometry
    }

    /// One path as instanced screen-space segments (no closing edge).
    fn push_segments(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        path: &[[f64; 2]],
        width_px: f32,
        color: [f32; 4],
    ) {
        self.push_segments_styled(projector, center, path, width_px, color, DashStyle::Solid);
    }

    /// Like [`Self::push_segments`], with a dash pattern. The phase accumulates
    /// along the path in metres, so the pattern runs across segment joins.
    fn push_segments_styled(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        path: &[[f64; 2]],
        width_px: f32,
        color: [f32; 4],
        dash: DashStyle,
    ) {
        let (dash_m, gap_m) = dash.metrics();
        let mut phase_m = 0.0_f32;
        for pair in path.windows(2) {
            self.push_segment_styled(
                projector,
                center,
                pair[0],
                pair[1],
                width_px,
                color,
                dash,
                dash_m,
                gap_m,
                &mut phase_m,
            );
        }
    }

    /// A fill fan in shape-local metres, tessellated into concentric rings so
    /// the chord sag stays small on the globe. `full` closes the ring (disc)
    /// instead of leaving the two radial edges of a sector.
    fn push_fill(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        color: [f32; 4],
    ) {
        self.push_fill_styled(projector, center, ring, full, color, FillStyle::Solid);
    }

    fn push_fill_styled(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        color: [f32; 4],
        fill_style: FillStyle,
    ) {
        let params = fill_style.params();
        let count = ring.len();
        if count < 3 {
            return;
        }
        let gradient = match fill_style {
            FillStyle::LinearGradient {
                start,
                end,
                angle_deg,
            } => Some((start, end, angle_deg.to_radians())),
            _ => None,
        };
        let (axis_sin, axis_cos) = gradient
            .map(|(_, _, angle)| angle.sin_cos())
            .unwrap_or((0.0, 1.0));
        let (mut min_projection, mut max_projection) = (f64::INFINITY, f64::NEG_INFINITY);
        if gradient.is_some() {
            for offset in ring {
                let projection = offset[0] * axis_cos as f64 + offset[1] * axis_sin as f64;
                min_projection = min_projection.min(projection);
                max_projection = max_projection.max(projection);
            }
        }
        let gradient_color = |offset: [f64; 2]| {
            let (start, end) = gradient.map(|(start, end, _)| (start, end))?;
            let span = (max_projection - min_projection).max(1.0);
            let projection = offset[0] * axis_cos as f64 + offset[1] * axis_sin as f64;
            let t = ((projection - min_projection) / span).clamp(0.0, 1.0) as f32;
            Some([
                start[0] + (end[0] - start[0]) * t,
                start[1] + (end[1] - start[1]) * t,
                start[2] + (end[2] - start[2]) * t,
                start[3] + (end[3] - start[3]) * t,
            ])
        };
        let steps = FILL_RADIAL_STEPS.max(1);
        let mut local_rings: Vec<Vec<[f64; 2]>> = Vec::with_capacity(steps + 1);
        let mut rings: Vec<Vec<[f32; 3]>> = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let locals: Vec<[f64; 2]> = ring.iter().map(|offset| [offset[0] * t, offset[1] * t]).collect();
            rings.push(
                locals
                    .iter()
                    .map(|offset| {
                        projector.project(center[0], center[1], offset[0], offset[1], LIFT_FILL_M)
                    })
                    .collect(),
            );
            local_rings.push(locals);
        }

        let shared = rings[0][0];
        let shared_local = local_rings[0][0];
        let span = if full { count } else { count - 1 };
        for index in 0..span {
            let next = (index + 1) % count;
            if let Some(gradient) = gradient {
                let _ = gradient;
                let c0 = gradient_color(shared_local).unwrap_or(color);
                let c1 = gradient_color(local_rings[1][index]).unwrap_or(color);
                let c2 = gradient_color(local_rings[1][next]).unwrap_or(color);
                self.push_triangle_colored(shared, rings[1][index], rings[1][next], c0, c1, c2, params);
            } else {
                self.push_triangle(shared, rings[1][index], rings[1][next], color, params);
            }
            for step in 1..steps {
                let inner = &rings[step];
                let outer = &rings[step + 1];
                if let Some(_gradient) = gradient {
                    let c0 = gradient_color(local_rings[step][index]).unwrap_or(color);
                    let c1 = gradient_color(local_rings[step + 1][index]).unwrap_or(color);
                    let c2 = gradient_color(local_rings[step + 1][next]).unwrap_or(color);
                    let c3 = gradient_color(local_rings[step][next]).unwrap_or(color);
                    self.push_triangle_colored(
                        inner[index],
                        outer[index],
                        outer[next],
                        c0,
                        c1,
                        c2,
                        params,
                    );
                    self.push_triangle_colored(
                        inner[index],
                        outer[next],
                        inner[next],
                        c0,
                        c2,
                        c3,
                        params,
                    );
                } else {
                    self.push_triangle(inner[index], outer[index], outer[next], color, params);
                    self.push_triangle(inner[index], outer[next], inner[next], color, params);
                }
            }
        }
    }

    fn push_triangle_colored(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        ca: [f32; 4],
        cb: [f32; 4],
        cc: [f32; 4],
        params: [f32; 4],
    ) {
        self.fill.push(PlotVertex { position: a, color: ca, params, uv: [0.0, 0.0] });
        self.fill.push(PlotVertex { position: b, color: cb, params, uv: [0.0, 0.0] });
        self.fill.push(PlotVertex { position: c, color: cc, params, uv: [0.0, 0.0] });
    }

    #[allow(clippy::too_many_arguments)]
    fn push_triangle_uv(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        ca: [f32; 4],
        cb: [f32; 4],
        cc: [f32; 4],
        params: [f32; 4],
        ua: [f32; 2],
        ub: [f32; 2],
        uc: [f32; 2],
    ) {
        self.fill.push(PlotVertex { position: a, color: ca, params, uv: ua });
        self.fill.push(PlotVertex { position: b, color: cb, params, uv: ub });
        self.fill.push(PlotVertex { position: c, color: cc, params, uv: uc });
    }

    /// One screen-space segment. On the globe a long chord is split so the line
    /// does not sink through the ellipsoid between its endpoints.
    #[allow(clippy::too_many_arguments)]
    fn push_segment_styled(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        from: [f64; 2],
        to: [f64; 2],
        width_px: f32,
        color: [f32; 4],
        dash: DashStyle,
        dash_m: f32,
        gap_m: f32,
        phase_m: &mut f32,
    ) {
        let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
        let steps = if projector.mode == SceneMode::Globe {
            ((length / MAX_CHORD_M).ceil() as usize).max(1)
        } else {
            1
        };
        let half_width = width_px * 0.5;
        let params = [dash.code(), dash_m, gap_m, 0.0];
        let mut previous = projector.project(center[0], center[1], from[0], from[1], LIFT_LINE_M);
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            let east = from[0] + (to[0] - from[0]) * t;
            let north = from[1] + (to[1] - from[1]) * t;
            let current = projector.project(center[0], center[1], east, north, LIFT_LINE_M);
            // The phase is the distance along the path where this piece starts;
            // the shader converts it to pixels so the pattern keeps its on-screen
            // size while the polyline stays one continuous dash sequence.
            self.lines.push(PlotLineInstance {
                a: [previous[0], previous[1], previous[2], half_width],
                b: [current[0], current[1], current[2], 0.0],
                color,
                params: [params[0], params[1], params[2], *phase_m],
            });
            previous = current;
            *phase_m += (length / steps as f64) as f32;
        }
    }

    /// Geographic sector/circle on the globe. The ring is already in lon/lat
    /// and is valid across the poles, so project it directly instead of going
    /// through a local east/north frame.
    #[allow(clippy::too_many_arguments)]
fn sample_image(
    image: &ImagePattern,
    u: f32,
    v: f32,
    tile: f32,
    offset: [f32; 2],
    rotation_deg: f32,
) -> [f32; 4] {
    let (sin, cos) = rotation_deg.to_radians().sin_cos();
    let du = u - 0.5;
    let dv = v - 0.5;
    let ru = du * cos - dv * sin + 0.5 + offset[0];
    let rv = du * sin + dv * cos + 0.5 + offset[1];
    image.sample_bilinear(
        (ru * tile).rem_euclid(1.0),
        (rv * tile).rem_euclid(1.0),
    )
}

    fn image_for_fill<'a>(
        style: FillStyle,
        document: &'a PlotDocument,
    ) -> Option<(&'a ImagePattern, f32, [f32; 2], f32)> {
        match style {
            FillStyle::Image { pattern, tile, offset, rotation_deg } => document
            .image_pattern(pattern)
            .map(|image| (image, tile, offset, rotation_deg)),
            _ => None,
        }
    }

    /// GPU texture path: same ring/cell test as the CPU fallback, but emits UVs
    /// and a texture-style parameter so the fragment shader samples the image.
    fn push_polygon_image_gpu(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        tile: f32,
        offset: [f32; 2],
        uv_rotation_deg: f32,
    ) {
        if ring.len() < 3 {
            return;
        }
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in ring {
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        let width = (max[0] - min[0]).max(1.0);
        let height = (max[1] - min[1]).max(1.0);
        let cells = 32usize;
        let (uv_sin, uv_cos) = uv_rotation_deg.to_radians().sin_cos();
        let params = [5.0, 0.0, 0.0, 0.0];
        let color = [1.0, 1.0, 1.0, 1.0];
        for row in 0..cells {
            for column in 0..cells {
                let u0 = column as f64 / cells as f64;
                let u1 = (column + 1) as f64 / cells as f64;
                let v0 = row as f64 / cells as f64;
                let v1 = (row + 1) as f64 / cells as f64;
                let x0 = min[0] + width * u0;
                let x1 = min[0] + width * u1;
                let y0 = min[1] + height * v0;
                let y1 = min[1] + height * v1;
                if !point_in_ring(ring, [(x0 + x1) * 0.5, (y0 + y1) * 0.5]) {
                    continue;
                }
                let a = projector.project(center[0], center[1], x0, y0, LIFT_FILL_M);
                let b = projector.project(center[0], center[1], x1, y0, LIFT_FILL_M);
                let c = projector.project(center[0], center[1], x1, y1, LIFT_FILL_M);
                let d = projector.project(center[0], center[1], x0, y1, LIFT_FILL_M);
                let uv = |u: f64, v: f64| {
                    let du = u as f32 - 0.5;
                    let dv = v as f32 - 0.5;
                    let ru = du * uv_cos - dv * uv_sin + 0.5 + offset[0];
                    let rv = du * uv_sin + dv * uv_cos + 0.5 + offset[1];
                    [(ru * tile).rem_euclid(1.0), (rv * tile).rem_euclid(1.0)]
                };
                let (ua, ub, uc, ud) = (uv(u0, v0), uv(u1, v0), uv(u1, v1), uv(u0, v1));
                self.push_triangle_uv(a, b, c, color, color, color, params, ua, ub, uc);
                self.push_triangle_uv(a, c, d, color, color, color, params, ua, uc, ud);
            }
        }
    }

    /// Approximate a bitmap fill over an arbitrary local ring. Cells are kept
    /// when their centre is inside the ring; this is a CPU rasterisation path,
    /// not a GPU texture sample.
    #[allow(dead_code)]
    fn push_polygon_image_fill(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        image: &ImagePattern,
        tile: f32,
        offset: [f32; 2],
        rotation_deg: f32,
    ) {
        if ring.len() < 3 {
            return;
        }
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in ring {
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        let width = (max[0] - min[0]).max(1.0);
        let height = (max[1] - min[1]).max(1.0);
        let cells = 32usize;
        let params = [0.0, 0.0, 0.0, 0.0];
        for row in 0..cells {
            for column in 0..cells {
                let u0 = column as f64 / cells as f64;
                let u1 = (column + 1) as f64 / cells as f64;
                let v0 = row as f64 / cells as f64;
                let v1 = (row + 1) as f64 / cells as f64;
                let x0 = min[0] + width * u0;
                let x1 = min[0] + width * u1;
                let y0 = min[1] + height * v0;
                let y1 = min[1] + height * v1;
                let centre = [(x0 + x1) * 0.5, (y0 + y1) * 0.5];
                if !point_in_ring(ring, centre) {
                    continue;
                }
                let a = projector.project(center[0], center[1], x0, y0, LIFT_FILL_M);
                let b = projector.project(center[0], center[1], x1, y0, LIFT_FILL_M);
                let c = projector.project(center[0], center[1], x1, y1, LIFT_FILL_M);
                let d = projector.project(center[0], center[1], x0, y1, LIFT_FILL_M);
                let ca = Self::sample_image(image, u0 as f32, v0 as f32, tile, offset, rotation_deg);
                let cb = Self::sample_image(image, u1 as f32, v0 as f32, tile, offset, rotation_deg);
                let cc = Self::sample_image(image, u1 as f32, v1 as f32, tile, offset, rotation_deg);
                let cd = Self::sample_image(image, u0 as f32, v1 as f32, tile, offset, rotation_deg);
                self.push_triangle_colored(a, b, c, ca, cb, cc, params);
                self.push_triangle_colored(a, c, d, ca, cc, cd, params);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_rectangle_image_gpu(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        width_m: f64,
        height_m: f64,
        rotation_deg: f64,
        tile: f32,
        offset: [f32; 2],
        uv_rotation_deg: f32,
    ) {
        let cells = 32usize;
        let (sin, cos) = rotation_deg.to_radians().sin_cos();
        let (uv_sin, uv_cos) = uv_rotation_deg.to_radians().sin_cos();
        let hw = width_m * 0.5;
        let hh = height_m * 0.5;
        let mut points = Vec::with_capacity((cells + 1) * (cells + 1));
        let mut uvs = Vec::with_capacity((cells + 1) * (cells + 1));
        for row in 0..=cells {
            for column in 0..=cells {
                let u = column as f64 / cells as f64;
                let v = row as f64 / cells as f64;
                let local_x = -hw + u * width_m;
                let local_y = -hh + v * height_m;
                let east = local_x * cos - local_y * sin;
                let north = local_x * sin + local_y * cos;
                points.push(projector.project(center[0], center[1], east, north, LIFT_FILL_M));
                let du = u as f32 - 0.5;
                let dv = v as f32 - 0.5;
                let ru = du * uv_cos - dv * uv_sin + 0.5 + offset[0];
                let rv = du * uv_sin + dv * uv_cos + 0.5 + offset[1];
                uvs.push([(ru * tile).rem_euclid(1.0), (rv * tile).rem_euclid(1.0)]);
            }
        }
        let stride = cells + 1;
        let params = [5.0, 0.0, 0.0, 0.0];
        let color = [1.0, 1.0, 1.0, 1.0];
        for row in 0..cells {
            for column in 0..cells {
                let a = row * stride + column;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                self.push_triangle_uv(
                    points[a], points[b], points[c], color, color, color, params, uvs[a], uvs[b], uvs[c],
                );
                self.push_triangle_uv(
                    points[b], points[d], points[c], color, color, color, params, uvs[b], uvs[d], uvs[c],
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments, dead_code)]
    fn push_rectangle_image_fill(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        width_m: f64,
        height_m: f64,
        rotation_deg: f64,
        image: &ImagePattern,
        tile: f32,
        offset: [f32; 2],
        uv_rotation_deg: f32,
    ) {
        let cells = 32usize;
        let (sin, cos) = rotation_deg.to_radians().sin_cos();
        let hw = width_m * 0.5;
        let hh = height_m * 0.5;
        let mut points = Vec::with_capacity((cells + 1) * (cells + 1));
        let mut colors = Vec::with_capacity((cells + 1) * (cells + 1));
        for row in 0..=cells {
            for column in 0..=cells {
                let u = column as f64 / cells as f64;
                let v = row as f64 / cells as f64;
                let local_x = -hw + u * width_m;
                let local_y = -hh + v * height_m;
                let east = local_x * cos - local_y * sin;
                let north = local_x * sin + local_y * cos;
                points.push(projector.project(
                    center[0],
                    center[1],
                    east,
                    north,
                    LIFT_FILL_M,
                ));
                colors.push(Self::sample_image(image, u as f32, v as f32, tile, offset, uv_rotation_deg));
            }
        }
        let stride = cells + 1;
        let params = [0.0, 0.0, 0.0, 0.0];
        for row in 0..cells {
            for column in 0..cells {
                let a = row * stride + column;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                self.push_triangle_colored(
                    points[a], points[b], points[c], colors[a], colors[b], colors[c], params,
                );
                self.push_triangle_colored(
                    points[b], points[d], points[c], colors[b], colors[d], colors[c], params,
                );
            }
        }
    }

    fn push_line_arrowhead(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        path: &[[f64; 2]],
        start: bool,
        size_m: f64,
        head_width_m: f64,
        color: [f32; 4],
    ) {
        if path.len() < 2 {
            return;
        }
        let (tip, previous) = if start {
            (path[0], path[1])
        } else {
            (path[path.len() - 1], path[path.len() - 2])
        };
        let dx = tip[0] - previous[0];
        let dy = tip[1] - previous[1];
        let length = dx.hypot(dy).max(1.0e-9);
        let ux = dx / length;
        let uy = dy / length;
        let base = [tip[0] - ux * size_m, tip[1] - uy * size_m];
        let wing_width = if head_width_m > 0.0 { head_width_m * 0.5 } else { size_m * 0.55 };
        let wing = [-uy * wing_width, ux * wing_width];
        let a = projector.project(center[0], center[1], base[0] + wing[0], base[1] + wing[1], LIFT_FILL_M);
        let b = projector.project(center[0], center[1], tip[0], tip[1], LIFT_FILL_M);
        let c = projector.project(center[0], center[1], base[0] - wing[0], base[1] - wing[1], LIFT_FILL_M);
        self.push_triangle(a, b, c, color, FillStyle::Solid.params());
    }

    fn push_globe_sector(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        fill: [f32; 4],
        fill_style: FillStyle,
        stroke: [f32; 4],
        stroke_px: f32,
        dash: DashStyle,
    ) {
        self.push_globe_sector_fill(projector, center, ring, full, fill, fill_style);
        self.push_globe_sector_stroke(projector, ring, stroke_px, stroke, dash);
    }

    fn push_globe_sector_fill(
        &mut self,
        projector: &Projector,
        center: [f64; 2],
        ring: &[[f64; 2]],
        full: bool,
        fill: [f32; 4],
        fill_style: FillStyle,
    ) {
        let center_xyz = projector.project_lonlat(center[0], center[1], LIFT_FILL_M);
        let outer = if !full && ring.first().copied() == Some(center) {
            &ring[1..]
        } else {
            ring
        };
        if outer.len() < 3 {
            return;
        }
        let params = fill_style.params();
        let mut points = Vec::with_capacity(outer.len());
        for [lon, lat] in outer {
            points.push(projector.project_lonlat(*lon, *lat, LIFT_FILL_M));
        }
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            self.push_triangle(center_xyz, points[index], points[next], fill, params);
        }
    }

    fn push_globe_sector_stroke(
        &mut self,
        projector: &Projector,
        ring: &[[f64; 2]],
        stroke_px: f32,
        stroke: [f32; 4],
        dash: DashStyle,
    ) {
        if ring.len() < 2 {
            return;
        }
        let mut path: Vec<[f64; 2]> = ring.to_vec();
        path.push(path[0]);
        let (dash_m, gap_m) = dash.metrics();
        let mut phase_m = 0.0_f32;
        for pair in path.windows(2) {
            let from = pair[0];
            let to = pair[1];
            let length_m = distance_m(from, to);
            let steps = ((length_m / MAX_CHORD_M).ceil() as usize).max(1);
            let a = projector.project_lonlat(from[0], from[1], LIFT_LINE_M);
            let b = projector.project_lonlat(to[0], to[1], LIFT_LINE_M);
            let a = Vec3::from_array(a);
            let b = Vec3::from_array(b);
            let radius = (a.length() + b.length()) * 0.5;
            let mut previous = a;
            for step in 1..=steps {
                let t = step as f64 / steps as f64;
                let current = a.lerp(b, t as f32).normalize() * radius;
                self.lines.push(PlotLineInstance {
                    a: [previous.x, previous.y, previous.z, stroke_px * 0.5],
                    b: [current.x, current.y, current.z, 0.0],
                    color: stroke,
                    params: [dash.code(), dash_m, gap_m, phase_m],
                });
                previous = current;
                phase_m += (length_m / steps as f64) as f32;
            }
        }
    }

    fn push_triangle(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        color: [f32; 4],
        params: [f32; 4],
    ) {
        for position in [a, b, c] {
            self.fill.push(PlotVertex {
                position,
                color,
                params,
                uv: [0.0, 0.0],
            });
        }
    }
}

/// Maps geographic coordinates into the render space of one mode.
///
/// "Local" coordinates are metres east/north of a shape centre. Converting a
/// geographic ring to local offsets and projecting them back is exact in both
/// modes, which is what lets the fills and their outlines share one ring.
#[derive(Clone, Copy, Debug)]
struct Projector {
    mode: SceneMode,
    /// 2D render origin in plane metres.
    anchor: [f64; 2],
    ellipsoid: Ellipsoid,
}

impl Projector {
    fn new(mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        Self {
            mode,
            anchor: lonlat_to_plane(DEMO_CENTER_LON, DEMO_CENTER_LAT),
            ellipsoid,
        }
    }

    /// Local east/north metres of a geographic point relative to `center`.
    ///
    /// The longitude is first unwrapped towards `center`, so a ring that
    /// crosses the antimeridian produces continuous local offsets rather than
    /// the long way round the world.
    fn local(&self, lon: f64, lat: f64, center: [f64; 2]) -> [f64; 2] {
        let lon = nearest_lon(lon, center[0]);
        match self.mode {
            SceneMode::Plane => {
                let point = lonlat_to_plane(lon, lat);
                let origin = lonlat_to_plane(center[0], center[1]);
                [point[0] - origin[0], point[1] - origin[1]]
            }
            SceneMode::Globe => {
                let (prime_vertical, meridian) = local_radii(self.ellipsoid, center[1]);
                let lat_rad = center[1].to_radians();
                [
                    (lon - center[0]).to_radians() * prime_vertical * lat_rad.cos(),
                    (lat - center[1]).to_radians() * meridian,
                ]
            }
        }
    }

    /// Render-space position of a local east/north offset from a centre.
    fn project(&self, lon: f64, lat: f64, east_m: f64, north_m: f64, lift_m: f64) -> [f32; 3] {
        match self.mode {
            SceneMode::Plane => {
                let origin = lonlat_to_plane(lon, lat);
                [
                    (origin[0] - self.anchor[0] + east_m) as f32,
                    (origin[1] - self.anchor[1] + north_m) as f32,
                    0.0,
                ]
            }
            SceneMode::Globe => {
                let (target_lon, target_lat) =
                    geodetic_offset(self.ellipsoid, lon, lat, east_m, north_m);
                let point = self.ellipsoid.point(target_lon, target_lat, lift_m);
                [point[0] as f32, point[1] as f32, point[2] as f32]
            }
        }
    }
}

impl Projector {
    /// Render-space position of a geographic point (no local offset).
    fn project_lonlat(&self, lon: f64, lat: f64, lift_m: f64) -> [f32; 3] {
        match self.mode {
            SceneMode::Plane => {
                let origin = lonlat_to_plane(lon, lat);
                [
                    (origin[0] - self.anchor[0]) as f32,
                    (origin[1] - self.anchor[1]) as f32,
                    0.0,
                ]
            }
            SceneMode::Globe => {
                let point = self.ellipsoid.point(lon, lat, lift_m);
                [point[0] as f32, point[1] as f32, point[2] as f32]
            }
        }
    }
}

/// The ellipsoid's two local curvature radii at a latitude: (prime vertical,
/// meridian). They turn metric east/north offsets into lon/lat degrees.
fn local_radii(ellipsoid: Ellipsoid, lat_deg: f64) -> (f64, f64) {
    let e2 = ellipsoid.e2();
    let sin = lat_deg.to_radians().sin();
    let w = (1.0 - e2 * sin * sin).sqrt();
    (ellipsoid.a / w, ellipsoid.a * (1.0 - e2) / (w * w * w))
}

/// Local east/north metres of a geographic offset from `center` on the 2D plane.
///
/// The plane is `x = R璺痩on_rad, y = R璺痩at_rad`, so metric offsets are plain
/// degree offsets; this is the geographic twin of [`Projector::project`]'s plane
/// branch, used by CPU picking to rebuild a sector outline in lon/lat.
pub(crate) fn plane_offset(center: [f64; 2], east_m: f64, north_m: f64) -> (f64, f64) {
    let origin = lonlat_to_plane(center[0], center[1]);
    plane_to_lonlat(origin[0] + east_m, origin[1] + north_m)
}

pub(crate) fn geodetic_offset(
    ellipsoid: Ellipsoid,
    lon: f64,
    lat: f64,
    east_m: f64,
    north_m: f64,
) -> (f64, f64) {
    let (prime_vertical, meridian) = local_radii(ellipsoid, lat);
    let cos_lat = lat.to_radians().cos().max(1.0e-6);
    (
        lon + (east_m / (prime_vertical * cos_lat)).to_degrees(),
        lat + (north_m / meridian).to_degrees(),
    )
}

/// Sampled outline of a circle/sector in local east/north metres: the arc, left
/// open for a full sweep so the ring can be closed by wrapping. Shared by the
/// fill tessellation and by CPU picking (which rebuilds it in lon/lat).
/// Geographic ring for a legacy `GeoSector`: the local arc is lifted back onto
/// the sphere so it stays valid at the poles (the plane path keeps using
/// `sector_ring` offsets directly).
pub(crate) fn geosector_ring(sector: &GeoSector) -> Vec<[f64; 2]> {
    let full = sector.is_full_circle();
    let arc = sector_ring(sector);
    let mut ring = Vec::with_capacity(arc.len() + 1);
    if !full {
        ring.push([sector.lon, sector.lat]);
    }
    ring.extend(arc.into_iter().map(|[east, north]| {
        let (lon, lat) = sphere_offset(sector.lon, sector.lat, east, north);
        [lon, lat]
    }));
    ring
}

pub(crate) fn sector_ring(sector: &GeoSector) -> Vec<[f64; 2]> {
    let full = sector.is_full_circle();
    let sweep = (sector.end_deg - sector.start_deg).abs();
    let segments = if full {
        CIRCLE_SEGMENTS
    } else {
        ((sweep / 360.0) * CIRCLE_SEGMENTS as f64).ceil().max(8.0) as usize
    };
    arc_offsets(sector.radius_m, sector.start_deg, sector.end_deg, segments)
}

/// Sampled circular arc in local east/north metres. A full sweep omits the
/// duplicate end point so the ring can be closed by wrapping.
fn arc_offsets(radius_m: f64, start_deg: f64, end_deg: f64, segments: usize) -> Vec<[f64; 2]> {
    let sweep = (end_deg - start_deg).to_radians();
    let full = (sweep.abs() - std::f64::consts::TAU).abs() < 1.0e-6;
    let count = if full { segments } else { segments + 1 };
    let segments = segments.max(1) as f64;
    (0..count)
        .map(|index| {
            let angle = start_deg.to_radians() + sweep * (index as f64 / segments);
            [radius_m * angle.cos(), radius_m * angle.sin()]
        })
        .collect()
}

/// Longitude/latitude centre of a ring, using a circular mean so a ring that
/// straddles the antimeridian lands on the seam (180°) instead of 0°.
fn point_in_ring(ring: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    let mut previous = ring.len() - 1;
    for current in 0..ring.len() {
        let a = ring[current];
        let b = ring[previous];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

pub(crate) fn ring_center(ring: &[[f64; 2]]) -> [f64; 2] {
    if ring.is_empty() {
        return [0.0, 0.0];
    }
    let reference = ring[0][0];
    let mut lon = 0.0;
    let mut lat = 0.0;
    for point in ring {
        lon += nearest_lon(point[0], reference);
        lat += point[1];
    }
    let count = ring.len() as f64;
    [normalize_lon(lon / count), lat / count]
}

/// Convert a geographic path into local east/north metres around `center`.
fn local_path(projector: &Projector, points: &[[f64; 2]], center: [f64; 2]) -> Vec<[f64; 2]> {
    points
        .iter()
        .map(|point| projector.local(point[0], point[1], center))
        .collect()
}

fn distance_px(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn segment_distance_px(a: [f32; 2], b: [f32; 2], point: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let length2 = ab[0] * ab[0] + ab[1] * ab[1];
    if length2 <= 1.0e-6 {
        return distance_px(a, point);
    }
    let t = (((point[0] - a[0]) * ab[0] + (point[1] - a[1]) * ab[1]) / length2).clamp(0.0, 1.0);
    distance_px([a[0] + ab[0] * t, a[1] + ab[1] * t], point)
}

fn polyline_hit<F>(points: &[[f64; 2]], point: [f32; 2], project: &F, tolerance: f32) -> bool
where
    F: Fn([f64; 2]) -> Option<[f32; 2]>,
{
    let projected: Vec<[f32; 2]> = points.iter().filter_map(|each| project(*each)).collect();
    if projected.len() == 1 {
        return distance_px(projected[0], point) <= tolerance;
    }
    projected
        .windows(2)
        .any(|window| segment_distance_px(window[0], window[1], point) <= tolerance)
}

fn area_hit<F>(ring: &[[f64; 2]], point: [f32; 2], project: &F) -> bool
where
    F: Fn([f64; 2]) -> Option<[f32; 2]>,
{
    let projected: Vec<[f32; 2]> = ring.iter().filter_map(|each| project(*each)).collect();
    if projected.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut previous = projected.len() - 1;
    for current in 0..projected.len() {
        let (a, b) = (projected[current], projected[previous]);
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let crossing = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < crossing {
                inside = !inside;
            }
        }
        previous = current;
    }
    inside
}

/// Deterministic value in `[0, 1)`; identical on every platform, unlike
/// `f64::sin`-derived hashes.
fn hash01(seed: u32) -> f64 {
    let mut x = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    (x >> 8) as f64 / 16_777_216.0
}

fn demo_points() -> Vec<GeoPoint> {
    const PALETTE: [[f32; 3]; 6] = [
        [0.35, 0.86, 1.00],
        [1.00, 0.72, 0.25],
        [0.55, 1.00, 0.62],
        [1.00, 0.40, 0.55],
        [0.78, 0.68, 1.00],
        [1.00, 0.95, 0.80],
    ];
    const COLS: usize = 20;
    const ROWS: usize = DEMO_POINT_COUNT / COLS;
    let mut points = Vec::with_capacity(DEMO_POINT_COUNT);
    for index in 0..DEMO_POINT_COUNT {
        let col = (index % COLS) as f64;
        let row = (index / COLS) as f64;
        // Grid cell centre, then a deterministic jitter so the batch reads as
        // scattered plot markers rather than a lattice.
        let cell_lon = (col + 0.5) / COLS as f64 - 0.5;
        let cell_lat = (row + 0.5) / ROWS as f64 - 0.5;
        let jitter_lon = hash01(index as u32 * 2 + 1) - 0.5;
        let jitter_lat = hash01(index as u32 * 2 + 2) - 0.5;
        let lon = DEMO_CENTER_LON + cell_lon * 11.0 + jitter_lon * 0.24;
        let lat = DEMO_CENTER_LAT + cell_lat * 8.4 + jitter_lat * 0.20;
        let size_px = 4.0 + hash01(index as u32 * 7 + 3) * 7.0;
        let color = PALETTE[(hash01(index as u32 * 13 + 5) * 6.0) as usize % PALETTE.len()];
        let alpha = 0.80 + 0.20 * hash01(index as u32 * 17 + 7) as f32;
        points.push(GeoPoint {
            lon,
            lat,
            size_px: size_px as f32,
            color: [color[0], color[1], color[2], alpha],
        });
    }
    points
}

fn demo_polyline() -> GeoPolyline {
    const STEPS: usize = 12;
    let mut points = Vec::with_capacity(STEPS);
    for step in 0..STEPS {
        let t = step as f64 / (STEPS - 1) as f64;
        let lon = DEMO_CENTER_LON - 5.6 + 11.2 * t;
        let lat = DEMO_CENTER_LAT + 2.9 + 2.8 * (t * std::f64::consts::PI).sin() - 4.6 * t;
        points.push([lon, lat]);
    }
    GeoPolyline {
        points,
        width_px: DEMO_LINE_WIDTH_PX,
        color: [0.32, 0.96, 1.00, 0.95],
    }
}

fn demo_polygon() -> GeoPolygon {
    const VERTICES: usize = 24;
    let center = [DEMO_CENTER_LON - 3.8, DEMO_CENTER_LAT - 3.3];
    let mut ring = Vec::with_capacity(VERTICES);
    for index in 0..VERTICES {
        let angle = std::f64::consts::TAU * index as f64 / VERTICES as f64;
        // Irregular ring: a lobed radius plus a mild east/west bias.
        let radius = 2.05 * (1.0 + 0.24 * (3.0 * angle).sin() + 0.10 * (5.0 * angle).cos());
        ring.push([
            center[0] + radius * angle.cos() * 1.08,
            center[1] + radius * angle.sin() * 0.88,
        ]);
    }
    GeoPolygon {
        ring,
        fill: [1.00, 0.62, 0.22, 0.30],
        stroke: [1.00, 0.80, 0.45, 0.95],
        width_px: 2.0,
    }
}

/// Owns the three dynamic batches, the editable document and the rebuild policy.
pub struct PlotScene {
    pub fill_buffer: wgpu::Buffer,
    pub line_buffer: wgpu::Buffer,
    pub point_buffer: wgpu::Buffer,
    pub fill_vertex_count: u32,
    pub line_instance_count: u32,
    pub point_instance_count: u32,
    /// Batch ranges in draw order (one per layer/phase run); empty falls back
    /// to one draw of the whole batch, which is what the legacy shape path uses.
    pub groups: Vec<DrawGroup>,
    /// Draw calls the group ranges emit for one world copy.
    draw_calls: u32,
    pub stats: PlotStats,
    /// 2D render origin in plane metres; the plot uniform shifts the plane
    /// camera by `anchor - camera ground point`.
    pub anchor_plane: [f64; 2],
    /// Plane-mode x extent `[min, max]` of the three batches, in metres relative
    /// to `anchor_plane`. Used to decide which world copies to draw when the
    /// view straddles the antimeridian.
    plane_x_bounds: [f64; 2],
    document: PlotDocument,
    built: Option<(SceneMode, Ellipsoid)>,
    /// Set by every document edit; forces the next [`Self::update`] to rebuild.
    dirty: bool,
}

/// Plane x offsets of the world copies whose geometry intersects the view.
///
/// `x_bounds` is the extent of the plot batches relative to `anchor_plane`, so
/// the absolute extent is `anchor_plane[0] + x_bounds`. A copy is drawn when
/// that extent, shifted by a whole world circumference, overlaps the visible
/// x range. Kept free-standing (rather than a `PlotScene` method) so the culling
/// can be unit tested without a GPU.
pub(crate) fn world_copies_in_view(
    anchor_plane: [f64; 2],
    x_bounds: [f64; 2],
    camera: &PlaneCamera,
    aspect: f64,
) -> Vec<f64> {
    let half_width = camera.half_extent(aspect).0;
    let center_x = lonlat_to_plane(camera.center_lon, camera.center_lat)[0];
    let view_min = center_x - half_width;
    let view_max = center_x + half_width;
    let min_x = anchor_plane[0] + x_bounds[0];
    let max_x = anchor_plane[0] + x_bounds[1];
    let mut offsets = Vec::with_capacity(3);
    for copy in -1..=1 {
        let offset = copy as f64 * EARTH_CIRCUMFERENCE;
        if max_x + offset >= view_min && min_x + offset <= view_max {
            offsets.push(offset);
        }
    }
    offsets
}

impl PlotScene {
    pub fn new(gpu: &GpuContext, mode: SceneMode, ellipsoid: Ellipsoid) -> Self {
        Self::with_document(gpu, PlotDocument::demo(), mode, ellipsoid)
    }

    /// Build a scene from an already authored document (tests and future
    /// tactical overlays).
    pub fn with_document(
        gpu: &GpuContext,
        document: PlotDocument,
        mode: SceneMode,
        ellipsoid: Ellipsoid,
    ) -> Self {
        let mut scene = Self {
            fill_buffer: dynamic_vertex_buffer(gpu, "ew_gis plot fill vertices", 0),
            line_buffer: dynamic_vertex_buffer(gpu, "ew_gis plot line instances", 0),
            point_buffer: dynamic_vertex_buffer(gpu, "ew_gis plot point instances", 0),
            fill_vertex_count: 0,
            line_instance_count: 0,
            point_instance_count: 0,
            groups: Vec::new(),
            draw_calls: 0,
            stats: PlotStats::default(),
            anchor_plane: lonlat_to_plane(DEMO_CENTER_LON, DEMO_CENTER_LAT),
            plane_x_bounds: [0.0, 0.0],
            document,
            built: None,
            dirty: true,
        };
        scene.update(gpu, mode, ellipsoid);
        scene
    }

    /// The editable document behind the batches. Read-only: edits go through the
    /// `select` / `drag` / `delete` / `undo` methods so the rebuild is scheduled.
    pub fn document(&self) -> &PlotDocument {
        &self.document
    }

    /// Mutable document access for label offsets and other authoring metadata
    /// that must not force a geometry rebuild (labels are screen-space).
    pub fn document_mut(&mut self) -> &mut PlotDocument {
        &mut self.document
    }

    /// Replace the document with a freshly authored one (a live layer merged new
    /// shapes). The scene keeps its buffers and its rebuild policy: the next
    /// [`Self::update`] rewrites the three batches. Selection and undo history
    /// belong to the document, so the replacement starts with an empty history.
    pub fn replace_document(&mut self, document: PlotDocument) {
        self.document = document;
        self.dirty = true;
    }

    /// Rebuild the CPU tessellation and the three buffers when the mode (or the
    /// reference ellipsoid) changed, or when the document was edited. Returns
    /// true when buffers were rewritten.
    ///
    /// There is no camera argument on purpose: vertices are anchored (2D) or
    /// absolute ECEF (3D), so panning and orbiting never rebuild geometry. The
    /// camera only contributes the per-frame clip matrix built by
    /// [`Self::camera_plane`] / [`Self::camera_globe`].
    pub fn update(&mut self, gpu: &GpuContext, mode: SceneMode, ellipsoid: Ellipsoid) -> bool {
        let document_dirty = self.document.take_dirty();
        if self.built == Some((mode, ellipsoid)) && !self.dirty && !document_dirty {
            return false;
        }
        let started = std::time::Instant::now();
        let geometry = PlotGeometry::from_document(&self.document, mode, ellipsoid);
        self.plane_x_bounds = if mode == SceneMode::Plane {
            geometry.x_bounds()
        } else {
            [0.0, 0.0]
        };
        let tessellate_ms = started.elapsed().as_secs_f64() * 1000.0;

        self.fill_buffer = dynamic_vertex_buffer(
            gpu,
            "ew_gis plot fill vertices",
            geometry.fill.len() * size_of::<PlotVertex>(),
        );
        self.line_buffer = dynamic_vertex_buffer(
            gpu,
            "ew_gis plot line instances",
            geometry.lines.len() * size_of::<PlotLineInstance>(),
        );
        self.point_buffer = dynamic_vertex_buffer(
            gpu,
            "ew_gis plot point instances",
            geometry.points.len() * size_of::<PlotPointInstance>(),
        );

        if !geometry.fill.is_empty() {
            gpu.queue
                .write_buffer(&self.fill_buffer, 0, bytemuck::cast_slice(&geometry.fill));
        }
        if !geometry.lines.is_empty() {
            gpu.queue
                .write_buffer(&self.line_buffer, 0, bytemuck::cast_slice(&geometry.lines));
        }
        if !geometry.points.is_empty() {
            gpu.queue.write_buffer(
                &self.point_buffer,
                0,
                bytemuck::cast_slice(&geometry.points),
            );
        }

        self.fill_vertex_count = geometry.fill.len() as u32;
        self.line_instance_count = geometry.lines.len() as u32;
        self.point_instance_count = geometry.points.len() as u32;
        self.groups = geometry.groups;
        self.draw_calls = if self.groups.is_empty() {
            u32::from(!geometry.fill.is_empty())
                + u32::from(!geometry.lines.is_empty())
                + u32::from(!geometry.points.is_empty())
        } else {
            self.groups
                .iter()
                .map(|group| {
                    u32::from(group.fill.0 != group.fill.1)
                        + u32::from(group.lines.0 != group.lines.1)
                        + u32::from(group.points.0 != group.points.1)
                })
                .sum()
        };
        log::debug!(
            "plot draw groups: {} ({} draw calls): {:?}",
            self.groups.len(),
            self.draw_calls,
            self.groups
        );
        self.stats = PlotStats {
            points: geometry.points.len(),
            segments: geometry.lines.len(),
            fill_triangles: geometry.fill.len() / 3,
            fill_vertices: geometry.fill.len(),
            rebuilds: self.stats.rebuilds + 1,
            rebuild_ms: started.elapsed().as_secs_f64() * 1000.0,
            tessellate_ms,
        };
        self.built = Some((mode, ellipsoid));
        self.dirty = false;

        log::info!(
            "plot geometry rebuilt for {}: {} fill triangles ({} vertices), {} segments, {} points, {:.3} ms (tessellation {:.3} ms)",
            mode.label(),
            self.stats.fill_triangles,
            self.stats.fill_vertices,
            self.stats.segments,
            self.stats.points,
            self.stats.rebuild_ms,
            self.stats.tessellate_ms
        );
        true
    }

    /// Select a shape (or clear with `None`); schedules a rebuild on change.
    pub fn select(&mut self, id: Option<ShapeId>) -> bool {
        let changed = self.document.select(id);
        self.dirty |= changed;
        changed
    }

    /// Delete the selected shape; schedules a rebuild when something was removed.
    pub fn delete_selected(&mut self) -> Option<ShapeId> {
        let removed = self.document.delete_selected();
        self.dirty |= removed.is_some();
        removed
    }

    /// Undo the last committed edit; schedules a rebuild when the stack was not
    /// empty.
    pub fn undo(&mut self) -> bool {
        let undone = self.document.undo();
        self.dirty |= undone;
        undone
    }

    pub fn begin_drag(&mut self, id: ShapeId, anchor: [f64; 2]) -> bool {
        self.document.begin_drag(id, anchor)
    }

    /// Move the grabbed shape; schedules a rebuild when the shape was written.
    pub fn drag_to(&mut self, delta: [f64; 2]) -> bool {
        let changed = self.document.drag_to(delta);
        self.dirty |= changed;
        changed
    }

    /// Release the grab. Returns the shape id when one edit step was committed.
    pub fn end_drag(&mut self) -> Option<ShapeId> {
        self.document.end_drag()
    }

    /// Translate a shape as one committed edit (the scripted `--move-plot` path).
    pub fn translate_shape(&mut self, id: ShapeId, delta: [f64; 2]) -> bool {
        let changed = self.document.translate_shape(id, delta);
        self.dirty |= changed;
        changed
    }

    /// Resolve the shared plot uniform for the 2D plane: the plane camera's
    /// matrix shifted so the anchor-relative vertices land on the same ground
    /// point the camera looks at.
    /// Draw calls the layered plot emits for one world copy (0 when the
    /// document is empty).
    pub fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Draw a plane-mode camera for the world copy `offset_m` metres away.
    pub fn camera_plane(&self, camera: &PlaneCamera, aspect: f64, screen: [f32; 2]) -> PlotCamera {
        self.camera_plane_at(camera, aspect, screen, 0.0)
    }

    /// [`Self::camera_plane`] shifted by `offset_m` along plane x, one per world
    /// copy when the view straddles the antimeridian.
    pub fn camera_plane_at(
        &self,
        camera: &PlaneCamera,
        aspect: f64,
        screen: [f32; 2],
        offset_m: f64,
    ) -> PlotCamera {
        let ground = lonlat_to_plane(camera.center_lon, camera.center_lat);
        let shift = Vec3::new(
            (self.anchor_plane[0] + offset_m - ground[0]) as f32,
            (self.anchor_plane[1] - ground[1]) as f32,
            0.0,
        );
        PlotCamera {
            view_proj: camera.view_proj(aspect) * Mat4::from_translation(shift),
            eye: camera.eye(),
            screen,
            depth_bias: plane_depth_bias(camera.height, camera.near),
        }
    }

    /// Plane x extent of the batches, in metres relative to `anchor_plane`.
    pub fn plane_x_bounds(&self) -> [f64; 2] {
        self.plane_x_bounds
    }

    /// Plane x offsets of the world copies whose geometry intersects the view.
    ///
    /// The camera centre is clamped to ±180°, so a view spans under two worlds
    /// and at most two copies of the anchored plot can be visible at once. An
    /// empty result means the whole overlay is off screen.
    pub fn plane_copy_offsets(&self, camera: &PlaneCamera, aspect: f64) -> Vec<f64> {
        world_copies_in_view(self.anchor_plane, self.plane_x_bounds, camera, aspect)
    }

    /// Resolve the shared plot uniform for the 3D globe. Vertices are already
    /// absolute ECEF, so the globe's clip matrix is used unchanged.
    pub fn camera_globe(&self, view: &GlobeView, screen: [f32; 2]) -> PlotCamera {
        PlotCamera {
            view_proj: view.view_proj_f32(),
            eye: view.eye_relative,
            screen,
            depth_bias: GLOBE_BIAS,
        }
    }
}

/// Depth bias for the 2D plane, in clip space (a fraction of `w`). The plot is
/// exactly coplanar with the tile quads and one f32 depth step at a 9,000 km
/// eye altitude is ~10 km of ground distance, so the separation has to be
/// synthetic. Two bounds set it:
///
/// * at least a few f32 depth ULP, so tile/plot rounding never decides the test
///   (the two paths evaluate the same matrix product in a different order);
/// * at most half the icon overlay's altitude, because the icon pass runs after
///   the fills and does not write depth, and it must not be punched out.
fn plane_depth_bias(height: f64, near: f32) -> [f32; 3] {
    let height = height.max(1.0);
    let clearance = 0.5 * demo_altitude(height as f32) as f64;
    let cap = clearance * near.max(1.0) as f64 / (height * height);
    let base = (cap as f32).clamp(PLANE_BIAS_MIN, PLANE_BIAS_MAX);
    [base, base + PLANE_BIAS_STEP, base + 2.0 * PLANE_BIAS_STEP]
}

fn dynamic_vertex_buffer(gpu: &GpuContext, label: &str, size: usize) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(4) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_element_kinds() -> (PlotDocument, Vec<ElementId>) {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let ids = vec![
            document.add_point(layer, 116.0, 39.0, 5.0),
            document.add_line(layer, vec![[116.0, 39.0], [117.0, 40.0]]),
            document.add_area(layer, vec![[116.0, 39.0], [117.0, 39.0], [117.0, 40.0]]),
            document.add_sector(layer, 116.0, 39.0, 20_000.0, 0.0, 90.0),
            document.add_icon(layer, 116.0, 39.0, 12.0, 1),
            document.add_label(layer, 116.0, 39.0, LabelSpec::simple("target")),
        ];
        (document, ids)
    }

    #[test]
    fn should_expose_the_same_common_state_api_on_every_element() {
        let (mut document, ids) = all_element_kinds();
        let group = document.layers_mut().add_group("g");
        for id in &ids {
            let element = document.element_mut(*id).unwrap();
            element.set_enabled(false);
            assert!(!element.is_enabled());
            element.set_enabled(true);
            assert!(element.enabled());

            element.set_visible(false);
            assert!(!element.is_visible());
            element.set_visible(true);
            assert!(element.is_visible());

            element.add_group(group);
            assert_eq!(element.groups(), &[group]);
            element.remove_group(group);
            assert!(element.groups().is_empty());
            element.add_group(group);
            element.clear_groups();
            assert!(element.groups().is_empty());

            element.set_fill([0.1, 0.2, 0.3, 0.4]);
            element.set_stroke([0.5, 0.6, 0.7, 0.8]);
            element.set_stroke_px(3.5);
            assert_eq!(element.style().fill, [0.1, 0.2, 0.3, 0.4]);
            assert_eq!(element.style().stroke, [0.5, 0.6, 0.7, 0.8]);
            assert_eq!(element.style().stroke_px, 3.5);
            element.style_mut().stroke_px = 4.5;
            assert_eq!(element.style().stroke_px, 4.5);
        }
    }

    #[test]
    fn should_expose_geometry_setters_and_queries_on_each_kind() {
        let (mut document, ids) = all_element_kinds();
        let [point, line, area, sector, icon, label] = ids.as_slice() else {
            unreachable!()
        };
        match document.element_mut(*point).unwrap() {
            PlotElement::Point(point) => {
                point.set_position(100.0, 20.0);
                point.set_size_px(9.0);
                assert_eq!(point.position(), [100.0, 20.0]);
                assert_eq!(point.bounds(), Some([100.0, 20.0, 100.0, 20.0]));
                assert_eq!(point.label_anchor(), Some([100.0, 20.0]));
            }
            _ => unreachable!(),
        }
        match document.element_mut(*line).unwrap() {
            PlotElement::Line(line) => {
                line.set_points(vec![[1.0, 2.0], [3.0, 4.0]]);
                line.points_mut().push([5.0, 6.0]);
                assert_eq!(line.position(), [3.0, 4.0]);
                assert_eq!(line.label_anchor(), Some([3.0, 4.0]));
                assert!(line.bounds().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*area).unwrap() {
            PlotElement::Area(area) => {
                area.set_ring(vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]]);
                area.ring_mut().push([0.0, 2.0]);
                assert_eq!(area.position(), [1.0, 1.0]);
                assert!(area.bounds().is_some());
                assert!(area.label_anchor().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*sector).unwrap() {
            PlotElement::Sector(sector) => {
                sector.set_center(10.0, 20.0);
                sector.set_radius_m(50_000.0);
                sector.set_sweep(10.0, 80.0);
                assert_eq!(sector.position(), [10.0, 20.0]);
                assert!(sector.bounds().is_some());
                assert!(sector.label_anchor().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*icon).unwrap() {
            PlotElement::Icon(icon) => {
                icon.set_position(30.0, 40.0);
                icon.set_size_px(24.0);
                icon.set_rotation_deg(45.0);
                icon.set_glyph(7);
                assert_eq!(icon.position(), [30.0, 40.0]);
                assert_eq!(icon.bounds(), Some([30.0, 40.0, 30.0, 40.0]));
                assert!(icon.label_anchor().is_some());
            }
            _ => unreachable!(),
        }
        match document.element_mut(*label).unwrap() {
            PlotElement::Label(label) => {
                label.set_position(50.0, 60.0);
                label.set_text("updated");
                label.set_priority(12);
                label.set_offset_px(4.0, -3.0);
                assert_eq!(label.position(), [50.0, 60.0]);
                assert_eq!(label.bounds(), Some([50.0, 60.0, 50.0, 60.0]));
                assert_eq!(label.label_anchor(), Some([50.0, 60.0]));
                assert_eq!(label.label().unwrap().text, "updated");
                assert_eq!(label.label().unwrap().priority, 12);
                assert_eq!(label.label().unwrap().offset_px, [4.0, -3.0]);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn should_expose_business_id_and_document_style_wrappers() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.upsert_point("target-1", layer, 116.0, 39.0, 4.0);
        assert_eq!(
            document.element(id).unwrap().business_id().map(|id| id.as_str()),
            Some("target-1")
        );
        assert!(document.set_element_fill(id, [1.0, 0.0, 0.0, 1.0]));
        assert!(document.set_element_stroke(id, [0.0, 1.0, 0.0, 1.0]));
        assert!(document.set_element_stroke_px(id, 3.0));
        assert!(document.set_element_style(id, CommonStyle::default()));
    }

    #[test]
    fn should_undo_and_redo_group_and_ungroup() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        document.clear_element_history();
        let group = document.group_elements(&[a, b]).unwrap();
        assert!(document.element(a).unwrap().groups().contains(&group));
        assert!(document.undo_element_edit());
        assert!(document.element(a).unwrap().groups().is_empty());
        assert!(document.layers().group(group).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(a).unwrap().groups().contains(&group));
        assert!(document.layers().group(group).is_some());

        document.clear_element_history();
        assert_eq!(document.ungroup_elements(group), 2);
        assert!(document.element(a).unwrap().groups().is_empty());
        assert!(document.undo_element_edit());
        assert!(document.element(a).unwrap().groups().contains(&group));
        assert!(document.layers().group(group).is_some());
    }

    #[test]
    fn should_undo_and_redo_an_added_element() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        document.clear_element_history();
        let id = document.add_point(layer, 3.0, 4.0, 5.0);
        assert_eq!(document.element_undo_depth(), 1);
        assert!(document.element(id).is_some());
        assert!(document.undo_element_edit());
        assert!(document.element(id).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(id).is_some());
    }

    #[test]
    fn should_undo_and_redo_duplicate_and_remove() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let source = document.add_point(layer, 1.0, 2.0, 5.0);
        document.clear_element_history();
        let copies = document.duplicate_elements(&[source], [1.0, 1.0]);
        assert_eq!(copies.len(), 1);
        assert!(document.element(copies[0]).is_some());
        assert!(document.undo_element_edit());
        assert!(document.element(copies[0]).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(copies[0]).is_some());

        document.clear_element_history();
        assert!(document.remove_element(source));
        assert!(document.element(source).is_none());
        assert!(document.undo_element_edit());
        assert!(document.element(source).is_some());
        assert!(document.redo_element_edit());
        assert!(document.element(source).is_none());
    }

    #[test]
    fn should_undo_a_paste() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let source = document.add_point(layer, 0.0, 0.0, 4.0);
        document.select_elements([source], SelectionMode::Replace);
        document.copy_selected();
        document.clear_element_history();
        let pasted = document.paste_clipboard([2.0, 2.0]);
        assert_eq!(pasted.len(), 1);
        assert!(document.element(pasted[0]).is_some());
        assert!(document.undo_element_edit());
        assert!(document.element(pasted[0]).is_none());
        assert!(document.redo_element_edit());
        assert!(document.element(pasted[0]).is_some());
    }

    #[test]
    fn should_edit_line_and_area_vertices() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let line = document.add_line(layer, vec![[0.0, 0.0], [1.0, 1.0]]);
        assert_eq!(
            document.insert_element_vertex(line, 1, [0.5, 0.25]),
            Ok(())
        );
        assert_eq!(
            document.element_vertices(line),
            Some(vec![[0.0, 0.0], [0.5, 0.25], [1.0, 1.0]])
        );
        assert_eq!(
            document.move_element_vertex(line, 0, [-1.0, -1.0]),
            Ok(())
        );
        assert_eq!(
            document.remove_element_vertex(line, 1),
            Ok(())
        );
        assert_eq!(document.element_vertices(line).unwrap().len(), 2);
        assert_eq!(
            document.remove_element_vertex(line, 0),
            Err(VertexEditError::TooFewVertices)
        );
        assert_eq!(
            document.insert_element_vertex(line, 9, [9.0, 9.0]),
            Err(VertexEditError::IndexOutOfBounds)
        );

        let area = document.add_area(
            layer,
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        );
        assert_eq!(
            document.insert_element_vertex(area, 3, [0.0, 1.0]),
            Ok(())
        );
        assert_eq!(document.element_vertices(area).unwrap().len(), 4);
        assert_eq!(
            document.remove_element_vertex(area, 0),
            Ok(())
        );
        assert_eq!(
            document.remove_element_vertex(area, 0),
            Err(VertexEditError::TooFewVertices)
        );

        let sector = document.add_sector(layer, 0.0, 0.0, 1_000.0, 0.0, 90.0);
        assert_eq!(
            document.move_element_vertex(sector, 0, [0.0, 0.0]),
            Err(VertexEditError::WrongKind)
        );
        assert_eq!(
            document.move_element_vertex(ElementId(999), 0, [0.0, 0.0]),
            Err(VertexEditError::NotFound)
        );
    }

    #[test]
    fn should_undo_a_vertex_edit_inside_a_transaction() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let line = document.add_line(layer, vec![[0.0, 0.0], [1.0, 1.0]]);
        document.clear_element_history();
        assert_eq!(document.begin_element_edit([line]), 1);
        document.move_element_vertex(line, 0, [5.0, 5.0]).unwrap();
        assert!(document.commit_element_edit());
        assert_eq!(
            document.element_vertices(line).unwrap()[0],
            [5.0, 5.0]
        );
        assert!(document.undo_element_edit());
        assert_eq!(
            document.element_vertices(line).unwrap()[0],
            [0.0, 0.0]
        );
    }

    #[test]
    fn should_undo_and_redo_an_element_transaction() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_point(layer, 1.0, 2.0, 5.0);
        document.clear_element_history();
        let original = document.element(id).unwrap().style();
        assert_eq!(document.begin_element_edit([id]), 1);
        document.set_element_fill(id, [1.0, 0.0, 0.0, 1.0]);
        document.set_element_stroke_px(id, 7.0);
        assert!(document.commit_element_edit());
        assert_eq!(document.element_undo_depth(), 1);

        assert!(document.undo_element_edit());
        assert_eq!(document.element(id).unwrap().style(), original);
        assert_eq!(document.element_undo_depth(), 0);
        assert_eq!(document.element_redo_depth(), 1);

        assert!(document.redo_element_edit());
        assert_eq!(document.element(id).unwrap().style().stroke_px, 7.0);
        assert_eq!(document.element_redo_depth(), 0);
    }

    #[test]
    fn should_keep_the_element_index_consistent_after_removal() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        let c = document.add_point(layer, 2.0, 2.0, 4.0);
        assert_eq!(document.element(c).unwrap().layer(), layer);
        assert!(document.remove_element(b));
        assert!(document.element(b).is_none());
        assert_eq!(document.element(c).unwrap().layer(), layer);
        let d = document.add_point(layer, 3.0, 3.0, 4.0);
        assert!(document.element(a).is_some());
        assert!(document.element(c).is_some());
        assert!(document.element(d).is_some());
    }

    #[test]
    fn should_update_many_elements_in_one_batch() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let ids: Vec<_> = (0..1_000)
            .map(|index| document.add_point(layer, index as f64 * 0.1, 39.0, 4.0))
            .collect();
        document.clear_element_history();
        let style = CommonStyle {
            fill: [1.0, 0.0, 0.0, 1.0],
            stroke: [0.0, 1.0, 0.0, 1.0],
            stroke_px: 5.0,
        };
        let started = std::time::Instant::now();
        assert_eq!(document.set_elements_style(ids.clone(), style), 1_000);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        assert!(elapsed < 250.0, "batch style took {elapsed:.1} ms");
        assert!(ids.iter().all(|id| document.element(*id).unwrap().style() == style));
        assert_eq!(document.element_undo_depth(), 1);
        assert!(document.undo_element_edit());
        assert!(ids.iter().all(|id| document.element(*id).unwrap().style() != style));
    }

    #[test]
    fn should_handle_one_hundred_thousand_elements_in_a_batch() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        document.clear_element_history();
        let elements = (0..100_000).map(|index| {
            PlotElement::Point(PointElement::new(
                ElementId(0),
                layer,
                (index % 360) as f64 - 180.0,
                (index / 360) as f64 * 0.1 - 80.0,
                4.0,
            ))
        });
        let started = std::time::Instant::now();
        let ids = document.add_elements(elements);
        let insert_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(ids.len(), 100_000);
        assert!(insert_ms < 5_000.0, "100k insert took {insert_ms:.1} ms");

        let started = std::time::Instant::now();
        assert_eq!(document.translate_elements(ids.clone(), 1.0, 0.5), 100_000);
        let translate_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert!(translate_ms < 5_000.0, "100k translate took {translate_ms:.1} ms");

        let started = std::time::Instant::now();
        assert_eq!(document.remove_elements(ids), 100_000);
        let remove_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert!(remove_ms < 5_000.0, "100k remove took {remove_ms:.1} ms");
        assert!(document.undo_element_edit());
        assert_eq!(document.elements().len(), 100_000);
    }

    #[test]
    fn should_insert_and_remove_elements_in_one_batch() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        document.clear_element_history();
        let elements = (0..10_000).map(|index| {
            PlotElement::Point(PointElement::new(
                ElementId(0),
                layer,
                (index % 360) as f64 - 180.0,
                (index / 360) as f64 - 80.0,
                4.0,
            ))
        });
        let started = std::time::Instant::now();
        let ids = document.add_elements(elements);
        let insert_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(ids.len(), 10_000);
        assert_eq!(document.elements().len(), 10_000);
        assert_eq!(document.element_undo_depth(), 1);
        assert!(insert_ms < 1_000.0, "batch insert took {insert_ms:.1} ms");

        let started = std::time::Instant::now();
        assert_eq!(document.remove_elements(ids), 10_000);
        let remove_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert!(document.elements().is_empty());
        assert!(remove_ms < 1_000.0, "batch remove took {remove_ms:.1} ms");
        assert!(document.undo_element_edit());
        assert_eq!(document.elements().len(), 10_000);
    }

    #[test]
    fn should_fill_a_sector_with_a_bitmap_pattern() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let pattern = document
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255,
                    0, 0, 255, 255, 255, 255, 0, 255,
                ],
            )
            .unwrap();
        let layer = document.layers().default_layer();
        let id = document.add_sector(layer, 116.0, 39.0, 100_000.0, 0.0, 90.0);
        if let Some(PlotElement::Sector(sector)) = document.element_mut(id) {
            sector.set_fill_style(FillStyle::Image { pattern, tile: 1.0, offset: [0.0, 0.0], rotation_deg: 0.0 });
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(geometry.fill.len() / 3 > 100);
    }

    #[test]
    fn should_fill_area_and_ellipse_with_a_bitmap_pattern() {
        use std::collections::HashSet;
        let mut document = PlotDocument::new(DemoShapes::empty());
        let pattern = document
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255,
                    0, 0, 255, 255, 255, 255, 0, 255,
                ],
            )
            .unwrap();
        let layer = document.layers().default_layer();
        let area = document.add_area(
            layer,
            vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
        );
        if let Some(PlotElement::Area(area)) = document.element_mut(area) {
            area.set_fill_style(FillStyle::Image { pattern, tile: 1.0, offset: [0.0, 0.0], rotation_deg: 0.0 });
        }
        let ellipse = document.add_ellipse(layer, 5.0, 5.0, 30_000.0, 15_000.0);
        if let Some(PlotElement::Ellipse(ellipse)) = document.element_mut(ellipse) {
            ellipse.set_fill_style(FillStyle::Image { pattern, tile: 1.0, offset: [0.0, 0.0], rotation_deg: 0.0 });
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let uvs: HashSet<[u32; 2]> = geometry
            .fill
            .iter()
            .map(|vertex| vertex.uv.map(f32::to_bits))
            .collect();
        assert!(uvs.len() > 1);
        assert!(geometry.fill.iter().all(|vertex| vertex.params[0] == 5.0));
        assert!(geometry.fill.len() / 3 > 100);
    }

    #[test]
    fn should_fill_a_rectangle_with_a_bitmap_pattern() {
        use std::collections::HashSet;
        let mut document = PlotDocument::new(DemoShapes::empty());
        let pattern = document
            .add_image_pattern_rgba(
                2,
                2,
                vec![
                    255, 0, 0, 255, 0, 255, 0, 255,
                    0, 0, 255, 255, 255, 255, 0, 255,
                ],
            )
            .expect("pattern");
        let layer = document.layers().default_layer();
        let id = document.add_rectangle(layer, 116.0, 39.0, 100_000.0, 50_000.0);
        if let Some(PlotElement::Rectangle(rect)) = document.element_mut(id) {
            rect.set_fill_style(FillStyle::Image { pattern, tile: 1.0, offset: [0.0, 0.0], rotation_deg: 0.0 });
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let uvs: HashSet<[u32; 2]> = geometry
            .fill
            .iter()
            .map(|vertex| vertex.uv.map(f32::to_bits))
            .collect();
        assert!(uvs.len() > 1);
        assert!(geometry.fill.iter().all(|vertex| vertex.params[0] == 5.0));
        assert!(geometry.fill.len() / 3 > 100);
    }

    #[test]
    fn checker_fill_exposes_shader_parameters() {
        let style = FillStyle::Checker { cell_px: 12.0 };
        assert_eq!(style.code(), 4.0);
        assert_eq!(style.params(), [4.0, 12.0, 0.0, 0.0]);
    }

    #[test]
    fn should_interpolate_a_linear_gradient_fill() {
        use std::collections::HashSet;
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_rectangle(layer, 116.0, 39.0, 100_000.0, 50_000.0);
        if let Some(PlotElement::Rectangle(rect)) = document.element_mut(id) {
            rect.set_fill_style(FillStyle::LinearGradient {
                start: [1.0, 0.0, 0.0, 1.0],
                end: [0.0, 0.0, 1.0, 1.0],
                angle_deg: 0.0,
            });
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let colors: HashSet<[u32; 4]> = geometry
            .fill
            .iter()
            .map(|vertex| vertex.color.map(f32::to_bits))
            .collect();
        assert!(colors.len() > 1, "gradient produced {} colors", colors.len());
    }

    #[test]
    fn should_render_curve_end_arrowheads() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_curve(
            layer,
            vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5], [119.0, 40.5]],
            CurveKind::Cardinal,
        );
        if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
            curve.set_arrows(LineArrow::Both, 20_000.0);
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());
    }

    #[test]
    fn should_add_render_search_areas() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let kinds = [
            SearchAreaKind::polygon(vec![
                [116.0, 39.0],
                [117.0, 39.0],
                [117.0, 40.0],
            ]),
            SearchAreaKind::parallel(vec![[116.0, 39.0], [117.0, 40.0]], 20_000.0),
            SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
            SearchAreaKind::cluster(116.0, 39.0, 50_000.0),
        ];
        for kind in kinds {
            let id = document.add_search_area(layer, kind);
            assert_eq!(
                document.element(id).unwrap().kind(),
                ElementKind::SearchArea
            );
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let parallel = document.add_search_area(
            layer,
            SearchAreaKind::parallel(vec![[0.0, 0.0], [1.0, 1.0]], 10_000.0),
        );
        assert_eq!(document.element_vertices(parallel).unwrap().len(), 2);
        let first = document.upsert_search_area(
            "search-1",
            layer,
            SearchAreaKind::cluster(0.0, 0.0, 10_000.0),
        );
        let second = document.upsert_search_area(
            "search-1",
            layer,
            SearchAreaKind::sector(1.0, 1.0, 20_000.0, 0.0, 180.0),
        );
        assert_eq!(first, second);
        assert!(matches!(
            document.element(second),
            Some(PlotElement::SearchArea(SearchAreaElement {
                kind: SearchAreaKind::Sector { .. },
                ..
            }))
        ));
    }

    #[test]
    fn should_add_render_and_edit_curves() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let points = vec![[116.0, 39.0], [117.0, 40.0], [118.0, 39.5], [119.0, 40.5]];
        let open = document.add_curve(layer, points.clone(), CurveKind::Cardinal);
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.lines.is_empty());
        assert!(geometry.fill.is_empty());

        let closed = document.add_curve(layer, points, CurveKind::Closed);
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());

        let first =
            document.upsert_curve("curve-1", layer, vec![[0.0, 0.0], [1.0, 1.0]], CurveKind::Bezier);
        let second = document.upsert_curve(
            "curve-1",
            layer,
            vec![[0.0, 0.0], [1.0, 0.0], [2.0, 1.0]],
            CurveKind::Closed,
        );
        assert_eq!(first, second);
        assert!(matches!(
            document.element(second),
            Some(PlotElement::Curve(curve)) if curve.is_closed()
        ));
        assert_eq!(document.element_vertices(open).unwrap().len(), 4);
        assert_eq!(document.element_vertices(closed).unwrap().len(), 4);
    }

    #[test]
    fn should_add_render_and_upsert_an_arc() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_arc(layer, 116.0, 39.0, 100_000.0, 0.0, 90.0);
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Arc);
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.lines.is_empty());
        assert!(geometry.fill.is_empty());

        let first = document.upsert_arc("arc-1", layer, 117.0, 40.0, 80_000.0, 30.0, 120.0);
        let second = document.upsert_arc("arc-1", layer, 118.0, 41.0, 60_000.0, 10.0, 80.0);
        assert_eq!(first, second);
        if let Some(PlotElement::Arc(arc)) = document.element(second) {
            assert_eq!(arc.position(), [118.0, 41.0]);
            assert_eq!(arc.radius_m, 60_000.0);
        } else {
            panic!("expected arc");
        }
    }

    #[test]
    fn should_add_render_and_upsert_an_ellipse() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_ellipse(layer, 116.0, 39.0, 100_000.0, 40_000.0);
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Ellipse);
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let first =
            document.upsert_ellipse("ellipse-1", layer, 117.0, 40.0, 80_000.0, 30_000.0);
        let second =
            document.upsert_ellipse("ellipse-1", layer, 118.0, 41.0, 60_000.0, 20_000.0);
        assert_eq!(first, second);
        if let Some(PlotElement::Ellipse(ellipse)) = document.element(second) {
            assert_eq!(ellipse.position(), [118.0, 41.0]);
            assert_eq!(ellipse.semi_major_m, 60_000.0);
        } else {
            panic!("expected ellipse");
        }
    }

    #[test]
    fn should_add_render_and_upsert_a_rectangle() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_rectangle(layer, 116.0, 39.0, 100_000.0, 50_000.0);
        assert_eq!(
            document.element(id).unwrap().kind(),
            ElementKind::Rectangle
        );
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let first = document.upsert_rectangle(
            "box-1",
            layer,
            117.0,
            40.0,
            80_000.0,
            40_000.0,
        );
        let second = document.upsert_rectangle(
            "box-1",
            layer,
            118.0,
            41.0,
            60_000.0,
            30_000.0,
        );
        assert_eq!(first, second);
        if let Some(PlotElement::Rectangle(rect)) = document.element(second) {
            assert_eq!(rect.position(), [118.0, 41.0]);
            assert_eq!(rect.width_m, 60_000.0);
        } else {
            panic!("expected rectangle");
        }
    }

    #[test]
    fn should_render_line_end_arrowheads() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_line(layer, vec![[116.0, 39.0], [118.0, 40.0]]);
        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::End, 20_000.0);
        }
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::Both, 20_000.0);
            line.set_arrow_head_width_m(30_000.0);
        }
        let both =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(both.fill.len() > geometry.fill.len());

        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::None, 0.0);
        }
        let none =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(none.fill.is_empty());
    }

    #[test]
    fn should_add_a_double_headed_arrow() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_arrow_with_head(
            layer,
            vec![[116.0, 39.0], [118.0, 40.0]],
            20_000.0,
            ArrowHead::Both,
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element(id) {
            assert_eq!(arrow.head, ArrowHead::Both);
        } else {
            panic!("expected arrow");
        }
        let single = document.add_arrow(
            layer,
            vec![[116.0, 39.0], [118.0, 40.0]],
            20_000.0,
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element(single) {
            assert_eq!(arrow.head, ArrowHead::End);
        }
    }

    #[test]
    fn should_add_render_and_edit_an_arrow() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_arrow(
            layer,
            vec![[116.0, 39.0], [117.0, 39.5], [118.0, 40.0]],
            20_000.0,
        );
        assert_eq!(document.element(id).unwrap().kind(), ElementKind::Arrow);
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Globe, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());

        let vertices = document.element_vertices(id).expect("arrow vertices");
        assert_eq!(vertices.len(), 3);
        document.clear_element_history();
        assert_eq!(document.begin_element_edit([id]), 1);
        document
            .move_element_vertex(id, 1, [117.5, 39.7])
            .expect("move vertex");
        assert!(document.commit_element_edit());
        assert_eq!(
            document.element_vertices(id).unwrap()[1],
            [117.5, 39.7]
        );
        assert!(document.undo_element_edit());
        assert_eq!(document.element_vertices(id).unwrap()[1], vertices[1]);
    }

    #[test]
    fn should_upsert_an_arrow_by_business_id() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let first = document.upsert_arrow(
            "axis-1",
            layer,
            vec![[116.0, 39.0], [117.0, 40.0]],
            10_000.0,
        );
        let second = document.upsert_arrow(
            "axis-1",
            layer,
            vec![[118.0, 40.0], [119.0, 41.0]],
            30_000.0,
        );
        assert_eq!(first, second);
        assert_eq!(
            document.element_vertices(second).unwrap(),
            vec![[118.0, 40.0], [119.0, 41.0]]
        );
    }

    #[test]
    fn should_order_elements_inside_a_layer() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let first = document.add_point(layer, 0.0, 0.0, 4.0);
        let second = document.add_point(layer, 1.0, 1.0, 4.0);
        assert!(document.set_element_order(first, 10));
        assert!(document.set_element_order(second, -10));
        assert_eq!(document.draw_list(), vec![second, first]);
        assert!(!document.set_element_order(ElementId(999), 0));
    }

    #[test]
    fn should_replace_add_and_toggle_the_element_selection() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        let c = document.add_point(layer, 2.0, 2.0, 4.0);

        document.select_elements([a, b], SelectionMode::Replace);
        assert_eq!(document.selected_elements(), vec![a, b]);
        document.select_elements([c], SelectionMode::Add);
        assert_eq!(document.selected_elements(), vec![a, b, c]);
        document.select_elements([b, ElementId(999)], SelectionMode::Toggle);
        assert_eq!(document.selected_elements(), vec![a, c]);
        assert!(document.is_element_selected(a));
        document.select_elements([b], SelectionMode::Replace);
        assert_eq!(document.selected_elements(), vec![b]);
        document.clear_element_selection();
        assert!(document.selected_elements().is_empty());
    }

    #[test]
    fn should_duplicate_elements_and_copy_the_internal_hierarchy() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let parent = document.upsert_point("parent", layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();

        let copies = document.duplicate_elements(&[parent, child], [2.0, 3.0]);
        assert_eq!(copies.len(), 2);
        assert_eq!(document.parent(copies[1]), Some(copies[0]));
        assert_eq!(document.element(copies[0]).unwrap().business_id(), None);
        assert_eq!(document.selected_elements(), copies);
        assert_ne!(copies[0], parent);

        let child_only = document.duplicate_elements(&[child], [0.0, 0.0]);
        assert_eq!(child_only.len(), 1);
        assert_eq!(document.parent(child_only[0]), None);
    }

    #[test]
    fn should_copy_and_paste_the_selection() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        document.select_elements([a, b], SelectionMode::Replace);
        assert_eq!(document.copy_selected(), 2);
        let pasted = document.paste_clipboard([5.0, 6.0]);
        assert_eq!(pasted.len(), 2);
        assert_eq!(document.selected_elements(), pasted);
        assert!(document.element(pasted[0]).is_some());
        assert!(document.element(pasted[1]).is_some());
    }

    #[test]
    fn should_group_and_ungroup_elements() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 0.0, 0.0, 4.0);
        let b = document.add_point(layer, 1.0, 1.0, 4.0);
        let group = document.group_elements(&[a, b]).expect("group");
        assert_eq!(document.element(a).unwrap().groups(), &[group]);
        assert_eq!(document.element(b).unwrap().groups(), &[group]);

        document.layers_mut().set_group_visible(group, false);
        document.touch();
        assert!(!document.draw_list().contains(&a));
        assert!(!document.draw_list().contains(&b));

        document.layers_mut().set_group_visible(group, true);
        document.touch();
        assert_eq!(document.ungroup_elements(group), 2);
        assert!(document.layers().group(group).is_none());
        assert!(document.element(a).unwrap().groups().is_empty());
    }

    #[test]
    fn should_delete_selected_descendants_once() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let parent = document.add_point(layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();
        document.select_elements([parent, child], SelectionMode::Replace);
        assert_eq!(document.delete_selected_elements(), 2);
        assert!(document.element(parent).is_none());
        assert!(document.element(child).is_none());
        assert!(document.selected_elements().is_empty());
    }

    #[test]
    fn should_render_a_legacy_sector_at_the_pole() {
        let mut shapes = DemoShapes::empty();
        shapes.sectors.push(GeoSector {
            lon: 0.0,
            lat: -89.95,
            radius_m: 350_000.0,
            start_deg: 0.0,
            end_deg: 360.0,
            fill: [0.2, 0.9, 0.7, 0.4],
            stroke: [0.4, 1.0, 0.8, 1.0],
            width_px: 2.0,
        });
        let ring = geosector_ring(&shapes.sectors[0]);
        assert!(ring.iter().all(|point| point[1] >= -90.0 && point[1] <= 90.0));
        let geometry = PlotGeometry::from_shapes(&shapes, SceneMode::Globe, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());
        assert!(geometry
            .fill
            .iter()
            .all(|vertex| vertex.position.iter().all(|value| value.is_finite())));
    }

    #[test]
    fn should_manage_a_bounded_parent_tree() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let root = document.add_point(layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        let grandchild = document.add_point(layer, 2.0, 2.0, 4.0);

        document.set_parent(child, Some(root)).unwrap();
        document.set_parent(grandchild, Some(child)).unwrap();
        assert_eq!(document.parent(child), Some(root));
        assert_eq!(document.children(root), &[child]);
        assert_eq!(document.descendants(root), vec![child, grandchild]);
        assert_eq!(document.roots(), vec![root]);

        assert_eq!(
            document.set_parent(root, Some(grandchild)),
            Err(HierarchyError::Cycle)
        );
        assert_eq!(
            document.set_parent(root, Some(root)),
            Err(HierarchyError::SelfParent)
        );
        assert_eq!(
            document.set_parent(child, Some(ElementId(999))),
            Err(HierarchyError::NotFound)
        );

        document.set_parent(grandchild, None).unwrap();
        assert_eq!(document.parent(grandchild), None);
        assert_eq!(document.children(child), &[] as &[ElementId]);
    }

    #[test]
    fn should_enforce_the_hierarchy_depth_limit() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let mut parent = document.add_point(layer, 0.0, 0.0, 4.0);
        for index in 1..=MAX_HIERARCHY_DEPTH {
            let child = document.add_point(layer, index as f64, 0.0, 4.0);
            document.set_parent(child, Some(parent)).unwrap();
            parent = child;
        }
        let too_deep = document.add_point(layer, 10.0, 0.0, 4.0);
        assert_eq!(
            document.set_parent(too_deep, Some(parent)),
            Err(HierarchyError::TooDeep)
        );
    }

    #[test]
    fn should_cascade_visibility_and_enabled_from_ancestors() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let parent = document.add_area(layer, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
        let child = document.add_point(layer, 0.5, 0.5, 4.0);
        document.set_parent(child, Some(parent)).unwrap();

        assert!(document.is_effectively_visible(child));
        document.set_element_visible(parent, false);
        assert!(!document.is_effectively_visible(child));
        assert!(!document.draw_list().contains(&child));
        document.set_element_visible(parent, true);
        assert!(document.is_effectively_visible(child));

        document.set_element_enabled(parent, false);
        assert!(!document.is_effectively_visible(child));
        assert!(!document.is_effectively_enabled(child));
        document.set_element_enabled(parent, true);
        assert!(document.is_effectively_enabled(child));
    }

    #[test]
    fn should_cascade_parent_layer_visibility_to_other_layers() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let parent_layer = document.layers().default_layer();
        let child_layer = document.layers_mut().add_layer("child", 10);
        let parent = document.add_point(parent_layer, 0.0, 0.0, 4.0);
        let child = document.add_point(child_layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();
        assert!(document.is_effectively_visible(child));
        document.layers_mut().set_layer_visible(parent_layer, false);
        document.touch();
        assert!(!document.is_effectively_visible(child));
    }

    #[test]
    fn should_cascade_remove_descendants_and_preserve_parent_on_upsert() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let parent = document.upsert_point("parent", layer, 0.0, 0.0, 4.0);
        let child = document.add_point(layer, 1.0, 1.0, 4.0);
        document.set_parent(child, Some(parent)).unwrap();

        let updated = document.upsert_point("parent", layer, 2.0, 2.0, 6.0);
        assert_eq!(parent, updated);
        assert_eq!(document.parent(child), Some(parent));

        assert!(document.remove_element(parent));
        assert!(document.element(parent).is_none());
        assert!(document.element(child).is_none());
        assert!(document.children(parent).is_empty());
    }

    #[test]
    fn should_upsert_without_allocating_again() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let first = document.upsert_point("target-1", layer, 116.4, 39.9, 8.0);
        let second = document.upsert_point("target-1", layer, 117.0, 40.0, 10.0);
        assert_eq!(first, second);
        assert_eq!(document.elements().len(), 1);
        assert_eq!(
            document.element_by_business(&BusinessId::from("target-1")),
            Some(first)
        );
        let element = document.element(first).unwrap();
        match element {
            PlotElement::Point(point) => {
                assert_eq!(point.lon, 117.0);
                assert_eq!(point.lat, 40.0);
                assert_eq!(point.size_px, 10.0);
            }
            other => panic!("expected a point, got {other:?}"),
        }
    }

    #[test]
    fn should_replace_element_kind_but_keep_element_id() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.upsert_point("track-1", layer, 0.0, 0.0, 4.0);
        let same = document.upsert_line(
            "track-1",
            layer,
            vec![[0.0, 0.0], [1.0, 1.0]],
        );
        assert_eq!(id, same);
        assert!(matches!(
            document.element(id),
            Some(PlotElement::Line(_))
        ));
    }

    #[test]
    fn should_remove_by_business_and_clear_layers() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.upsert_point("a", layer, 1.0, 2.0, 3.0);
        assert!(document.remove_by_business(&BusinessId::from("a")));
        assert!(document.element(id).is_none());
        assert!(document
            .element_by_business(&BusinessId::from("a"))
            .is_none());

        let other = document.upsert_point("b", layer, 3.0, 4.0, 5.0);
        assert_eq!(document.clear_layer(layer), 1);
        assert!(document.element(other).is_none());
    }

    #[test]
    fn should_add_and_upsert_a_sector() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        let id = document.add_sector(layer, 116.0, 39.0, 120_000.0, 0.0, 360.0);
        let element = document.element(id).unwrap();
        assert_eq!(element.kind(), ElementKind::Sector);
        match element {
            PlotElement::Sector(sector) => {
                assert!(sector.is_full_circle());
                assert!(sector.ring().len() > 16);
                let bounds = sector.bounds().unwrap();
                assert!(bounds[0] < 116.0 && bounds[2] > 116.0);
            }
            other => panic!("expected a sector, got {other:?}"),
        }

        let same = document.upsert_sector("sector-1", layer, 117.0, 40.0, 50_000.0, 30.0, 120.0);
        let again = document.upsert_sector("sector-1", layer, 118.0, 41.0, 60_000.0, 10.0, 80.0);
        assert_eq!(same, again);
        match document.element(same).unwrap() {
            PlotElement::Sector(sector) => {
                assert_eq!(sector.lon, 118.0);
                assert_eq!(sector.radius_m, 60_000.0);
                assert!(!sector.is_full_circle());
            }
            other => panic!("expected a sector, got {other:?}"),
        }
    }

    #[test]
    fn should_put_blend_mode_on_draw_group() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        assert!(document.layers_mut().set_layer_blend_mode(layer, BlendMode::Additive));
        document.add_point(layer, 116.0, 39.0, 4.0);
        let geometry =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(geometry
            .groups
            .iter()
            .any(|group| group.blend == BlendMode::Additive));
    }

    #[test]
    fn should_set_layer_opacity_and_mark_dirty() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        assert!(document.set_layer_opacity(layer, 0.25));
        assert_eq!(document.layers().layer(layer).unwrap().opacity, 0.25);
        assert!(!document.set_layer_opacity(LayerId(99), 0.5));
    }

    #[test]
    fn should_clear_the_whole_document() {
        let mut document = PlotDocument::new(DemoShapes::empty());
        let layer = document.layers().default_layer();
        document.upsert_point("a", layer, 1.0, 2.0, 3.0);
        document.clear_document();
        assert!(document.elements().is_empty());
        assert!(document.element_by_business(&BusinessId::from("a")).is_none());
    }
    use crate::math::geo::EARTH_RADIUS;

    #[test]
    fn demo_shapes_match_the_spec() {
        let shapes = DemoShapes::demo();
        assert_eq!(shapes.points.len(), DEMO_POINT_COUNT);
        assert_eq!(shapes.polylines.len(), 1);
        assert!(shapes.polylines[0].points.len() >= 8);
        assert_eq!(shapes.polylines[0].width_px, DEMO_LINE_WIDTH_PX);
        assert_eq!(shapes.polygons.len(), 1);
        assert!(shapes.polygons[0].ring.len() >= 3);
        assert!(shapes.polygons[0].fill[3] < 1.0, "fill must be translucent");

        let circle = shapes
            .sectors
            .iter()
            .find(|sector| sector.is_full_circle())
            .expect("demo circle");
        assert!((circle.radius_m - 200_000.0).abs() < 1.0);

        let sector = shapes
            .sectors
            .iter()
            .find(|sector| !sector.is_full_circle())
            .expect("demo sector");
        assert_eq!(sector.start_deg, 30.0);
        assert_eq!(sector.end_deg, 120.0);
    }

    #[test]
    fn point_markers_all_come_through() {
        for mode in [SceneMode::Plane, SceneMode::Globe] {
            let geometry = PlotGeometry::demo(mode, Ellipsoid::WGS84);
            assert_eq!(geometry.points.len(), DEMO_POINT_COUNT);
            assert!(geometry.points.iter().all(|point| point.center[3] >= 4.0));
            assert!(geometry.points.iter().all(|point| point.color[3] > 0.0));
        }
    }

    #[test]
    fn nearest_lon_chooses_the_short_way_across_the_seam() {
        assert_eq!(nearest_lon(10.0, 5.0), 10.0);
        assert_eq!(nearest_lon(-179.0, 179.0), 181.0);
        assert_eq!(nearest_lon(179.0, -179.0), -181.0);
        assert_eq!(nearest_lon(-170.0, 175.0), 190.0);
    }

    #[test]
    fn ring_center_lands_on_the_antimeridian() {
        let ring = [[179.0, 10.0], [-179.0, 10.6], [-178.0, 9.4]];
        let center = ring_center(&ring);
        // Circular mean of 179 / 181 / 182 normalises back onto the west side.
        assert!(
            (center[0] - -179.333_333_333).abs() < 1.0e-6,
            "centre lon {}",
            center[0]
        );
        assert!(
            (center[1] - 10.0).abs() < 1.0e-9,
            "centre lat {}",
            center[1]
        );
        // Unwrapped around that centre the ring spans two degrees, not 358.
        let span = nearest_lon(-179.0, center[0]) - nearest_lon(179.0, center[0]);
        assert!((span - 2.0).abs() < 1.0e-9, "ring spans {span}°");
    }

    #[test]
    fn polyline_across_the_antimeridian_takes_the_seam() {
        let shapes = DemoShapes {
            points: Vec::new(),
            polylines: vec![GeoPolyline {
                points: vec![[179.0, 10.0], [-179.0, 10.0]],
                width_px: 2.0,
                color: [1.0, 1.0, 1.0, 1.0],
            }],
            polygons: Vec::new(),
            sectors: Vec::new(),
        };
        let geometry = PlotGeometry::from_shapes(&shapes, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(geometry.lines.len(), 1, "one two-point segment");
        let line = &geometry.lines[0];
        let dx = (line.b[0] - line.a[0]).abs() as f64;
        let expected = 2.0_f64.to_radians() * EARTH_RADIUS;
        assert!(
            (dx - expected).abs() < 1_000.0,
            "segment spans {dx:.0} m, expected the 2° seam crossing ({expected:.0} m)"
        );
    }

    #[test]
    fn plane_bounds_cover_every_layer() {
        let shapes = DemoShapes {
            points: Vec::new(),
            polylines: vec![GeoPolyline {
                points: vec![[179.0, 10.0], [-179.0, 10.0]],
                width_px: 2.0,
                color: [1.0, 1.0, 1.0, 1.0],
            }],
            polygons: Vec::new(),
            sectors: Vec::new(),
        };
        let geometry = PlotGeometry::from_shapes(&shapes, SceneMode::Plane, Ellipsoid::WGS84);
        let bounds = geometry.x_bounds();
        assert!(bounds[0] < bounds[1], "bounds {bounds:?} should be a range");
        assert!(
            (bounds[1] - bounds[0]) < 4.0_f64.to_radians() * EARTH_RADIUS,
            "bounds {bounds:?} should stay near the seam"
        );
    }

    #[test]
    fn no_world_copy_is_drawn_when_the_view_leaves_the_plot() {
        // Regression: the offscreen path clamped the copy count to one, so a
        // stale uniform kept drawing the demo shapes at the screen edge after a
        // pan took the view away from them.
        let anchor = lonlat_to_plane(DEMO_CENTER_LON, DEMO_CENTER_LAT);
        let bounds = PlotGeometry::demo(SceneMode::Plane, Ellipsoid::WGS84).x_bounds();
        let mut camera = PlaneCamera::default();
        camera.height = 12_394_150.0;
        camera.center_lon = -70.6677;
        camera.center_lat = 20.0;
        camera.clamp_center();
        assert!(
            world_copies_in_view(anchor, bounds, &camera, 16.0 / 9.0).is_empty(),
            "the plot is on the far side of the world"
        );

        // The plot's own longitude still produces exactly one copy.
        camera.center_lon = 120.0;
        let offsets = world_copies_in_view(anchor, bounds, &camera, 16.0 / 9.0);
        assert_eq!(offsets.len(), 1);
        assert_eq!(offsets[0], 0.0);
    }

    #[test]
    fn plane_geometry_is_coplanar() {
        let geometry = PlotGeometry::demo(SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        assert!(!geometry.lines.is_empty());
        assert_eq!(geometry.fill.len() % 3, 0);
        assert!(geometry.fill.iter().all(|vertex| vertex.position[2] == 0.0));
        assert!(geometry.points.iter().all(|point| point.center[2] == 0.0));
        // The plane geometry is anchored at the demo centre, so nothing is more
        // than a few degrees away from the origin.
        let limit = EARTH_RADIUS * 0.25;
        assert!(
            geometry
                .points
                .iter()
                .all(|point| point.center[0].abs() < limit as f32
                    && point.center[1].abs() < limit as f32)
        );
    }

    #[test]
    fn globe_geometry_hugs_the_ellipsoid() {
        let ellipsoid = Ellipsoid::WGS84;
        let geometry = PlotGeometry::demo(SceneMode::Globe, ellipsoid);
        let radius = |position: [f32; 3]| {
            ((position[0] * position[0] + position[1] * position[1] + position[2] * position[2])
                as f64)
                .sqrt()
        };
        let low = ellipsoid.min_radius() - 1.0;
        let high = ellipsoid.max_radius() + LIFT_POINT_M + 1.0;
        for vertex in &geometry.fill {
            let r = radius(vertex.position);
            assert!(r > low && r < high, "fill radius {r}");
        }
        for line in &geometry.lines {
            for position in [line.a, line.b] {
                let r = radius([position[0], position[1], position[2]]);
                assert!(r > low && r < high, "line radius {r}");
            }
        }
        for point in &geometry.points {
            let r = radius([point.center[0], point.center[1], point.center[2]]);
            assert!(r > low && r < high, "point radius {r}");
        }
        // Nothing may collapse into the Earth's centre (a sign of a bad
        // projection or a degenerate local frame).
        assert!(
            geometry
                .fill
                .iter()
                .all(|vertex| radius(vertex.position) > 6.0e6)
        );
    }

    #[test]
    fn globe_metric_offsets_keep_their_radius() {
        let projector = Projector::new(SceneMode::Globe, Ellipsoid::WGS84);
        let center = [DEMO_CENTER_LON, DEMO_CENTER_LAT];
        let origin = projector.project(center[0], center[1], 0.0, 0.0, 0.0);
        let origin = [origin[0] as f64, origin[1] as f64, origin[2] as f64];
        let origin_unit = unit(origin);
        for angle in [0.0f64, 30.0, 75.0, 120.0, 200.0, 330.0] {
            let radians: f64 = angle.to_radians();
            let sample = projector.project(
                center[0],
                center[1],
                DEMO_CIRCLE_RADIUS_M * radians.cos(),
                DEMO_CIRCLE_RADIUS_M * radians.sin(),
                0.0,
            );
            let sample = [sample[0] as f64, sample[1] as f64, sample[2] as f64];
            let dot = origin_unit
                .iter()
                .zip(unit(sample).iter())
                .map(|(a, b)| a * b)
                .sum::<f64>()
                .clamp(-1.0, 1.0);
            let distance = dot.acos() * 6_371_000.0;
            let error = (distance - DEMO_CIRCLE_RADIUS_M).abs();
            assert!(
                error < 3_000.0,
                "angle {angle}: {distance} m ({error} m off)"
            );
        }
    }

    #[test]
    fn sector_arc_stays_inside_the_sweep() {
        // The 90 degree sector must not wrap around the circle.
        let ring = arc_offsets(250_000.0, 30.0, 120.0, 18);
        assert_eq!(ring.len(), 19);
        for [east, north] in ring {
            let angle = north.atan2(east).to_degrees();
            assert!((-60.0..=120.0).contains(&angle), "angle {angle}");
        }
        // A full circle omits the duplicate end point.
        let full = arc_offsets(200_000.0, 0.0, 360.0, CIRCLE_SEGMENTS);
        assert_eq!(full.len(), CIRCLE_SEGMENTS);
    }

    #[test]
    fn fills_are_tessellated_at_several_depths() {
        let sources = DemoShapes::demo();
        let geometry = PlotGeometry::from_shapes(&sources, SceneMode::Globe, Ellipsoid::WGS84);
        // Polygon fan + disc + sector; globe sectors use one geographic ring
        // fan, so this is lower than the plane path's radial tessellation.
        assert!(
            geometry.fill.len() / 3 > 150,
            "{} triangles",
            geometry.fill.len() / 3
        );
    }

    #[test]
    fn plane_depth_bias_respects_its_bounds() {
        let plane = PlaneCamera::default();
        let bias = plane_depth_bias(plane.height, plane.near);
        assert!(bias[0] >= PLANE_BIAS_MIN && bias[2] <= PLANE_BIAS_MAX + 2.0 * PLANE_BIAS_STEP);
        assert!(bias[0] < bias[1] && bias[1] < bias[2]);
        // At the closest zoom the bias must keep shrinking with the ground
        // distance it fakes, otherwise it would swallow the icon overlay. Past
        // ~10,000 km eye altitude the depth buffer cannot separate the plane
        // from the overlay at all (one f32 step there is hundreds of km of
        // ground distance), so the bound is only meaningful in the normal range.
        for height in [20_000.0, 500_000.0, 9_000_000.0] {
            let bias = plane_depth_bias(height, 500.0);
            let fake_metres = bias[0] as f64 * height * height / 500.0;
            assert!(fake_metres < 0.9 * demo_altitude(height as f32) as f64);
        }
    }

    /// Flattened ids of a document, the ordinal space CLI selection uses.
    fn ordinals(document: &PlotDocument) -> Vec<ShapeId> {
        (0..document.len())
            .map(|ordinal| document.id_by_ordinal(ordinal).expect("ordinal must exist"))
            .collect()
    }

    fn sector_of(document: &PlotDocument, id: ShapeId) -> GeoSector {
        match document.data(id).expect("shape data") {
            ShapeData::Sector(sector) => sector,
            other => panic!("expected a sector, got {:?}", other.kind()),
        }
    }

    fn point_of(document: &PlotDocument, id: ShapeId) -> GeoPoint {
        match document.data(id).expect("shape data") {
            ShapeData::Point(point) => point,
            other => panic!("expected a point, got {:?}", other.kind()),
        }
    }

    #[test]
    fn document_ids_are_unique_and_ordered_by_layer() {
        let document = PlotDocument::demo();
        assert_eq!(document.len(), DEMO_POINT_COUNT + 4);
        let ids = ordinals(&document);
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "ids must be unique");
        // Point, line, polygon, circle, sector: ordinals follow the layer order.
        assert_eq!(document.locate(ids[0]).unwrap().kind, ShapeKind::Point);
        assert_eq!(
            document.locate(ids[DEMO_POINT_COUNT]).unwrap(),
            ShapeRef::new(ShapeKind::Polyline, 0)
        );
        assert_eq!(
            document.locate(ids[DEMO_POINT_COUNT + 1]).unwrap(),
            ShapeRef::new(ShapeKind::Polygon, 0)
        );
        assert_eq!(
            document.locate(ids[DEMO_POINT_COUNT + 2]).unwrap(),
            ShapeRef::new(ShapeKind::Sector, 0)
        );
        assert_eq!(document.ordinal_of(ids[3]), Some(3));
        assert_eq!(document.id_by_ordinal(ids.len()), None);
        assert_eq!(document.counts(), [DEMO_POINT_COUNT, 1, 1, 2]);
    }

    #[test]
    fn deleting_a_shape_keeps_the_other_ids() {
        let mut document = PlotDocument::demo();
        let before = ordinals(&document);
        let victim = document.id_by_ordinal(3).expect("fourth point");
        document.select(Some(victim));
        assert_eq!(document.delete_selected(), Some(victim));
        assert_eq!(document.len(), before.len() - 1);
        assert!(document.data(victim).is_none());
        assert_eq!(document.selected(), None);
        let expected: Vec<ShapeId> = before.into_iter().filter(|id| *id != victim).collect();
        assert_eq!(ordinals(&document), expected);
    }

    #[test]
    fn delete_then_undo_restores_the_polygon() {
        let mut document = PlotDocument::demo();
        let polygon = document
            .id_by_ordinal(DEMO_POINT_COUNT + 1)
            .expect("the demo polygon");
        let original = document.shapes().polygons[0].clone();
        document.select(Some(polygon));
        assert!(document.delete_selected().is_some());
        assert!(document.shapes().polygons.is_empty());
        assert!(document.selected().is_none());
        assert_eq!(document.undo_depth(), 1);

        assert!(document.undo());
        assert_eq!(document.shapes().polygons.len(), 1);
        assert_eq!(document.shapes().polygons[0].ring, original.ring);
        assert_eq!(document.shapes().polygons[0].fill, original.fill);
        // Undo restores the document-wide state, including the selection.
        assert_eq!(document.selected(), Some(polygon));
        assert_eq!(document.ordinal_of(polygon), Some(DEMO_POINT_COUNT + 1));
        // The stack is empty again.
        assert!(!document.undo());
        assert_eq!(document.len(), DEMO_POINT_COUNT + 4);
    }

    #[test]
    fn drag_moves_the_sector_centre_and_is_one_undo_step() {
        let mut document = PlotDocument::demo();
        let id = document
            .id_by_ordinal(DEMO_POINT_COUNT + 3)
            .expect("the demo sector");
        let origin = sector_of(&document, id);
        document.select(Some(id));
        assert!(document.begin_drag(id, [origin.lon, origin.lat]));
        assert!(document.drag_to([0.5, -0.25]));
        // A second move replaces the delta instead of stacking it.
        assert!(document.drag_to([1.0, -0.5]));
        let moved = sector_of(&document, id);
        assert!((moved.lon - (origin.lon + 1.0)).abs() < 1.0e-12);
        assert!((moved.lat - (origin.lat - 0.5)).abs() < 1.0e-12);
        // The radius and the sweep are untouched: only the anchor moves.
        assert_eq!(moved.radius_m, origin.radius_m);
        assert_eq!(moved.start_deg, origin.start_deg);
        assert_eq!(document.end_drag(), Some(id));
        assert_eq!(document.undo_depth(), 1);
        assert_eq!(document.edits(), 1);

        assert!(document.undo());
        let restored = sector_of(&document, id);
        assert_eq!(restored.lon, origin.lon);
        assert_eq!(restored.lat, origin.lat);
    }

    #[test]
    fn a_click_without_movement_is_not_an_undo_step() {
        let mut document = PlotDocument::demo();
        let id = document.id_by_ordinal(0).expect("first point");
        document.select(Some(id));
        assert!(document.begin_drag(id, [0.0, 0.0]));
        assert_eq!(document.end_drag(), None);
        assert_eq!(document.undo_depth(), 0);
        assert_eq!(document.edits(), 0);
        assert!(!document.undo());
    }

    #[test]
    fn drag_moves_every_path_coordinate() {
        let mut document = PlotDocument::demo();
        let polyline = document.id_by_ordinal(DEMO_POINT_COUNT).expect("polyline");
        let polygon = document
            .id_by_ordinal(DEMO_POINT_COUNT + 1)
            .expect("polygon");
        let line_before = document.shapes().polylines[0].points.clone();
        let ring_before = document.shapes().polygons[0].ring.clone();
        assert!(document.translate_shape(polyline, [0.4, 0.6]));
        assert!(document.translate_shape(polygon, [-0.3, 0.2]));

        for (before, after) in line_before
            .iter()
            .zip(&document.shapes().polylines[0].points)
        {
            assert!((after[0] - (before[0] + 0.4)).abs() < 1.0e-12);
            assert!((after[1] - (before[1] + 0.6)).abs() < 1.0e-12);
        }
        for (before, after) in ring_before.iter().zip(&document.shapes().polygons[0].ring) {
            assert!((after[0] - (before[0] - 0.3)).abs() < 1.0e-12);
            assert!((after[1] - (before[1] + 0.2)).abs() < 1.0e-12);
        }
        // Both edits are on the undo stack, in order.
        assert_eq!(document.undo_depth(), 2);
        assert!(document.undo());
        assert_eq!(document.shapes().polygons[0].ring, ring_before);
    }

    #[test]
    fn dragged_shapes_stay_inside_the_valid_longitude_range() {
        let mut shapes = DemoShapes::empty();
        shapes.points.push(GeoPoint {
            lon: 179.0,
            lat: 10.0,
            size_px: 5.0,
            color: [1.0; 4],
        });
        let mut document = PlotDocument::new(shapes);
        let id = document.id_by_ordinal(0).expect("one point");
        assert!(document.translate_shape(id, [3.0, 0.0]));
        let moved = point_of(&document, id);
        assert!(
            (-180.0..180.0).contains(&moved.lon),
            "wrapped longitude {}",
            moved.lon
        );
        assert!((moved.lon + 178.0).abs() < 1.0e-12, "lon {}", moved.lon);
        assert!((moved.lat - 10.0).abs() < 1.0e-12);
    }

    #[test]
    fn selection_is_cleared_by_none_and_unknown_ids() {
        let mut document = PlotDocument::demo();
        assert_eq!(document.selected(), None);
        let id = document
            .id_by_ordinal(DEMO_POINT_COUNT + 1)
            .expect("polygon");
        assert!(document.select(Some(id)));
        assert_eq!(
            document.selected_ref(),
            Some(ShapeRef::new(ShapeKind::Polygon, 0))
        );
        // Selecting the same shape twice is not a change (no needless rebuild).
        assert!(!document.select(Some(id)));
        assert!(document.select(None));
        assert_eq!(document.selected(), None);
        // A stale/unknown id clears rather than pointing at another shape.
        assert!(!document.select(Some(ShapeId(9_999))));
        assert_eq!(document.selected(), None);
    }

    #[test]
    fn geometry_follows_the_document() {
        let mut document = PlotDocument::demo();
        let before = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(before.points.len(), DEMO_POINT_COUNT);

        let id = document.id_by_ordinal(0).expect("first point");
        assert!(document.translate_shape(id, [1.0, 0.0]));
        let after = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let dx = after.points[0].center[0] - before.points[0].center[0];
        let expected = (EARTH_RADIUS * 1.0f64.to_radians()) as f32;
        assert!((dx - expected).abs() < 1.0, "dx {dx} expected {expected}");
        assert_eq!(after.points[0].center[1], before.points[0].center[1]);

        // A deletion shrinks the batch and a selected shape changes the colours.
        document.select(Some(id));
        let highlighted =
            PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(highlighted.points.len(), DEMO_POINT_COUNT + 1);
        document.delete_selected();
        let deleted = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(deleted.points.len(), DEMO_POINT_COUNT - 1);
    }

    fn unit(v: [f64; 3]) -> [f64; 3] {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / length, v[1] / length, v[2] / length]
    }
}

/// Layers, groups, element flags and box selection.
#[cfg(test)]
mod element_tests {
    use super::*;

    fn document() -> PlotDocument {
        PlotDocument::new(DemoShapes::empty())
    }

    /// Linear lon/lat -> pixel mapping so picking can be tested without a GPU.
    fn to_pixel(lonlat: [f64; 2]) -> Option<[f32; 2]> {
        Some([
            (lonlat[0] as f32) * 10.0 + 400.0,
            400.0 - (lonlat[1] as f32) * 10.0,
        ])
    }

    #[test]
    fn pick_element_hits_points_lines_and_areas() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let point = document.add_point(layer, 10.0, 10.0, 30.0);
        document.element_mut(point).unwrap().set_style(CommonStyle {
            stroke: [1.0; 4],
            ..CommonStyle::default()
        });
        let line = document.add_line(layer, vec![[20.0, 0.0], [30.0, 0.0]]);
        let area = document.add_area(
            layer,
            vec![[0.0, -10.0], [5.0, -10.0], [5.0, -5.0], [0.0, -5.0]],
        );
        // Point centre.
        assert_eq!(document.pick_element([500.0, 300.0], to_pixel), Some(point));
        // A few pixels off the line's middle segment.
        assert_eq!(document.pick_element([650.0, 402.0], to_pixel), Some(line));
        // Inside the area ring.
        assert_eq!(document.pick_element([420.0, 480.0], to_pixel), Some(area));
        // Empty ocean.
        assert_eq!(document.pick_element([100.0, 100.0], to_pixel), None);
    }

    #[test]
    fn box_select_collects_elements_by_bounds() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let inside = document.add_point(layer, 2.0, 2.0, 12.0);
        let outside = document.add_point(layer, 40.0, 40.0, 12.0);
        let selected = document.box_select([0.0, 0.0, 10.0, 10.0]);
        assert_eq!(selected, vec![inside]);
        assert!(!selected.contains(&outside));
        // A hidden element is not drawn but still reported by the bounds query.
        document.set_element_visible(outside, false);
        assert!(
            document
                .box_select([30.0, 30.0, 50.0, 50.0])
                .contains(&outside)
        );
    }

    #[test]
    fn ten_thousand_points_tessellate_quickly() {
        let mut document = document();
        let layer = document.layers().default_layer();
        for index in 0..10_000 {
            let lon = -179.0 + (index % 360) as f64;
            let lat = -80.0 + (index / 360) as f64 * 6.0;
            document.add_point(layer, lon, lat, 8.0);
        }
        let started = std::time::Instant::now();
        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(geometry.points.len(), 10_000);
        assert!(elapsed < 250.0, "10k points tessellated in {elapsed:.1} ms");
    }

    #[test]
    fn layer_order_controls_the_draw_list() {
        let mut document = document();
        let top = document.layers_mut().add_layer("top", 20);
        let bottom = document.layers_mut().add_layer("bottom", -5);
        let middle = document.layers().default_layer();

        let low = document.add_area(bottom, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
        let mid = document.add_line(middle, vec![[0.0, 0.0], [1.0, 1.0]]);
        let high = document.add_point(top, 0.5, 0.5, 6.0);

        assert_eq!(document.draw_list(), vec![low, mid, high]);
    }

    #[test]
    fn any_hidden_or_disabled_membership_hides_the_element() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let alpha = document.layers_mut().add_group("alpha");
        let bravo = document.layers_mut().add_group("bravo");

        let element = document.add_point(layer, 10.0, 10.0, 8.0);
        document.set_element_groups(element, vec![alpha, bravo]);
        assert_eq!(document.draw_list(), vec![element]);

        document.layers_mut().set_group_visible(bravo, false);
        assert!(document.draw_list().is_empty(), "any hidden group hides it");

        document.layers_mut().set_group_visible(bravo, true);
        document.layers_mut().set_group_enabled(alpha, false);
        assert!(
            document.draw_list().is_empty(),
            "any disabled group hides it"
        );

        document.layers_mut().set_group_enabled(alpha, true);
        document.set_element_enabled(element, false);
        assert!(document.draw_list().is_empty(), "a disabled element hides");

        document.set_element_enabled(element, true);
        document.layers_mut().set_layer_visible(layer, false);
        assert!(document.draw_list().is_empty(), "a hidden layer hides it");
    }

    #[test]
    fn element_ids_are_unique_and_translation_moves_bounds() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let a = document.add_point(layer, 10.0, 10.0, 5.0);
        let b = document.add_point(layer, 10.0, 10.0, 5.0);
        assert_ne!(a, b);

        assert_eq!(
            document.element(a).unwrap().bounds(),
            Some([10.0, 10.0, 10.0, 10.0])
        );
        assert!(document.translate_element(a, 2.0, 3.0));
        assert_eq!(
            document.element(a).unwrap().bounds(),
            Some([12.0, 13.0, 12.0, 13.0])
        );
    }

    #[test]
    fn box_select_intersects_bounds() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let inside = document.add_area(
            layer,
            vec![[10.0, 10.0], [12.0, 10.0], [12.0, 12.0], [10.0, 12.0]],
        );
        let straddling = document.add_line(layer, vec![[11.0, 11.0], [20.0, 11.0]]);
        let outside = document.add_point(layer, 40.0, 40.0, 4.0);

        let mut hits = document.box_select([9.0, 9.0, 13.0, 13.0]);
        hits.sort();
        assert_eq!(hits, vec![inside, straddling]);
        assert!(!hits.contains(&outside));
    }

    #[test]
    fn layer_demo_registers_two_layers_one_group_and_labels() {
        let mut document = document();
        document.populate_layer_demo();

        assert!(document.layers().layers().len() >= 3);
        assert_eq!(document.layers().groups().len(), 1);
        assert!(
            document
                .elements()
                .iter()
                .any(|element| element.label().is_some())
        );
        assert!(
            document
                .elements()
                .iter()
                .any(|element| element.kind() == ElementKind::Label)
        );

        let drawn = document.draw_list();
        assert_eq!(drawn.len(), document.elements().len());
    }

    #[test]
    fn imported_shapes_become_elements_with_sane_anchors() {
        let mut document = document();
        let shapes = DemoShapes::demo();
        document.import_shapes(&shapes);
        assert_eq!(document.elements().len(), 204);

        for element in document.elements() {
            let anchor = element
                .label_anchor()
                .expect("every demo shape has an anchor");
            assert!(
                (-180.0..=180.0).contains(&anchor[0]),
                "longitude out of range: {anchor:?}"
            );
            assert!(
                (-90.0..=90.0).contains(&anchor[1]),
                "latitude out of range: {anchor:?}"
            );
        }

        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert_eq!(geometry.points.len(), 200);
        let [min_x, max_x] = geometry.x_bounds();
        assert!(
            max_x - min_x < 2.0 * EARTH_CIRCUMFERENCE * 0.25,
            "imported geometry spans {min_x} .. {max_x}"
        );
    }

    #[test]
    fn dashed_lines_upload_their_pattern_and_phase() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let id = document.add_line(layer, vec![[110.0, 20.0], [120.0, 24.0], [126.0, 28.0]]);
        let line = document
            .element_mut(id)
            .and_then(|element| match element {
                PlotElement::Line(line) => Some(line),
                _ => None,
            })
            .expect("line element");
        line.set_dash(DashStyle::Dashed {
            dash_m: 9_000.0,
            gap_m: 6_000.0,
        });

        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.lines.is_empty());
        for segment in &geometry.lines {
            assert_eq!(segment.params[0], 1.0, "dash style code");
            assert_eq!(segment.params[1], 9_000.0, "dash length in metres");
            assert_eq!(segment.params[2], 6_000.0, "gap length in metres");
        }
        // The phase runs on across joins instead of restarting on every segment.
        let phases: Vec<f32> = geometry.lines.iter().map(|line| line.params[3]).collect();
        assert!(
            phases.windows(2).all(|pair| pair[1] > pair[0]),
            "phases must increase along the path: {phases:?}"
        );
    }

    #[test]
    fn area_hatch_patterns_reach_every_fill_vertex() {
        let mut document = document();
        let layer = document.layers().default_layer();
        let id = document.add_area(layer, vec![[112.0, 22.0], [120.0, 22.0], [120.0, 28.0]]);
        if let Some(PlotElement::Area(area)) = document.element_mut(id) {
            area.set_fill_style(FillStyle::CrossHatch {
                spacing_px: 12.0,
                thickness_px: 2.0,
                angle_deg: 30.0,
            });
            area.set_dash(DashStyle::Dotted {
                dash_m: 2_000.0,
                gap_m: 3_000.0,
            });
        }

        let geometry = PlotGeometry::from_document(&document, SceneMode::Plane, Ellipsoid::WGS84);
        assert!(!geometry.fill.is_empty());
        for vertex in &geometry.fill {
            assert_eq!(vertex.params[0], 2.0, "cross hatch code");
            assert_eq!(vertex.params[1], 12.0, "spacing in pixels");
            assert_eq!(vertex.params[2], 2.0, "line thickness in pixels");
        }
        // The outline inherits the dotted stroke, the fill does not.
        assert!(geometry.lines.iter().all(|line| line.params[0] == 2.0));
    }
}
