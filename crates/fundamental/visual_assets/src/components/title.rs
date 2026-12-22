use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Text-title ornament variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TitleVariant {
    /// Bright aurora gradient with wing lines.
    Aurora,
    /// Warm gold-fold title.
    GoldFold,
    /// Neon rails around the title.
    NeonRail,
    /// Glass wing panel title.
    GlassWing,
}

impl TitleVariant {
    /// Every implemented title-style variant.
    pub const ALL: [Self; 4] = [
        Self::Aurora,
        Self::GoldFold,
        Self::NeonRail,
        Self::GlassWing,
    ];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Aurora => "title-aurora",
            Self::GoldFold => "title-gold-fold",
            Self::NeonRail => "title-neon-rail",
            Self::GlassWing => "title-glass-wing",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Aurora => "极光标题",
            Self::GoldFold => "折金标题",
            Self::NeonRail => "霓虹导轨标题",
            Self::GlassWing => "玻璃翼展标题",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Aurora => "极光渐变与对称翼线",
            Self::GoldFold => "暖金折带与标题光效",
            Self::NeonRail => "霓虹轨道包围的标题",
            Self::GlassWing => "玻璃切角翼展标题",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::Aurora => "dv-title--aurora",
            Self::GoldFold => "dv-title--gold-fold",
            Self::NeonRail => "dv-title--neon-rail",
            Self::GlassWing => "dv-title--glass-wing",
        }
    }
}

/// A decorative text title.
#[derive(Clone, Debug)]
pub struct Title {
    /// Visual variant.
    pub variant: TitleVariant,
    /// Main title text.
    pub text: String,
    /// Optional subtitle.
    pub subtitle: String,
}

impl Title {
    /// Create a title.
    pub fn new(variant: TitleVariant) -> Self {
        Self {
            variant,
            text: String::new(),
            subtitle: String::new(),
        }
    }

    /// Set the main title text.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Set the subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Render the title as an HTML fragment.
    pub fn render(&self) -> String {
        let text = escape_html(&self.text);
        let subtitle = escape_html(&self.subtitle);
        let subtitle_html = if subtitle.is_empty() {
            String::new()
        } else {
            format!("<span class=\"dv-title__subtitle\">{subtitle}</span>")
        };
        format!(
            "<div class=\"dv-title {}\" data-variant=\"{}\" role=\"heading\" aria-level=\"2\"><span class=\"dv-title__wing dv-title__wing--left\" aria-hidden=\"true\"></span><div class=\"dv-title__text\"><span class=\"dv-title__main\">{text}</span>{subtitle_html}</div><span class=\"dv-title__wing dv-title__wing--right\" aria-hidden=\"true\"></span></div>",
            self.variant.css_class(),
            self.variant.id(),
        )
    }
}
