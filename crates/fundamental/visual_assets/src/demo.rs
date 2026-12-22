//! The showcase page used by examples and the desktop Help test window.

use crate::components::{
    Chart, ChartVariant, Decoration, DecorationVariant, Empty, EmptyVariant, Frame, FrameVariant,
    Header, HeaderVariant, Loader, LoadingVariant, Section, SectionVariant, Title, TitleVariant,
};
use crate::render::{Page, escape_html};
use crate::screen::Screen;
use crate::theme::ThemeId;
use crate::titles::TitleLibrary;

const DEMO_CSS: &str = r#"
.demo-shell {
  max-width: 1560px;
  margin: 0 auto;
  padding: 20px;
}
.demo-title {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  margin: 0 0 16px;
  color: var(--dv-text);
}
.demo-title h1 {
  margin: 0;
  font-size: clamp(20px, 2.4vw, 32px);
  letter-spacing: .08em;
}
.demo-title p {
  margin: 0;
  color: var(--dv-muted);
  font-family: var(--dv-mono);
  font-size: 10px;
  letter-spacing: .12em;
}
.demo-gallery {
  display: grid;
  gap: 14px;
  margin-top: 26px;
}
.demo-row {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 250px), 1fr));
  gap: 12px;
  align-items: stretch;
}
.demo-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
  padding: 12px;
  border: 1px dashed color-mix(in srgb, var(--dv-primary) 22%, transparent);
  background: color-mix(in srgb, var(--dv-bg) 50%, transparent);
}
.demo-card__label {
  color: var(--dv-muted);
  font-family: var(--dv-mono);
  font-size: 9px;
  letter-spacing: .1em;
  text-transform: uppercase;
}
.demo-card__body {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 92px;
}
.demo-card__body > * {
  width: 100%;
}
.demo-card .dv-header {
  min-height: 72px;
  grid-template-columns: 1fr;
  padding: 12px 16px;
}
.demo-card .dv-header__wing {
  display: none;
}
.demo-card .dv-title__main {
  font-size: 18px;
  letter-spacing: .06em;
}
.demo-card .dv-title__wing {
  flex-basis: 24px;
}
"#;

/// Build the complete showcase HTML page.
pub fn demo_page() -> String {
    let theme = ThemeId::CampusJade;
    let screen = Screen::demo(theme);
    let mut body = String::new();
    body.push_str("<div class=\"demo-shell\">");
    body.push_str(&theme_switcher());
    body.push_str(
        "<div class=\"demo-title\"><h1>视觉素材组件库</h1><p>RUST · DATA-DRIVEN · HTML/SVG</p></div>",
    );
    body.push_str(&screen.render_body());
    body.push_str(&gallery());
    body.push_str("</div>");
    body.push_str(&theme_script());

    Page::new("Visual Assets Rust Demo")
        .theme(theme)
        .body(body)
        .extra_css(DEMO_CSS)
        .render()
}

fn theme_switcher() -> String {
    let mut html = String::from("<nav class=\"dv-theme-switcher\" aria-label=\"主题切换\">");
    for id in ThemeId::ALL {
        let theme = id.theme();
        html.push_str(&format!(
            "<button type=\"button\" data-theme=\"{}\" aria-pressed=\"{}\">{}</button>",
            id.css_class(),
            id == ThemeId::CampusJade,
            escape_html(theme.cn_name),
        ));
    }
    html.push_str("</nav>");
    html
}

fn theme_script() -> String {
    let mut script = String::from("<script>\n");
    script
        .push_str("document.querySelectorAll('.dv-theme-switcher button').forEach((button) => {\n");
    script.push_str("  button.addEventListener('click', () => {\n");
    script.push_str("    document.body.className = 'dv-page ' + button.dataset.theme;\n");
    script.push_str(
        "    document.querySelectorAll('.dv-theme-switcher button').forEach((item) => item.setAttribute('aria-pressed', String(item === button)));\n",
    );
    script.push_str("  });\n");
    script.push_str("});\n");
    script.push_str("</script>");
    script
}

