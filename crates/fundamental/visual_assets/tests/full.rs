use std::collections::HashSet;

use visual_assets::full::{
    COMPONENT_TOTAL, ComponentCategory, TITLE_TOTAL, TitleCategory, components, titles,
};
use visual_assets::{THEMES, ThemeId};

#[test]
fn should_match_the_full_reference_counts() {
    let components = components();
    assert_eq!(components.len(), COMPONENT_TOTAL);
    assert_eq!(COMPONENT_TOTAL, 262);
    let mut sum = 0;
    for category in ComponentCategory::ALL {
        let count = components
            .iter()
            .filter(|component| component.category == category)
            .count();
        assert_eq!(count, category.count());
        sum += count;
    }
    assert_eq!(sum, 262);
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::ChartFrame)
            .count(),
        41
    );
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::DataChart)
            .count(),
        32
    );
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::HeaderFrame)
            .count(),
        43
    );
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::Section)
            .count(),
        40
    );
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::Decoration)
            .count(),
        35
    );
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::Loading)
            .count(),
        61
    );
    assert_eq!(
        components
            .iter()
            .filter(|component| component.category == ComponentCategory::Empty)
            .count(),
        10
    );
}

#[test]
fn should_generate_290_unique_title_assets() {
    let titles = titles();
    assert_eq!(titles.len(), TITLE_TOTAL);
    assert_eq!(TITLE_TOTAL, 290);
    for (category, expected) in [
        (TitleCategory::Main, 191),
        (TitleCategory::Section, 61),
        (TitleCategory::Framed, 38),
    ] {
        assert_eq!(category.count(), expected);
        assert_eq!(
            titles
                .iter()
                .filter(|title| title.category == category)
                .count(),
            expected
        );
    }
    let ids: HashSet<_> = titles.iter().map(|title| title.id.as_str()).collect();
    assert_eq!(ids.len(), 290);
}

#[test]
fn should_generate_unique_component_ids() {
    let ids: HashSet<_> = components()
        .into_iter()
        .map(|component| component.id)
        .collect();
    assert_eq!(ids.len(), 262);
}

#[test]
fn should_render_every_full_asset_as_svg() {
    for theme_id in [ThemeId::CampusJade, ThemeId::VioletNebula] {
        let theme = theme_id.theme();
        for component in components() {
            let svg = component.svg(theme);
            assert!(svg.starts_with("<svg"), "{}", component.id);
            assert!(svg.ends_with("</svg>"), "{}", component.id);
            assert!(svg.contains(&component.id), "{}", component.id);
            assert!(!svg.contains("NaN"), "{}", component.id);
            assert!(!svg.contains("inf"), "{}", component.id);
            assert!(svg.len() > 120, "{}", component.id);
        }
        for title in titles() {
            let svg = title.svg(theme);
            assert!(svg.starts_with("<svg"), "{}", title.id);
            assert!(svg.ends_with("</svg>"), "{}", title.id);
            assert!(svg.contains(&title.id), "{}", title.id);
            assert!(!svg.contains("NaN"), "{}", title.id);
            assert!(!svg.contains("inf"), "{}", title.id);
            assert!(svg.len() > 120, "{}", title.id);
        }
    }
    assert_eq!(THEMES.len(), 7);
}

#[test]
fn should_emit_well_formed_svg_for_every_full_asset() {
    let theme = ThemeId::CrimsonAlert.theme();
    let mut assets: Vec<(String, String)> = components()
        .into_iter()
        .map(|component| {
            let svg = component.svg(theme);
            let id = component.id;
            (id, svg)
        })
        .collect();
    assets.extend(titles().into_iter().map(|title| {
        let svg = title.svg(theme);
        let id = title.id;
        (id, svg)
    }));
    for (id, svg) in assets {
        let mut reader = quick_xml::Reader::from_str(&svg);
        loop {
            match reader.read_event() {
                Ok(quick_xml::events::Event::Eof) => break,
                Ok(_) => {}
                Err(error) => panic!("{id} is not well-formed XML: {error}"),
            }
        }
    }
}
