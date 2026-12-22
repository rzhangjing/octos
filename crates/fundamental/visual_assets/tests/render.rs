use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use visual_assets::{
    Chart, ChartVariant, Decoration, DecorationVariant, Empty, EmptyVariant, Frame, FrameVariant,
    Header, HeaderVariant, Loader, LoadingVariant, Page, Screen, Section, SectionVariant, THEMES,
    ThemeId, Title, TitleLibrary, TitleVariant, all_themes_css, catalog, catalog_json,
};

#[test]
fn should_render_every_component_variant() {
    for variant in FrameVariant::ALL {
        let html = Frame::new(variant).title("T").render();
        assert!(html.contains(variant.id()));
        assert!(html.contains("dv-frame"));
    }
    for variant in ChartVariant::ALL {
        let html = Chart::new(variant).title("T").render();
        assert!(html.contains(variant.id()));
    }
    for variant in HeaderVariant::ALL {
        let html = Header::new(variant).title("T").render();
        assert!(html.contains(variant.id()));
    }
    for variant in SectionVariant::ALL {
        let html = Section::new(variant).title("T").render();
        assert!(html.contains(variant.id()));
    }
    for variant in DecorationVariant::ALL {
        let html = Decoration::new(variant).text("T").render();
        assert!(html.contains(variant.id()));
    }
    for variant in LoadingVariant::ALL {
        let html = Loader::new(variant).label("L").render();
        assert!(html.contains(variant.id()));
    }
    for variant in EmptyVariant::ALL {
        let html = Empty::new(variant).title("E").render();
        assert!(html.contains(variant.id()));
    }
    for variant in TitleVariant::ALL {
        let html = Title::new(variant).text("T").render();
        assert!(html.contains(variant.id()));
    }
}

#[test]
fn should_escape_user_text_in_html() {
    let html = Frame::new(FrameVariant::Chamfer)
        .title("<script>alert(\"x\")</script>")
        .subtitle("a & b")
        .badge("<b>badge</b>")
        .render();
    assert!(!html.contains("<script>"));
    assert!(!html.contains("<b>badge</b>"));
    assert!(html.contains("&lt;script&gt;"));
    assert!(html.contains("&quot;x&quot;"));
    assert!(html.contains("a &amp; b"));
    assert!(html.contains("&lt;b&gt;badge&lt;/b&gt;"));
}

#[test]
fn should_render_all_themes_and_theme_classes() {
    assert_eq!(THEMES.len(), 7);
    let css = all_themes_css();
    for id in ThemeId::ALL {
        assert!(css.contains(&format!(".{}", id.css_class())));
        assert_eq!(ThemeId::parse(id.as_str()), Some(id));
    }

    let page = Page::new("Theme <test>")
        .theme(ThemeId::VioletNebula)
        .body("<main id=\"x\"></main>")
        .render();
    assert!(page.contains("dv-page dv-theme-violet-nebula"));
    assert!(page.contains("Theme &lt;test&gt;"));
    assert!(page.contains("--dv-primary: #00F0FF"));
}

#[test]
fn should_emit_catalog_metadata() {
    let json = catalog_json().expect("catalog JSON");
    let value: Value = serde_json::from_str(&json).expect("parse catalog JSON");
    assert_eq!(value["themes"].as_array().unwrap().len(), 7);
    assert_eq!(value["components"].as_array().unwrap().len(), 34);
    assert_eq!(value["titles"].as_array().unwrap().len(), 4);
    assert_eq!(value["scenes"].as_array().unwrap().len(), 6);
    assert_eq!(value["components"][0]["category"], "chart-frame");
    assert_eq!(value["titles"][0]["id"], "sample-aurora-ribbon");
    assert_eq!(value["scenes"][0]["id"], "smart-city");

    let catalog = catalog();
    assert!(catalog.component("frame-chamfer").is_some());
    assert!(catalog.component("chart-area").is_some());
    assert!(catalog.component("missing").is_none());
    assert!(catalog.title("sample-gold-fold").is_some());
    assert_eq!(catalog.theme(ThemeId::CyberCyan).primary, "#00F0FF");
}

#[test]
fn should_render_title_library_and_loader_progress() {
    let library = TitleLibrary::builtin();
    assert_eq!(library.len(), 4);
    let asset = library
        .find("sample-aurora-ribbon")
        .expect("built-in title asset");
    let html = asset.render();
    assert!(html.contains("data-title-id=\"sample-aurora-ribbon\""));
    assert!(html.contains("<svg"));

    let loader = Loader::new(LoadingVariant::StripeRail)
        .label("同步中")
        .progress(76.5)
        .render();
    assert!(loader.contains("--dv-progress: 76.5%"));
    assert!(loader.contains("同步中"));
    assert!(loader.contains("76%"));
}

#[test]
fn should_sort_title_assets_loaded_from_a_directory() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "visual_assets_test_{}_{}",
        std::process::id(),
        unique
    ));
    fs::create_dir(&directory).expect("create temp directory");
    fs::write(directory.join("b.svg"), "<svg viewBox=\"0 0 1 1\"></svg>").expect("write b");
    fs::write(directory.join("a.svg"), "<svg viewBox=\"0 0 1 1\"></svg>").expect("write a");
    fs::write(directory.join("ignored.txt"), "not an svg").expect("write ignored");

    let library = TitleLibrary::from_svg_dir(&directory).expect("load title assets");
    let ids: Vec<&str> = library
        .assets()
        .iter()
        .map(|asset| asset.id.as_str())
        .collect();
    assert_eq!(ids, ["a", "b"]);

    fs::remove_dir_all(&directory).expect("remove temp directory");
}

#[test]
fn should_render_screen_and_non_finite_chart_data_safely() {
    let page = Screen::demo(ThemeId::CampusJade).render_page();
    assert!(page.contains("dv-screen__grid"));
    assert!(page.contains("dv-theme-campus-jade"));
    assert!(page.contains("今日人流趋势"));
    assert!(page.contains("chart-area"));
    assert!(page.contains("chart-kpi-grid"));

    let chart = Chart::new(ChartVariant::Area)
        .series([f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 2.0])
        .render();
    assert!(!chart.contains("NaN"));
    assert!(!chart.contains("inf"));
}

#[test]
fn should_render_the_showcase_page() {
    let html = visual_assets::demo_page();
    assert!(html.contains("视觉素材组件库"));
    assert!(html.contains("demo-gallery"));
    assert!(html.contains("dv-theme-switcher"));
    assert!(html.contains("frame-chamfer"));
    assert!(html.contains("sample-aurora-ribbon"));
}
