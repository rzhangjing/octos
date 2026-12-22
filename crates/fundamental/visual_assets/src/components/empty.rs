use serde::{Deserialize, Serialize};

use crate::render::escape_html;

/// Empty-state illustration variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EmptyVariant {
    /// Query succeeded but returned no records.
    NoData,
    /// Device or link is offline.
    SignalLost,
    /// Waiting for a data source to connect.
    AwaitingData,
    /// Filters matched nothing.
    FilteredOut,
}

impl EmptyVariant {
    /// Every implemented empty-state variant.
    pub const ALL: [Self; 4] = [
        Self::NoData,
        Self::SignalLost,
        Self::AwaitingData,
        Self::FilteredOut,
    ];

    /// Stable catalog identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::NoData => "empty-no-data",
            Self::SignalLost => "empty-signal-lost",
            Self::AwaitingData => "empty-awaiting-data",
            Self::FilteredOut => "empty-filtered-out",
        }
    }

    /// Human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoData => "暂无数据",
            Self::SignalLost => "信号丢失",
            Self::AwaitingData => "等待接入",
            Self::FilteredOut => "筛选无结果",
        }
    }

    /// Catalog description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::NoData => "查询成功但结果为空",
            Self::SignalLost => "设备离线或连接中断",
            Self::AwaitingData => "等待数据源接入",
            Self::FilteredOut => "筛选条件没有匹配结果",
        }
    }

    const fn css_class(self) -> &'static str {
        match self {
            Self::NoData => "dv-empty--no-data",
            Self::SignalLost => "dv-empty--signal-lost",
            Self::AwaitingData => "dv-empty--awaiting-data",
            Self::FilteredOut => "dv-empty--filtered-out",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::NoData => {
                r#"<svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="25" stroke-dasharray="3 5"/><path d="M22 36h20"/><path d="M27 30h10"/><path class="dv-empty__solid" d="M32 14l2.3 5.7L40 22l-5.7 2.3L32 30l-2.3-5.7L24 22l5.7-2.3z"/></svg>"#
            }
            Self::SignalLost => {
                r#"<svg viewBox="0 0 64 64"><path d="M13 25c10.5-10 25.5-10 38 0"/><path d="M20 34c7-6.5 17-6.5 24 0"/><path d="M27 42c4-3.5 6-3.5 10 0"/><circle class="dv-empty__solid" cx="32" cy="49" r="2"/><path d="M13 50L51 16"/></svg>"#
            }
            Self::AwaitingData => {
                r#"<svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="25"/><path d="M32 18v15l9 6"/><path d="M50 14v8"/><path d="M46 18h8"/></svg>"#
            }
            Self::FilteredOut => {
                r#"<svg viewBox="0 0 64 64"><path d="M12 18h40L37 37v14l-10 5V37z"/><path d="M22 27h20"/><path d="M27 35h10"/></svg>"#
            }
        }
    }
}

/// A wordless or captioned empty-state block.
#[derive(Clone, Debug)]
pub struct Empty {
    /// Visual variant.
    pub variant: EmptyVariant,
    /// Optional heading.
    pub title: String,
    /// Optional explanation.
    pub description: String,
    /// Optional action label.
    pub action: String,
}

impl Empty {
    /// Create an empty-state block with only the illustration.
    pub fn new(variant: EmptyVariant) -> Self {
        Self {
            variant,
            title: String::new(),
            description: String::new(),
            action: String::new(),
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Set an action button label.
    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.action = action.into();
        self
    }

    /// Render the empty state as an HTML fragment.
    pub fn render(&self) -> String {
        let title = escape_html(&self.title);
        let description = escape_html(&self.description);
        let action = escape_html(&self.action);
        let title_html = if title.is_empty() {
            String::new()
        } else {
            format!("<h3 class=\"dv-empty__title\">{title}</h3>")
        };
        let description_html = if description.is_empty() {
            String::new()
        } else {
            format!("<p class=\"dv-empty__description\">{description}</p>")
        };
        let action_html = if action.is_empty() {
            String::new()
        } else {
            format!("<button class=\"dv-empty__action\" type=\"button\">{action}</button>")
        };
        format!(
            "<div class=\"dv-empty {}\" data-variant=\"{}\" role=\"status\"><div class=\"dv-empty__icon\" aria-hidden=\"true\">{}</div>{title_html}{description_html}{action_html}</div>",
            self.variant.css_class(),
            self.variant.id(),
            self.variant.icon(),
        )
    }
}
