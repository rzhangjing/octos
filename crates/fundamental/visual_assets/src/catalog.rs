use serde::{Deserialize, Serialize};

use crate::components::{
    ChartVariant, DecorationVariant, EmptyVariant, FrameVariant, HeaderVariant, LoadingVariant,
    SectionVariant, TitleVariant,
};
use crate::theme::{THEMES, Theme, ThemeId};
use crate::titles::TitleLibrary;

/// Component category used by the asset catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentCategory {
    /// Data charts and KPI matrices.
    DataChart,
    /// Chart/container frames.
    ChartFrame,
    /// Large top headers.
    HeaderFrame,
    /// Section headings.
    Section,
    /// Decorative HUD ornaments.
    Decoration,
    /// Loaders and progress indicators.
    Loading,
    /// Empty-state illustrations.
    Empty,
    /// Decorative text titles.
    Title,
}

/// Metadata for one implemented component variant.
#[derive(Clone, Debug, Serialize)]
pub struct ComponentMeta {
    /// Stable component identifier.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Component category.
    pub category: ComponentCategory,
    /// Short description.
    pub description: &'static str,
}

/// Metadata for one title asset.
#[derive(Clone, Debug, Serialize)]
pub struct TitleMeta {
    /// Asset identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Asset category.
    pub category: String,
}

/// Metadata for a 3D scene that is planned or supplied by an asset pack.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct SceneMeta {
    /// Stable scene identifier.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Short description.
    pub description: &'static str,
}

/// The built-in scene catalog.
pub const SCENES: [SceneMeta; 6] = [
    SceneMeta {
        id: "smart-city",
        name: "智慧城市",
        description: "城市数字孪生与全域交通",
    },
    SceneMeta {
        id: "smart-park",
        name: "智慧园区",
        description: "园区运营、安防与楼宇态势",
    },
    SceneMeta {
        id: "smart-energy",
        name: "智慧能源",
        description: "新能源电网调度",
    },
    SceneMeta {
        id: "aerospace-ops",
        name: "航天测控",
        description: "卫星轨道与测控大厅",
    },
    SceneMeta {
        id: "ai-compute",
        name: "智算集群",
        description: "AI 算力与液冷调度",
    },
    SceneMeta {
        id: "cyber-sec",
        name: "网络安全",
        description: "全局威胁与 SOC 应急",
    },
];

/// A machine-readable inventory of the built-in visual assets.
#[derive(Clone, Debug, Serialize)]
pub struct Catalog {
    /// Crate version that produced the catalog.
    pub version: &'static str,
    /// Built-in theme palettes.
    pub themes: Vec<Theme>,
    /// Implemented component variants.
    pub components: Vec<ComponentMeta>,
    /// Built-in title assets.
    pub titles: Vec<TitleMeta>,
    /// Registered 3D scene identifiers.
    pub scenes: Vec<SceneMeta>,
}

impl Catalog {
    /// Serialize the catalog as pretty JSON.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }

    /// Look up a component by stable identifier.
    pub fn component(&self, id: &str) -> Option<&ComponentMeta> {
        self.components.iter().find(|component| component.id == id)
    }

    /// Look up a title asset by stable identifier.
    pub fn title(&self, id: &str) -> Option<&TitleMeta> {
        self.titles.iter().find(|title| title.id == id)
    }

    /// Look up a theme by identifier.
    pub fn theme(&self, id: ThemeId) -> &'static Theme {
        id.theme()
    }
}

/// Build the built-in asset catalog.
pub fn catalog() -> Catalog {
    let mut components = Vec::new();
    for variant in FrameVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::ChartFrame,
            description: variant.description(),
        });
    }
    for variant in ChartVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::DataChart,
            description: variant.description(),
        });
    }
    for variant in HeaderVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::HeaderFrame,
            description: variant.description(),
        });
    }
    for variant in SectionVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::Section,
            description: variant.description(),
        });
    }
    for variant in DecorationVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::Decoration,
            description: variant.description(),
        });
    }
    for variant in LoadingVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::Loading,
            description: variant.description(),
        });
    }
    for variant in EmptyVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::Empty,
            description: variant.description(),
        });
    }
    for variant in TitleVariant::ALL {
        components.push(ComponentMeta {
            id: variant.id(),
            name: variant.label(),
            category: ComponentCategory::Title,
            description: variant.description(),
        });
    }

    let titles = TitleLibrary::builtin()
        .assets()
        .iter()
        .map(|asset| TitleMeta {
            id: asset.id.clone(),
            name: asset.name.clone(),
            category: asset.category.clone(),
        })
        .collect();

    Catalog {
        version: env!("CARGO_PKG_VERSION"),
        themes: THEMES.to_vec(),
        components,
        titles,
        scenes: SCENES.to_vec(),
    }
}

/// Build and serialize the built-in asset catalog.
pub fn catalog_json() -> serde_json::Result<String> {
    catalog().to_json()
}
