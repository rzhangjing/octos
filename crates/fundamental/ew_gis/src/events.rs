//! Events the host drains after input or an update.
//!
//! The viewer never calls into a host callback: it queues [`ViewerEvent`]s and
//! the host polls [`crate::viewer::Viewer::drain_events`] once per frame (or on
//! a timer). That keeps `ew_gis` independent of the UI toolkit and avoids
//! re-entrant calls from the render loop.

use crate::scene::plot::ElementId;
use crate::viewer::{PointerButton, ViewState};

/// One state change the host may care about.
#[derive(Clone, Debug)]
pub enum ViewerEvent {
    /// The element under the cursor changed.
    HoverChanged(Option<ElementId>),
    /// The selection changed. An empty vector means nothing is selected.
    SelectionChanged(Vec<ElementId>),
    /// A completed click, with the geographic position when it could be mapped.
    Clicked {
        id: Option<ElementId>,
        lonlat: Option<[f64; 2]>,
        button: PointerButton,
    },
    /// The camera moved because of input, `set_view`, or a finished flight.
    CameraChanged(ViewState),
    /// Tile pending/resident counts changed.
    TilesChanged { pending: usize, resident: usize },
    /// The MVT overlay version changed.
    MvtChanged { version: u64, settled: bool },
    /// A non-fatal error the host may want to surface.
    Error(String),
}
