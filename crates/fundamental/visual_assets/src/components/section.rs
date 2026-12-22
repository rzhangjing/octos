use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Section-heading variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SectionVariant {
    /// Section title with a rail.
    Rail,
    /// Section title in a clipped tab.
    Tab,
}

impl SectionVariant {
    /// Every implemented section variant.
    pub const ALL: [Self; 2] = [Self::Rail, Self::Tab];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Rail => "section-rail",
            Self::Tab => "section-tab",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rail => "导轨小标题",
            Self::Tab => "折带小标题",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Rail => "带底边导轨的小标题",
            Self::Tab => "折带式分区标题",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::Rail => "dv-section--rail",
            Self::Tab => "dv-section--tab",
        }
    }
}

/// A section heading that sits above a group of panels.
#[derive(Clone, Debug)]
pub struct Section {
    /// Visual variant.
    pub variant: SectionVariant,
    /// Section title.
    pub title: String,
    /// Optional mirrored subtitle on the right.
    pub subtitle: String,
}

impl Section {
    /// Create an empty section heading.
    pub fn new(variant: SectionVariant) -> Self {
        Self {
            variant,
            title: String::new(),
            subtitle: String::new(),
        }
    }

    /// Set the section title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the section subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Render the section heading as an HTML fragment.
    pub fn render(&self) -> String {
        let title = escape_html(&self.title);
        let subtitle = escape_html(&self.subtitle);
        let subtitle_html = if subtitle.is_empty() {
            String::new()
        } else {
            format!("<span class=\"dv-section__subtitle\">{subtitle}</span>")
        };
        format!(
            "<div class=\"dv-section {}\" data-variant=\"{}\"><div class=\"dv-section__label\"><span class=\"dv-section__mark\" aria-hidden=\"true\"></span><h3 class=\"dv-section__title\">{title}</h3></div>{subtitle_html}</div>",
            self.variant.css_class(),
            self.variant.id(),
        )
    }
}
