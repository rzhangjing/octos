use crate::components::{Chart, ChartVariant, Frame, FrameVariant, Header, HeaderVariant};
use crate::render::Page;
use crate::theme::ThemeId;

/// One chart panel in a screen composition.
#[derive(Clone, Debug)]
pub struct ScreenModule {
    /// Panel heading.
    pub title: String,
    /// Optional panel subtitle.
    pub subtitle: String,
    /// Optional status badge.
    pub badge: String,
    /// Frame variant wrapping the chart.
    pub frame: FrameVariant,
    /// Chart rendered inside the frame.
    pub chart: Chart,
}

impl ScreenModule {
    /// Create a panel with a chart and no extra text.
    pub fn new(title: impl Into<String>, chart: Chart) -> Self {
        Self {
            title: title.into(),
            subtitle: String::new(),
            badge: String::new(),
            frame: FrameVariant::HoloCard,
            chart,
        }
    }

    /// Set the panel subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Set the panel badge.
    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = badge.into();
        self
    }

    /// Set the frame variant.
    pub fn frame(mut self, frame: FrameVariant) -> Self {
        self.frame = frame;
        self
    }

    /// Render the module as a frame containing its chart.
    pub fn render(&self) -> String {
        Frame::new(self.frame)
            .title(self.title.clone())
            .subtitle(self.subtitle.clone())
            .badge(self.badge.clone())
            .content(self.chart.render())
            .render()
    }
}

/// A composed dashboard screen.
#[derive(Clone, Debug)]
pub struct Screen {
    /// Initial theme.
    pub theme: ThemeId,
    /// Top header.
    pub header: Header,
    /// Chart panels.
    pub modules: Vec<ScreenModule>,
}

impl Screen {
    /// Create an empty screen with a default command header.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            theme: ThemeId::CampusJade,
            header: Header::new(HeaderVariant::Command)
                .title(title)
                .subtitle("REAL-TIME OPERATIONS")
                .status("SYSTEM NOMINAL"),
            modules: Vec::new(),
        }
    }

    /// Select the initial theme.
    pub fn theme(mut self, theme: ThemeId) -> Self {
        self.theme = theme;
        self
    }

    /// Replace the header.
    pub fn header(mut self, header: Header) -> Self {
        self.header = header;
        self
    }

    /// Add a chart panel.
    pub fn module(mut self, module: ScreenModule) -> Self {
        self.modules.push(module);
        self
    }

    /// Render only the screen body, without the HTML document wrapper.
    pub fn render_body(&self) -> String {
        let mut modules = String::new();
        for module in &self.modules {
            modules.push_str(&module.render());
        }
        let grid = format!("<div class=\"dv-screen__grid\">{modules}</div>");
        format!(
            "<main class=\"dv-screen\">{}{grid}</main>",
            self.header.render(),
        )
    }

    /// Render a complete HTML page for this screen.
    pub fn render_page(&self) -> String {
        let title = if self.header.title.is_empty() {
            "视觉素材库".to_owned()
        } else {
            self.header.title.clone()
        };
        Page::new(title)
            .theme(self.theme)
            .body(self.render_body())
            .render()
    }

    /// Build a representative six-panel demo screen.
    pub fn demo(theme: ThemeId) -> Self {
        let header = Header::new(HeaderVariant::Command)
            .title("园区运营监测")
            .subtitle("CAMPUS OPERATIONS · DIGITAL TWIN")
            .left_text("SECTOR-07 · 12,840 NODES")
            .right_text("SYNC 8ms")
            .status("SYSTEM NOMINAL");
        let modules = vec![
            ScreenModule::new(
                "今日人流趋势",
                Chart::new(ChartVariant::Area)
                    .series([28.0, 42.0, 36.0, 58.0, 50.0, 72.0, 64.0, 83.0]),
            )
            .subtitle("URBAN TRAFFIC & FLOW")
            .badge("LIVE")
            .frame(FrameVariant::Chamfer),
            ScreenModule::new(
                "分区设备接入",
                Chart::new(ChartVariant::Bars).series([42.0, 68.0, 55.0, 80.0, 62.0, 74.0]),
            )
            .subtitle("REGIONAL IOT COVERAGE")
            .badge("6 ZONES")
            .frame(FrameVariant::Brackets),
            ScreenModule::new(
                "核心承载率",
                Chart::new(ChartVariant::Gauge).value(76.4).unit("%"),
            )
            .subtitle("CORE CAPACITY GAUGE")
            .badge("OPTIMAL")
            .frame(FrameVariant::OpticGrid),
            ScreenModule::new("网关实时吞吐", Chart::new(ChartVariant::Waveform))
                .subtitle("EDGE GATEWAY THROUGHPUT")
                .badge("42.8 Gbps")
                .frame(FrameVariant::HoloCard),
            ScreenModule::new("治理指标", Chart::new(ChartVariant::KpiGrid))
                .subtitle("GOVERNANCE KPI MATRIX")
                .badge("REALTIME")
                .frame(FrameVariant::Circuit),
            ScreenModule::new(
                "能耗趋势",
                Chart::new(ChartVariant::Area)
                    .series([33.0, 47.0, 44.0, 60.0, 52.0, 69.0, 61.0, 74.0]),
            )
            .subtitle("ENERGY CONSUMPTION")
            .badge("LIVE")
            .frame(FrameVariant::Notched),
        ];
        Self {
            theme,
            header,
            modules,
        }
    }
}
