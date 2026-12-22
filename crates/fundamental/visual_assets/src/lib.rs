//! A data-driven visual asset component library with HTML/SVG rendering.
//!
//! The crate is the renderer-neutral core of the visual-assets library:
//! component descriptors, themes, title assets, chart data models and a
//! server-side HTML/SVG renderer. It does not bind to a client UI framework;
//! the generated fragments can be served by a Rust web framework, embedded in
//! a WebView, or wrapped by a Dioxus/Leptos adapter later.
//!
//! The first slice implements representative variants of every 2D category:
//! frame, header, section, decoration, data chart, loader, empty state and
//! title. The six 3D scene identifiers are present in the catalog, while the
//! WebGL/WebGPU renderer is intentionally a later layer.

#![forbid(unsafe_code)]

pub mod catalog;
pub mod components;
pub mod demo;
pub mod render;
pub mod screen;
pub mod theme;
pub mod titles;

pub use catalog::{
    Catalog, ComponentCategory, ComponentMeta, SCENES, SceneMeta, TitleMeta, catalog, catalog_json,
};
pub use components::{
    Chart, ChartVariant, Decoration, DecorationVariant, Empty, EmptyVariant, Frame, FrameVariant,
    Header, HeaderVariant, Loader, LoadingVariant, Metric, Section, SectionVariant, Title,
    TitleVariant,
};
pub use demo::demo_page;
pub use render::{BASE_CSS, Page, escape_html};
pub use screen::{Screen, ScreenModule};
pub use theme::{THEMES, Theme, ThemeId, all_themes_css, theme};
pub use titles::{TitleAsset, TitleLibrary};
