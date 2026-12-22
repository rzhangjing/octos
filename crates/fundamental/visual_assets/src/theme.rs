use std::fmt;

use serde::{Deserialize, Serialize};

/// The seven built-in visual themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    /// Deep cyan operations theme.
    CyberCyan,
    /// Warm amber operations theme.
    AmberOps,
    /// Emerald energy-grid theme.
    EmeraldMatrix,
    /// Violet AI-compute theme.
    VioletNebula,
    /// Crimson security-alert theme.
    CrimsonAlert,
    /// Riverfront blue theme.
    HarborBlue,
    /// Smart-park jade theme.
    CampusJade,
}

impl ThemeId {
    /// Every built-in theme, in catalog order.
    pub const ALL: [Self; 7] = [
        Self::CyberCyan,
        Self::AmberOps,
        Self::EmeraldMatrix,
        Self::VioletNebula,
        Self::CrimsonAlert,
        Self::HarborBlue,
        Self::CampusJade,
    ];

    /// Stable kebab-case theme identifier used by the CSS and JSON catalog.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CyberCyan => "cyber-cyan",
            Self::AmberOps => "amber-ops",
            Self::EmeraldMatrix => "emerald-matrix",
            Self::VioletNebula => "violet-nebula",
            Self::CrimsonAlert => "crimson-alert",
            Self::HarborBlue => "harbor-blue",
            Self::CampusJade => "campus-jade",
        }
    }

    /// CSS class that applies this theme's variables.
    pub fn css_class(self) -> String {
        format!("dv-theme-{}", self.as_str())
    }

    /// Parse a stable theme identifier.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.as_str() == value)
    }

    /// Look up the theme definition.
    pub const fn theme(self) -> &'static Theme {
        let index = match self {
            Self::CyberCyan => 0,
            Self::AmberOps => 1,
            Self::EmeraldMatrix => 2,
            Self::VioletNebula => 3,
            Self::CrimsonAlert => 4,
            Self::HarborBlue => 5,
            Self::CampusJade => 6,
        };
        &THEMES[index]
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A complete built-in theme palette.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Theme {
    /// Stable theme identifier.
    pub id: ThemeId,
    /// English display name.
    pub name: &'static str,
    /// Chinese display name.
    pub cn_name: &'static str,
    /// Primary accent color.
    pub primary: &'static str,
    /// Secondary accent color.
    pub secondary: &'static str,
    /// Page background color.
    pub background: &'static str,
    /// Short description of the intended use.
    pub accent_desc: &'static str,
}

impl Theme {
    /// CSS declarations that define this theme's variables.
    pub fn css_variables(&self) -> String {
        format!(
            "--dv-primary: {}; --dv-secondary: {}; --dv-bg: {};",
            self.primary, self.secondary, self.background
        )
    }
}

/// The built-in palettes, aligned with the visual-assets theme catalog.
pub const THEMES: [Theme; 7] = [
    Theme {
        id: ThemeId::CyberCyan,
        name: "Deep Cyan Ops",
        cn_name: "深空极光",
        primary: "#00F0FF",
        secondary: "#3B82F6",
        background: "#061326",
        accent_desc: "经典航天测控与智慧城市高对比光学青蓝",
    },
    Theme {
        id: ThemeId::AmberOps,
        name: "Starship Amber",
        cn_name: "星舰琥珀",
        primary: "#F59E0B",
        secondary: "#F97316",
        background: "#171006",
        accent_desc: "工业能源与智能制造战术暖金视效",
    },
    Theme {
        id: ThemeId::EmeraldMatrix,
        name: "Quantum Emerald",
        cn_name: "量子翡翠",
        primary: "#10B981",
        secondary: "#06B6D4",
        background: "#041815",
        accent_desc: "新能源电网与生态环保遥测翡翠绿",
    },
    Theme {
        id: ThemeId::VioletNebula,
        name: "Nebula Pulse",
        cn_name: "脉冲紫晶",
        primary: "#A855F7",
        secondary: "#38BDF8",
        background: "#100A20",
        accent_desc: "AI 算力集群与量子计算全息紫蓝",
    },
    Theme {
        id: ThemeId::CrimsonAlert,
        name: "Tactical Crimson",
        cn_name: "战术赤红",
        primary: "#FB7185",
        secondary: "#F43F5E",
        background: "#1B090F",
        accent_desc: "网络安全态势与应急告警高危红",
    },
    Theme {
        id: ThemeId::HarborBlue,
        name: "Riverfront Blue",
        cn_name: "申城夜蓝",
        primary: "#6EC8E5",
        secondary: "#4689C3",
        background: "#030D1A",
        accent_desc: "江蓝、建筑高光与夜景底色",
    },
    Theme {
        id: ThemeId::CampusJade,
        name: "Campus Jade",
        cn_name: "园区青碧",
        primary: "#59E7B6",
        secondary: "#3794B4",
        background: "#04172D",
        accent_desc: "园区综合管理平台的青绿状态色与蓝色导轨",
    },
];

impl ThemeId {
    /// Look up a palette by stable identifier.
    pub fn from_id(value: &str) -> Option<&'static Theme> {
        Self::parse(value).map(Self::theme)
    }
}

/// CSS rules for every built-in theme class.
pub fn all_themes_css() -> String {
    let mut css = String::new();
    for theme in &THEMES {
        css.push_str(&format!(
            ".{} {{ {} }}\n",
            theme.id.css_class(),
            theme.css_variables()
        ));
    }
    css
}

/// Look up a built-in theme by identifier.
pub fn theme(id: ThemeId) -> &'static Theme {
    id.theme()
}
