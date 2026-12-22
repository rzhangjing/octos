use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Chart/container frame variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FrameVariant {
    /// Chamfered tech panel.
    Chamfer,
    /// Four-corner bracket panel.
    Brackets,
    /// Radar-like optical grid panel.
    OpticGrid,
    /// Soft holographic card.
    HoloCard,
    /// Circuit-trace rail panel.
    Circuit,
    /// Notched mechanical panel.
    Notched,
}

impl FrameVariant {
    /// Every implemented frame variant.
    pub const ALL: [Self; 6] = [
        Self::Chamfer,
        Self::Brackets,
        Self::OpticGrid,
        Self::HoloCard,
        Self::Circuit,
        Self::Notched,
    ];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Chamfer => "frame-chamfer",
            Self::Brackets => "frame-brackets",
            Self::OpticGrid => "frame-optic-grid",
            Self::HoloCard => "frame-holo-card",
            Self::Circuit => "frame-circuit",
            Self::Notched => "frame-notched",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Chamfer => "切角容器",
            Self::Brackets => "角标容器",
            Self::OpticGrid => "光学准星容器",
            Self::HoloCard => "全息卡片容器",
            Self::Circuit => "电路导轨容器",
            Self::Notched => "凹槽容器",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Chamfer => "斜切角、内发光与扫描线的数据面板",
            Self::Brackets => "四角悬浮角标，适合高密度指标区",
            Self::OpticGrid => "网格准星与扫描线，适合雷达和地图",
            Self::HoloCard => "圆角卡片与柔光描边",
            Self::Circuit => "电路走线背景与导轨边框",
            Self::Notched => "多段凹槽切口的分区容器",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::Chamfer => "dv-frame--chamfer",
            Self::Brackets => "dv-frame--brackets",
            Self::OpticGrid => "dv-frame--optic-grid",
            Self::HoloCard => "dv-frame--holo-card",
            Self::Circuit => "dv-frame--circuit",
            Self::Notched => "dv-frame--notched",
        }
    }
}

/// A themed panel with an optional heading and arbitrary child HTML.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Visual variant.
    pub variant: FrameVariant,
    /// Heading text.
    pub title: String,
    /// Optional subtitle.
    pub subtitle: String,
    /// Optional status badge.
    pub badge: String,
    /// Trusted child HTML, usually a chart, loader or empty state.
    pub content: String,
    /// Whether to draw the scanning-line overlay.
    pub scanline: bool,
}

impl Frame {
    /// Create an empty frame.
    pub fn new(variant: FrameVariant) -> Self {
        Self {
            variant,
            title: String::new(),
            subtitle: String::new(),
            badge: String::new(),
            content: String::new(),
            scanline: matches!(variant, FrameVariant::OpticGrid | FrameVariant::HoloCard),
        }
    }

    /// Set the heading text.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Set the status badge.
    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = badge.into();
        self
    }

    /// Set trusted child HTML.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = content.into();
        self
    }

    /// Enable or disable the scanning-line overlay.
    pub fn scanline(mut self, enabled: bool) -> Self {
        self.scanline = enabled;
        self
    }

    /// Render the frame as an HTML fragment.
    pub fn render(&self) -> String {
        let title = escape_html(&self.title);
        let subtitle = escape_html(&self.subtitle);
        let badge = escape_html(&self.badge);
        let aria = if title.is_empty() {
            String::new()
        } else {
            format!(" aria-label=\"{title}\"")
        };

        let title_html = if title.is_empty() {
            String::new()
        } else {
            format!("<h2 class=\"dv-frame__title\">{title}</h2>")
        };
        let subtitle_html = if subtitle.is_empty() {
            String::new()
        } else {
            format!("<p class=\"dv-frame__subtitle\">{subtitle}</p>")
        };
        let heading_html = if title_html.is_empty() && subtitle_html.is_empty() {
            String::new()
        } else {
            format!(
                "<div class=\"dv-frame__heading\"><span class=\"dv-frame__mark\" aria-hidden=\"true\"></span><div class=\"dv-frame__titles\">{title_html}{subtitle_html}</div></div>"
            )
        };
        let badge_html = if badge.is_empty() {
            String::new()
        } else {
            format!("<span class=\"dv-frame__badge\">{badge}</span>")
        };
        let header_html = if heading_html.is_empty() && badge_html.is_empty() {
            String::new()
        } else {
            format!("<header class=\"dv-frame__header\">{heading_html}{badge_html}</header>")
        };
        let scan_html = if self.scanline {
            "<span class=\"dv-frame__scan\" aria-hidden=\"true\"></span>"
        } else {
            ""
        };

        format!(
            "<section class=\"dv-frame {}\" data-variant=\"{}\"{}>{scan_html}<span class=\"dv-frame__corners\" aria-hidden=\"true\"></span>{header_html}<div class=\"dv-frame__body\">{}</div></section>",
            self.variant.css_class(),
            self.variant.id(),
            aria,
            self.content
        )
    }
}
