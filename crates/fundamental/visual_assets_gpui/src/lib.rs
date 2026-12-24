//! GPUI native client adapter for the [`visual_assets`] full library.
//!
//! [`VisualAssetsGallery`] is a reusable native view that renders the generated
//! SVG assets with GPUI's SVG renderer and the 3D scene previews with the
//! native wgpu renderer. It exposes all 262 component variants, all 290 title
//! assets, and six scene previews through category tabs and paged previews.

use std::sync::Arc;

use gpui::{
    AnyElement, Context, FontWeight, Image, ImageFormat, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Rgba, StatefulInteractiveElement as _, Styled as _, Window, div,
    img, px, rgb,
};
use visual_assets::ThemeId;
use visual_assets::full::{
    ComponentCategory, FullComponent, FullTitle, TitleCategory, components, titles,
};
use visual_assets_gpu::{PREVIEW_HEIGHT, PREVIEW_WIDTH, SceneId, ScenePalette, SceneRenderer};

#[derive(Clone, Debug)]
enum PreviewKind {
    Image(Arc<Image>),
    Error(String),
}

#[derive(Clone, Debug)]
struct PreviewCard {
    id: String,
    label: String,
    preview: PreviewKind,
}

/// A selectable gallery section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GallerySection {
    /// A component category.
    Component(ComponentCategory),
    /// A title asset category.
    Title(TitleCategory),
    /// The six native wgpu scene previews.
    Scene,
}

impl GallerySection {
    /// All gallery sections, component categories first.
    pub const ALL: [Self; 11] = [
        Self::Component(ComponentCategory::ChartFrame),
        Self::Component(ComponentCategory::DataChart),
        Self::Component(ComponentCategory::HeaderFrame),
        Self::Component(ComponentCategory::Section),
        Self::Component(ComponentCategory::Decoration),
        Self::Component(ComponentCategory::Loading),
        Self::Component(ComponentCategory::Empty),
        Self::Title(TitleCategory::Main),
        Self::Title(TitleCategory::Section),
        Self::Title(TitleCategory::Framed),
        Self::Scene,
    ];

    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Component(category) => category.label(),
            Self::Title(category) => category.label(),
            Self::Scene => "3D 场景",
        }
    }

    /// Parse a stable diagnostic tab key.
    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "frame" | "chart-frame" => Self::Component(ComponentCategory::ChartFrame),
            "chart" | "data-chart" => Self::Component(ComponentCategory::DataChart),
            "header" => Self::Component(ComponentCategory::HeaderFrame),
            "section" => Self::Component(ComponentCategory::Section),
            "decoration" => Self::Component(ComponentCategory::Decoration),
            "loading" => Self::Component(ComponentCategory::Loading),
            "empty" => Self::Component(ComponentCategory::Empty),
            "title-main" | "main" => Self::Title(TitleCategory::Main),
            "title-section" => Self::Title(TitleCategory::Section),
            "title-framed" => Self::Title(TitleCategory::Framed),
            "scene" | "scenes" | "3d" => Self::Scene,
            _ => return None,
        })
    }

    /// Number of items in this section.
    pub const fn total(self) -> usize {
        match self {
            Self::Component(category) => category.count(),
            Self::Title(category) => category.count(),
            Self::Scene => SceneId::ALL.len(),
        }
    }

    /// Number of cards per page.
    pub const fn page_size(self) -> usize {
        match self {
            Self::Component(_) => 9,
            Self::Title(_) => 6,
            Self::Scene => 6,
        }
    }

    /// Number of grid columns.
    pub const fn columns(self) -> u16 {
        match self {
            Self::Component(_) => 3,
            Self::Title(_) => 2,
            Self::Scene => 3,
        }
    }

    /// Width of a card in the gallery.
    pub const fn card_width(self) -> f32 {
        match self {
            Self::Component(_) => 450.0,
            Self::Title(_) => 680.0,
            Self::Scene => 450.0,
        }
    }

    /// Height of a card in the gallery.
    pub const fn card_height(self) -> f32 {
        match self {
            Self::Component(ComponentCategory::HeaderFrame) => 170.0,
            Self::Component(ComponentCategory::Section) => 130.0,
            Self::Component(ComponentCategory::Loading | ComponentCategory::Empty) => 180.0,
            Self::Component(_) => 205.0,
            Self::Title(_) => 142.0,
            Self::Scene => 180.0,
        }
    }

    /// Number of pages in this section.
    pub const fn page_count(self) -> usize {
        let total = self.total();
        let size = self.page_size();
        total.div_ceil(size)
    }
}

/// Native GPUI gallery for the full visual-assets library.
pub struct VisualAssetsGallery {
    components: Vec<FullComponent>,
    titles: Vec<FullTitle>,
    theme: ThemeId,
    section: GallerySection,
    page: usize,
    cards: Vec<PreviewCard>,
    scene_renderer: Option<SceneRenderer>,
}

impl VisualAssetsGallery {
    /// Create a gallery with the default theme.
    pub fn new() -> Self {
        Self::with_theme(ThemeId::CampusJade)
    }

