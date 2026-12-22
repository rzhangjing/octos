use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Loading and progress indicator variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoadingVariant {
    /// Counter-rotating orbital rings.
    Orbital,
    /// Radar sweep.
    Radar,
    /// Rotating dot orbit.
    DotOrbit,
    /// Striped horizontal progress rail.
    StripeRail,
    /// Segmented/conic progress ring.
    SegmentRing,
}

impl LoadingVariant {
    /// Every implemented loader variant.
    pub const ALL: [Self; 5] = [
        Self::Orbital,
        Self::Radar,
        Self::DotOrbit,
        Self::StripeRail,
        Self::SegmentRing,
    ];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Orbital => "load-orbital",
            Self::Radar => "load-radar",
            Self::DotOrbit => "load-dot-orbit",
            Self::StripeRail => "load-stripe-rail",
            Self::SegmentRing => "load-segment-ring",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Orbital => "轨道加载",
            Self::Radar => "雷达扫描",
            Self::DotOrbit => "点阵轨道",
            Self::StripeRail => "斜纹进度条",
            Self::SegmentRing => "分段进度环",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Orbital => "双轨旋转加载动画",
            Self::Radar => "雷达扫描加载动画",
            Self::DotOrbit => "环绕点阵加载动画",
            Self::StripeRail => "横向斜纹进度条",
            Self::SegmentRing => "环形进度显示",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::Orbital => "dv-loader--orbital",
            Self::Radar => "dv-loader--radar",
            Self::DotOrbit => "dv-loader--dot-orbit",
            Self::StripeRail => "dv-loader--stripe-rail",
            Self::SegmentRing => "dv-loader--segment-ring",
        }
    }
}

/// A loading animation or progress indicator.
#[derive(Clone, Debug)]
pub struct Loader {
    /// Visual variant.
    pub variant: LoadingVariant,
    /// Optional label below the visual.
    pub label: String,
    /// Optional progress in the range 0..=100.
    pub progress: Option<f64>,
    /// Animation speed multiplier, clamped to 0.25..=4.0.
    pub speed: f32,
}

impl Loader {
    /// Create a loader with default settings.
    pub fn new(variant: LoadingVariant) -> Self {
        Self {
            variant,
            label: String::new(),
            progress: None,
            speed: 1.0,
        }
    }

    /// Set the label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Set a progress value.
    pub fn progress(mut self, progress: f64) -> Self {
        self.progress = Some(progress);
        self
    }

    /// Set the animation speed multiplier.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Render the loader as an HTML fragment.
    pub fn render(&self) -> String {
        let label = escape_html(&self.label);
        let label_for_aria = if label.is_empty() {
            "加载中".to_owned()
        } else {
            label.clone()
        };
        let progress = self.progress.map(|value| value.clamp(0.0, 100.0));
        let speed = self.speed.clamp(0.25, 4.0);
        let mut style = format!("--dv-speed: {speed:.2};");
        if let Some(progress) = progress {
            let _ = write!(style, " --dv-progress: {progress:.1}%;");
        } else {
            style.push_str(" --dv-progress: 0%;");
        }
        let meta = if label.is_empty() && progress.is_none() {
            String::new()
        } else {
            let label_html = if label.is_empty() {
                String::new()
            } else {
                format!("<span class=\"dv-loader__label\">{label}</span>")
            };
            let value_html = progress
                .map(|value| format!("<span class=\"dv-loader__value\">{value:.0}%</span>"))
                .unwrap_or_default();
            format!("<div class=\"dv-loader__meta\">{label_html}{value_html}</div>")
        };
        let visual_inner = match self.variant {
            LoadingVariant::StripeRail => "<span class=\"dv-loader__rail-fill\"></span>",
            _ => "",
        };
        format!(
            "<div class=\"dv-loader {}\" data-variant=\"{}\" style=\"{style}\" role=\"status\" aria-label=\"{label_for_aria}\"><span class=\"dv-loader__visual\" aria-hidden=\"true\">{visual_inner}</span>{meta}</div>",
            self.variant.css_class(),
            self.variant.id(),
        )
    }
}
