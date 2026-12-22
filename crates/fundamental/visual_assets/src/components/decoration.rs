use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Decorative element variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecorationVariant {
    /// Radar-ring ornament.
    RadarRing,
    /// Animated equalizer bars.
    Equalizer,
    /// Pulsing divider line.
    PulseDivider,
    /// Hexagonal badge.
    HexBadge,
}

impl DecorationVariant {
    /// Every implemented decoration variant.
    pub const ALL: [Self; 4] = [
        Self::RadarRing,
        Self::Equalizer,
        Self::PulseDivider,
        Self::HexBadge,
    ];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::RadarRing => "decoration-radar-ring",
            Self::Equalizer => "decoration-equalizer",
            Self::PulseDivider => "decoration-pulse-divider",
            Self::HexBadge => "decoration-hex-badge",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::RadarRing => "雷达环",
            Self::Equalizer => "均衡器",
            Self::PulseDivider => "脉冲分割线",
            Self::HexBadge => "六角徽章",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::RadarRing => "雷达环与旋转指针装饰",
            Self::Equalizer => "动态频柱装饰",
            Self::PulseDivider => "带脉冲光点的分割线",
            Self::HexBadge => "六边形标记徽章",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::RadarRing => "dv-decoration--radar-ring",
            Self::Equalizer => "dv-decoration--equalizer",
            Self::PulseDivider => "dv-decoration--pulse-divider",
            Self::HexBadge => "dv-decoration--hex-badge",
        }
    }
}

/// A small decorative or HUD element.
#[derive(Clone, Debug)]
pub struct Decoration {
    /// Visual variant.
    pub variant: DecorationVariant,
    /// Optional main label.
    pub text: String,
    /// Optional secondary label.
    pub subtext: String,
}

impl Decoration {
    /// Create an empty decoration.
    pub fn new(variant: DecorationVariant) -> Self {
        Self {
            variant,
            text: String::new(),
            subtext: String::new(),
        }
    }

    /// Set the main label.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Set the secondary label.
    pub fn subtext(mut self, subtext: impl Into<String>) -> Self {
        self.subtext = subtext.into();
        self
    }

    /// Render the decoration as an HTML fragment.
    pub fn render(&self) -> String {
        let text = escape_html(&self.text);
        let subtext = escape_html(&self.subtext);
        let copy_html = if text.is_empty() && subtext.is_empty() {
            String::new()
        } else {
            let main = if text.is_empty() {
                String::new()
            } else {
                format!("<strong>{text}</strong>")
            };
            let sub = if subtext.is_empty() {
                String::new()
            } else {
                format!("<small>{subtext}</small>")
            };
            format!("<span class=\"dv-decoration__copy\">{main}{sub}</span>")
        };
        let visual = match self.variant {
            DecorationVariant::RadarRing => String::new(),
            DecorationVariant::Equalizer => {
                "<span class=\"dv-decoration__bars\" aria-hidden=\"true\"><i></i><i></i><i></i><i></i><i></i></span>".to_owned()
            }
            DecorationVariant::PulseDivider => String::new(),
            DecorationVariant::HexBadge => {
                if text.is_empty() {
                    "◆".to_owned()
                } else {
                    escape_html(&self.text.chars().take(2).collect::<String>())
                }
            }
        };
        let visual_html = if visual.is_empty() {
            "<span class=\"dv-decoration__visual\" aria-hidden=\"true\"></span>".to_owned()
        } else {
            format!("<span class=\"dv-decoration__visual\" aria-hidden=\"true\">{visual}</span>")
        };
        format!(
            "<div class=\"dv-decoration {}\" data-variant=\"{}\">{visual_html}{copy_html}</div>",
            self.variant.css_class(),
            self.variant.id(),
        )
    }
}