    /// Create a gallery with an explicit initial theme.
    pub fn with_theme(theme: ThemeId) -> Self {
        let mut gallery = Self {
            components: components(),
            titles: titles(),
            theme,
            section: GallerySection::ALL[0],
            page: 0,
            cards: Vec::new(),
            scene_renderer: None,
        };
        gallery.refresh_cards();
        gallery
    }

    /// Current theme.
    pub fn theme(&self) -> ThemeId {
        self.theme
    }

    /// Current section.
    pub fn section(&self) -> GallerySection {
        self.section
    }

    /// Current zero-based page.
    pub fn page(&self) -> usize {
        self.page
    }

    /// Select a theme and rebuild the visible page.
    pub fn select_theme(&mut self, theme: ThemeId) {
        self.theme = theme;
        self.refresh_cards();
    }

    /// Select a section and reset to its first page.
    pub fn select_section(&mut self, section: GallerySection) {
        if self.section != section {
            self.section = section;
            self.page = 0;
            self.refresh_cards();
        }
    }

    fn previous_page(&mut self) {
        if self.page > 0 {
            self.page -= 1;
            self.refresh_cards();
        }
    }

    fn next_page(&mut self) {
        if self.page + 1 < self.section.page_count() {
            self.page += 1;
            self.refresh_cards();
        }
    }

    fn refresh_cards(&mut self) {
        let total_pages = self.section.page_count();
        if self.page >= total_pages {
            self.page = total_pages.saturating_sub(1);
        }
        let start = self.page * self.section.page_size();
        let theme = self.theme.theme();
        let page_size = self.section.page_size();
        self.cards = match self.section {
            GallerySection::Component(category) => self
                .components
                .iter()
                .filter(|component| component.category == category)
                .skip(start)
                .take(page_size)
                .map(|component| PreviewCard {
                    id: component.id.clone(),
                    label: component.name.clone(),
                    preview: PreviewKind::Image(Arc::new(Image::from_bytes(
                        ImageFormat::Svg,
                        component.svg(theme).into_bytes(),
                    ))),
                })
                .collect(),
            GallerySection::Title(category) => self
                .titles
                .iter()
                .filter(|title| title.category == category)
                .skip(start)
                .take(page_size)
                .map(|title| PreviewCard {
                    id: title.id.clone(),
                    label: title.name.clone(),
                    preview: PreviewKind::Image(Arc::new(Image::from_bytes(
                        ImageFormat::Svg,
                        title.svg(theme).into_bytes(),
                    ))),
                })
                .collect(),
            GallerySection::Scene => self.scene_cards(),
        };
    }

    fn scene_cards(&mut self) -> Vec<PreviewCard> {
        if self.scene_renderer.is_none() {
            self.scene_renderer = SceneRenderer::new().ok();
        }
        let Some(renderer) = self.scene_renderer.as_ref() else {
            return SceneId::ALL
                .into_iter()
                .map(|scene| PreviewCard {
                    id: scene.id().to_owned(),
                    label: scene.label().to_owned(),
                    preview: PreviewKind::Error("No native wgpu adapter available".to_owned()),
                })
                .collect();
        };
        let palette = ScenePalette::from_theme(self.theme.theme());
        SceneId::ALL
            .into_iter()
            .map(|scene| {
                let preview =
                    match renderer.render_png(scene, palette, PREVIEW_WIDTH, PREVIEW_HEIGHT) {
                        Ok(png) => {
                            PreviewKind::Image(Arc::new(Image::from_bytes(ImageFormat::Png, png)))
                        }
                        Err(error) => PreviewKind::Error(error.to_string()),
                    };
                PreviewCard {
                    id: scene.id().to_owned(),
                    label: scene.label().to_owned(),
                    preview,
                }
            })
            .collect()
    }

    fn theme_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let primary = parse_hex(self.theme.theme().primary);
        ThemeId::ALL
            .into_iter()
            .map(|id| {
                let active = id == self.theme;
                let theme = id.theme();
                div()
                    .id(format!("visual-theme-{}", id.as_str()))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .cursor_pointer()
                    .border_color(if active { primary } else { rgb(0x24445d) })
                    .bg(if active { rgb(0x12324a) } else { rgb(0x081b2d) })
                    .text_color(if active { primary } else { rgb(0xb5d1e8) })
                    .text_sm()
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.select_theme(id);
                        cx.notify();
                    }))
                    .child(theme.cn_name)
                    .into_any_element()
            })
            .collect()
    }

    fn section_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let primary = parse_hex(self.theme.theme().primary);
        GallerySection::ALL
            .into_iter()
            .map(|section| {
                let active = section == self.section;
                div()
                    .id(format!("visual-section-{}", section.label()))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .cursor_pointer()
                    .border_color(if active { primary } else { rgb(0x1c3448) })
                    .bg(if active { rgb(0x102c42) } else { rgb(0x07182a) })
                    .text_color(if active { primary } else { rgb(0x8eabc4) })
                    .text_xs()
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.select_section(section);
                        cx.notify();
                    }))
                    .child(section.label())
                    .into_any_element()
            })
            .collect()
    }

    fn nav_button(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &'static str,
        enabled: bool,
        next: bool,
    ) -> AnyElement {
        let primary = parse_hex(self.theme.theme().primary);
        let mut button = div()
            .id(id)
            .px_3()
            .py_1()
            .rounded_md()
            .border_1()
            .text_sm()
            .border_color(if enabled { primary } else { rgb(0x1c3448) })
            .text_color(if enabled { primary } else { rgb(0x4d667c) });
        if enabled {
            button = button
                .cursor_pointer()
                .on_click(cx.listener(move |view, _, _, cx| {
                    if next {
                        view.next_page();
                    } else {
                        view.previous_page();
                    }
                    cx.notify();
                }));
        }
        button.child(label).into_any_element()
    }
}

