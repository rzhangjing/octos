use std::fmt::Write as _;

use crate::theme::{ThemeId, all_themes_css};

/// Base CSS shared by every component.
pub const BASE_CSS: &str = include_str!("../assets/base.css");

/// Escape text before inserting it into HTML text or an attribute.
pub fn escape_html(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(character),
        }
    }
    output
}

/// A complete HTML page with the asset-library stylesheet and theme variables.
#[derive(Clone, Debug)]
pub struct Page {
    /// Page title.
    pub title: String,
    /// Initial theme class applied to the page body.
    pub theme: ThemeId,
    body: String,
    extra_css: String,
    script: String,
}

impl Page {
    /// Create a page with the default campus-jade theme.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            theme: ThemeId::CampusJade,
            body: String::new(),
            extra_css: String::new(),
            script: String::new(),
        }
    }

    /// Select the initial theme.
    pub fn theme(mut self, theme: ThemeId) -> Self {
        self.theme = theme;
        self
    }

    /// Set the page body HTML.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    /// Append trusted CSS after the library's base and theme rules.
    pub fn extra_css(mut self, css: impl Into<String>) -> Self {
        self.extra_css = css.into();
        self
    }

    /// Append trusted JavaScript before the closing body tag.
    pub fn script(mut self, script: impl Into<String>) -> Self {
        self.script = script.into();
        self
    }

    /// Render the complete HTML document.
    pub fn render(&self) -> String {
        let title = escape_html(&self.title);
        let theme_class = self.theme.css_class();
        let background = self.theme.theme().background;
        let mut html = String::new();
        let _ = write!(
            html,
            "<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta name=\"color-scheme\" content=\"dark\">\n<meta name=\"theme-color\" content=\"{background}\">\n<title>{title}</title>\n<style>\n{BASE_CSS}\n{}\n{}\n</style>\n</head>\n<body class=\"dv-page {theme_class}\">\n{}\n{}\n</body>\n</html>\n",
            all_themes_css(),
            self.extra_css,
            self.body,
            self.script,
        );
        html
    }
}
