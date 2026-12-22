use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Header-frame variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HeaderVariant {
    /// Symmetric angled command header.
    Command,
    /// Rounded orbital header.
    Orbital,
    /// Slanted prism header.
    Prism,
    /// Lightweight minimal rail header.
    MinimalRail,
}

impl HeaderVariant {
    /// Every implemented header variant.
    pub const ALL: [Self; 4] = [Self::Command, Self::Orbital, Self::Prism, Self::MinimalRail];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Command => "header-command",
            Self::Orbital => "header-orbital",
            Self::Prism => "header-prism",
            Self::MinimalRail => "header-minimal-rail",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Command => "指挥顶栏",
            Self::Orbital => "轨道顶栏",
            Self::Prism => "棱镜顶栏",
            Self::MinimalRail => "极简轨道顶栏",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Command => "对称双翼的指挥中心头部栏",
            Self::Orbital => "弧形轨道装饰的全息顶栏",
            Self::Prism => "棱镜切角与三舱结构的顶栏",
            Self::MinimalRail => "轻量细线顶栏",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::Command => "dv-header--command",
            Self::Orbital => "dv-header--orbital",
            Self::Prism => "dv-header--prism",
            Self::MinimalRail => "dv-header--minimal-rail",
        }
    }
}

/// A top-level dashboard header.
#[derive(Clone, Debug)]
pub struct Header {
    /// Visual variant.
    pub variant: HeaderVariant,
    /// Main title.
    pub title: String,
    /// Subtitle or English kicker.
    pub subtitle: String,
    /// Left-side telemetry text.
    pub left_text: String,
    /// Right-side telemetry text.
    pub right_text: String,
    /// Optional system status pill.
    pub status: String,
}

impl Header {
    /// Create a header with no text.
    pub fn new(variant: HeaderVariant) -> Self {
        Self {
            variant,
            title: String::new(),
            subtitle: String::new(),
            left_text: String::new(),
            right_text: String::new(),
            status: String::new(),
        }
    }

    /// Set the main title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Set the left-side text.
    pub fn left_text(mut self, left_text: impl Into<String>) -> Self {
        self.left_text = left_text.into();
        self
    }

    /// Set the right-side text.
    pub fn right_text(mut self, right_text: impl Into<String>) -> Self {
        self.right_text = right_text.into();
        self
    }

    /// Set the status pill text.
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = status.into();
        self
    }

    /// Render the header as an HTML fragment.
    pub fn render(&self) -> String {
        let title = escape_html(&self.title);
        let subtitle = escape_html(&self.subtitle);
        let left = escape_html(&self.left_text);
        let right = escape_html(&self.right_text);
        let status = escape_html(&self.status);

        let title_html = if title.is_empty() {
            String::new()
        } else {
            format!("<h1 class=\"dv-header__title\">{title}</h1>")
        };
        let subtitle_html = if subtitle.is_empty() {
            String::new()
        } else {
            format!("<p class=\"dv-header__subtitle\">{subtitle}</p>")
        };
        let status_html = if status.is_empty() {
            String::new()
        } else {
            format!("<span class=\"dv-header__status\">{status}</span>")
        };

        format!(
            "<header class=\"dv-header {}\" data-variant=\"{}\"><div class=\"dv-header__wing dv-header__wing--left\">{left}</div><div class=\"dv-header__center\">{title_html}{subtitle_html}</div><div class=\"dv-header__wing dv-header__wing--right\">{status_html}<span class=\"dv-header__meta\">{right}</span></div></header>",
            self.variant.css_class(),
            self.variant.id(),
        )
    }
}