impl Default for VisualAssetsGallery {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for VisualAssetsGallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme.theme();
        let secondary = parse_hex(theme.secondary);
        let background = parse_hex(theme.background);
        let total_pages = self.section.page_count();
        let has_previous = self.page > 0;
        let has_next = self.page + 1 < total_pages;
        let section_label = self.section.label();
        let page_label = format!(
            "{section_label} · 第 {}/{} 页 · 共 {} 个",
            self.page + 1,
            total_pages,
            self.section.total()
        );
        let card_height = self.section.card_height();
        let card_width = self.section.card_width();
        let columns = self.section.columns() as usize;
        let render_card = |card: &PreviewCard| -> AnyElement {
            let preview: AnyElement = match &card.preview {
                PreviewKind::Image(image) => img(image.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .into_any_element(),
                PreviewKind::Error(error) => div()
                    .absolute()
                    .inset_0()
                    .p_2()
                    .text_sm()
                    .text_color(rgb(0xff6b7d))
                    .child(error.clone())
                    .into_any_element(),
            };
            div()
                .h(px(card_height))
                .w(px(card_width))
                .flex_none()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(0x1b3b55))
                .bg(rgb(0x06192b))
                .overflow_hidden()
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_hidden()
                        .child(preview),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0xa9c3da))
                                .child(card.label.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x5f819e))
                                .child(card.id.clone()),
                        ),
                )
                .into_any_element()
        };
        let rows: Vec<AnyElement> = self
            .cards
            .chunks(columns)
            .map(|chunk| {
                let cards: Vec<AnyElement> = chunk.iter().map(&render_card).collect();
                div()
                    .flex()
                    .w_full()
                    .gap_2()
                    .children(cards)
                    .into_any_element()
            })
            .collect();

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(background)
            .text_color(rgb(0xe7f5ff))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Visual Assets"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x86a5bf))
                            .child("262 个组件 · 290 款标题素材 · 6 个 3D 场景 · GPUI native"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .mr_2()
                            .text_xs()
                            .text_color(rgb(0x6f8fa9))
                            .child("主题"),
                    )
                    .children(self.theme_buttons(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(self.section_buttons(cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(secondary)
                            .child(page_label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(self.nav_button(cx, "visual-prev", "上一页", has_previous, false))
                            .child(self.nav_button(cx, "visual-next", "下一页", has_next, true)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(rows),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0x5f819e))
                    .child(
                        "SVG assets are generated by Rust and rendered by GPUI; no WebView or Node.js runtime is used.",
                    ),
            )
    }
}

fn parse_hex(value: &str) -> Rgba {
    let value = value.trim_start_matches('#');
    u32::from_str_radix(value, 16)
        .map(rgb)
        .unwrap_or_else(|_| rgb(0x59e7b6))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_sections_cover_all_assets() {
        let component_count: usize = GallerySection::ALL
            .into_iter()
            .filter_map(|section| match section {
                GallerySection::Component(category) => Some(category.count()),
                _ => None,
            })
            .sum();
        let title_count: usize = GallerySection::ALL
            .into_iter()
            .filter_map(|section| match section {
                GallerySection::Title(category) => Some(category.count()),
                _ => None,
            })
            .sum();
        assert_eq!(component_count, 262);
        assert_eq!(title_count, 290);
        assert_eq!(
            GallerySection::ALL
                .into_iter()
                .filter(|section| *section == GallerySection::Scene)
                .count(),
            1
        );
        assert_eq!(GallerySection::Scene.total(), 6);
        assert_eq!(GallerySection::Scene.page_count(), 1);
    }

    #[test]
    fn gallery_pages_cover_every_card() {
        for section in GallerySection::ALL {
            assert!(
                section.page_count() * section.page_size() >= section.total(),
                "category {} does not fit its pages",
                section.label()
            );
            assert!(
                (section.page_count() - 1) * section.page_size() < section.total(),
                "category {} has an empty trailing page",
                section.label()
            );
        }
    }

    #[test]
    fn diagnostic_key_selects_the_expected_section() {
        assert_eq!(
            GallerySection::from_key("frame"),
            Some(GallerySection::Component(ComponentCategory::ChartFrame))
        );
        assert_eq!(
            GallerySection::from_key("title-framed"),
            Some(GallerySection::Title(TitleCategory::Framed))
        );
        assert_eq!(
            GallerySection::from_key("scene"),
            Some(GallerySection::Scene)
        );
        assert_eq!(GallerySection::from_key("unknown"), None);
    }
}