fn gallery() -> String {
    let mut html = String::from("<section class=\"demo-gallery\">");
    html.push_str(
        &Section::new(SectionVariant::Tab)
            .title("顶栏")
            .subtitle("HEADERS")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for variant in HeaderVariant::ALL {
        let header = Header::new(variant)
            .title("指挥中心")
            .subtitle("CAMPUS COMMAND")
            .status("ONLINE")
            .render();
        html.push_str(&card(&format!("header · {}", variant.id()), &header));
    }
    html.push_str("</div>");

    html.push_str(
        &Section::new(SectionVariant::Rail)
            .title("加载与进度")
            .subtitle("LOADING")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for variant in LoadingVariant::ALL {
        let loader = Loader::new(variant).label("同步中").progress(76.0).render();
        html.push_str(&card(&format!("loader · {}", variant.id()), &loader));
    }
    html.push_str("</div>");

    html.push_str(
        &Section::new(SectionVariant::Rail)
            .title("空状态")
            .subtitle("EMPTY")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for variant in EmptyVariant::ALL {
        let empty = Empty::new(variant)
            .title(variant.label())
            .description(variant.description())
            .render();
        html.push_str(&card(&format!("empty · {}", variant.id()), &empty));
    }
    html.push_str("</div>");

    html.push_str(
        &Section::new(SectionVariant::Rail)
            .title("装饰与小标题")
            .subtitle("DECORATION")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for variant in [SectionVariant::Rail, SectionVariant::Tab] {
        html.push_str(&card(
            &format!("section · {}", variant.id()),
            &Section::new(variant)
                .title("分区标题")
                .subtitle("SECTION")
                .render(),
        ));
    }
    for variant in DecorationVariant::ALL {
        let decoration = Decoration::new(variant)
            .text("实时信号")
            .subtext("SIGNAL")
            .render();
        html.push_str(&card(
            &format!("decoration · {}", variant.id()),
            &decoration,
        ));
    }
    html.push_str("</div>");

    html.push_str(
        &Section::new(SectionVariant::Tab)
            .title("标题样式")
            .subtitle("TITLES")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for variant in TitleVariant::ALL {
        let title = Title::new(variant)
            .text("园区运营监测")
            .subtitle("CAMPUS OPERATIONS")
            .render();
        html.push_str(&card(&format!("title · {}", variant.id()), &title));
    }
    html.push_str("</div>");

    html.push_str(
        &Section::new(SectionVariant::Rail)
            .title("SVG 标题素材")
            .subtitle("TITLE ASSETS")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for asset in TitleLibrary::builtin().assets() {
        html.push_str(&card(&format!("asset · {}", asset.id), &asset.render()));
    }
    html.push_str("</div>");

    html.push_str(
        &Section::new(SectionVariant::Rail)
            .title("容器与图表")
            .subtitle("FRAMES & CHARTS")
            .render(),
    );
    html.push_str("<div class=\"demo-row\">");
    for variant in [
        ChartVariant::Area,
        ChartVariant::Bars,
        ChartVariant::Gauge,
        ChartVariant::KpiGrid,
        ChartVariant::Waveform,
    ] {
        let chart = Chart::new(variant).render();
        html.push_str(&card(&format!("chart · {}", variant.id()), &chart));
    }
    for variant in FrameVariant::ALL {
        let frame = Frame::new(variant)
            .title("容器预览")
            .subtitle(variant.id())
            .content(Chart::new(ChartVariant::Area).render())
            .render();
        html.push_str(&card(&format!("frame · {}", variant.id()), &frame));
    }
    html.push_str("</div>");
    html.push_str("</section>");
    html
}

fn card(label: &str, body: &str) -> String {
    format!(
        "<div class=\"demo-card\"><span class=\"demo-card__label\">{}</span><div class=\"demo-card__body\">{body}</div></div>",
        escape_html(label),
    )
}
