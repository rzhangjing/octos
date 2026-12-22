use std::fs;
use std::io;
use std::path::Path;

use crate::render::escape_html;

/// A vector title decoration with an optional editable text overlay.
#[derive(Clone, Debug)]
pub struct TitleAsset {
    /// Stable asset identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Asset category.
    pub category: String,
    /// SVG document text.
    pub svg: String,
}

impl TitleAsset {
    /// Render the SVG asset as an HTML figure.
    pub fn render(&self) -> String {
        format!(
            "<figure class=\"dv-title-asset\" data-title-id=\"{}\">{}</figure>",
            escape_html(&self.id),
            self.svg,
        )
    }
}

/// A collection of title assets, either built-in samples or loaded from SVG files.
#[derive(Clone, Debug, Default)]
pub struct TitleLibrary {
    assets: Vec<TitleAsset>,
}

impl TitleLibrary {
    /// The built-in sample title assets shipped with the crate.
    pub fn builtin() -> Self {
        Self {
            assets: vec![
                TitleAsset {
                    id: "sample-aurora-ribbon".to_owned(),
                    name: "极光丝带".to_owned(),
                    category: "title".to_owned(),
                    svg: include_str!("../assets/titles/aurora-ribbon.svg").to_owned(),
                },
                TitleAsset {
                    id: "sample-gold-fold".to_owned(),
                    name: "折金翼展".to_owned(),
                    category: "title".to_owned(),
                    svg: include_str!("../assets/titles/gold-fold.svg").to_owned(),
                },
                TitleAsset {
                    id: "sample-neon-rails".to_owned(),
                    name: "霓虹导轨".to_owned(),
                    category: "title".to_owned(),
                    svg: include_str!("../assets/titles/neon-rails.svg").to_owned(),
                },
                TitleAsset {
                    id: "sample-glass-wing".to_owned(),
                    name: "玻璃翼影".to_owned(),
                    category: "title".to_owned(),
                    svg: include_str!("../assets/titles/glass-wing.svg").to_owned(),
                },
            ],
        }
    }

    /// Load every `.svg` file in a directory as a title asset.
    ///
    /// Files are sorted by asset ID so catalog output is deterministic.
    pub fn from_svg_dir(path: impl AsRef<Path>) -> io::Result<Self> {
        let mut files = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let file_path = entry.path();
            if file_path
                .extension()
                .and_then(|extension| extension.to_str())
                != Some("svg")
            {
                continue;
            }
            files.push(file_path);
        }
        files.sort();

        let mut assets = Vec::with_capacity(files.len());
        for file_path in files {
            let id = file_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("title")
                .to_owned();
            let svg = fs::read_to_string(&file_path)?;
            assets.push(TitleAsset {
                id: id.clone(),
                name: id,
                category: "title".to_owned(),
                svg,
            });
        }
        Ok(Self { assets })
    }

    /// The loaded assets.
    pub fn assets(&self) -> &[TitleAsset] {
        &self.assets
    }

    /// Find an asset by identifier.
    pub fn find(&self, id: &str) -> Option<&TitleAsset> {
        self.assets.iter().find(|asset| asset.id == id)
    }

    /// Number of loaded title assets.
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// Whether the library contains no assets.
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }
}
