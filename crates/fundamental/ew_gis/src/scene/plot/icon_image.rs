//! PNG icon catalog used by the plot layer.
//!
//! The plot icon renderer does not use the text glyph atlas. This module only
//! owns the PNG bytes and the stable [`IconAssetId`] mapping. GPU packing lives
//! in [`crate::scene::plot::icon_atlas`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ew_gis_icons::{
    DEFAULT_ICON_ASSET_ID, DEFAULT_ICON_NAME, DEFAULT_ICON_PNG, IconAssetId, IconFileName,
    IconManager, IconRootConfig,
};

/// Long edge budget for an icon bitmap.
pub const ICON_PX: u32 = 128;

#[derive(Clone, Debug)]
pub struct IconBitmap {
    pub width: u32,
    pub height: u32,
    /// Straight (non-premultiplied) RGBA8.
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct IconLibraryEntry {
    pub id: IconAssetId,
    pub name: String,
    pub source: PathBuf,
    pub width: u32,
    pub height: u32,
    pub png_bytes: Arc<[u8]>,
}

/// PNG-only icon registry. The file system is authoritative when a directory
/// follows the `library##icon##name##name.png` convention.
#[derive(Default)]
pub struct IconLibrary {
    entries: Vec<IconLibraryEntry>,
    by_id: HashMap<IconAssetId, usize>,
    by_name: HashMap<String, usize>,
    fallback_next: u32,
}

impl IconLibrary {
    pub fn new() -> Self {
        let mut library = Self::default();
        // Every viewer has a valid fallback icon. Missing or unbound icon
        // assets then still render as the bundled 64x64 sphere instead of
        // silently disappearing.
        library
            .insert(
                DEFAULT_ICON_NAME.to_string(),
                DEFAULT_ICON_PNG.to_vec(),
                Some(DEFAULT_ICON_ASSET_ID),
            )
            .expect("bundled default icon");
        library.fallback_next = 1;
        library
    }

    /// The always-present default sphere.
    pub fn default_id(&self) -> IconAssetId {
        DEFAULT_ICON_ASSET_ID
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = &IconLibraryEntry> {
        self.entries.iter()
    }

    pub fn entry(&self, id: IconAssetId) -> Option<&IconLibraryEntry> {
        self.by_id
            .get(&id)
            .and_then(|index| self.entries.get(*index))
    }

    pub fn index_of(&self, name: &str) -> Option<IconAssetId> {
        self.by_name
            .get(name)
            .and_then(|index| self.entries.get(*index))
            .map(|entry| entry.id)
    }

    pub fn name(&self, id: IconAssetId) -> Option<&str> {
        self.entry(id).map(|entry| entry.name.as_str())
    }

    pub fn png_bytes(&self, id: IconAssetId) -> Option<Arc<[u8]>> {
        self.entry(id).map(|entry| entry.png_bytes.clone())
    }

    pub fn add_file(&mut self, name: String, path: &Path) -> Result<IconAssetId, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let id = IconFileName::parse(&path.file_name().unwrap_or_default().to_string_lossy())
            .ok()
            .map(|file| file.asset_id());
        self.insert(name, bytes, id)
    }

    pub fn add_bytes(&mut self, name: String, bytes: &[u8]) -> Result<IconAssetId, String> {
        self.insert(name, bytes.to_vec(), None)
    }

    pub fn add_dir(&mut self, dir: &Path) -> usize {
        let mut manager = IconManager::new(IconRootConfig::new(dir));
        let report = manager.scan();
        for issue in report.errors.iter().take(8) {
            log::warn!("icon skipped: {:?} {:?}", issue.path, issue.kind);
        }
        let snapshot = manager.snapshot();
        let mut loaded = 0;
        for icon in snapshot.icons() {
            let name = format!("{}/{}", icon.library_name, icon.icon_name);
            match self.insert(name, icon.png_bytes.to_vec(), Some(icon.id)) {
                Ok(_) => loaded += 1,
                Err(error) => log::warn!("icon {} skipped: {error}", icon.source_path.display()),
            }
        }
        loaded
    }

    fn insert(
        &mut self,
        name: String,
        bytes: Vec<u8>,
        requested: Option<IconAssetId>,
    ) -> Result<IconAssetId, String> {
        if image::guess_format(&bytes).ok() != Some(image::ImageFormat::Png) {
            return Err(format!("{name}: only PNG icons are supported"));
        }
        let image = image::load_from_memory(&bytes)
            .map_err(|error| format!("{name}: {error}"))?
            .to_rgba8();
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Err(format!("{name}: empty PNG"));
        }
        let id = match requested {
            Some(id) => id,
            None => {
                let id = IconAssetId::new(0, self.fallback_next);
                self.fallback_next = self.fallback_next.wrapping_add(1);
                id
            }
        };
        if self.by_id.contains_key(&id) {
            return Err(format!("{name}: duplicate icon id {id}"));
        }
        let index = self.entries.len();
        self.entries.push(IconLibraryEntry {
            id,
            name: name.clone(),
            source: PathBuf::new(),
            width,
            height,
            png_bytes: Arc::from(bytes),
        });
        self.by_id.insert(id, index);
        self.by_name.insert(name, index);
        Ok(id)
    }
}

/// Decode a PNG, reject every other format, and fit the long edge to
/// [`ICON_PX`]. No SVG/JPEG/WebP fallback is allowed for plot icons.
pub fn load_icon(path: &Path) -> Result<IconBitmap, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    load_icon_bytes(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_icon_bytes(bytes: &[u8]) -> Result<IconBitmap, String> {
    if image::guess_format(bytes).ok() != Some(image::ImageFormat::Png) {
        return Err("only PNG icon resources are supported".to_string());
    }
    let image = image::load_from_memory(bytes)
        .map_err(|error| format!("decode PNG: {error}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    let (width, height, image) = fit(width, height, image);
    Ok(IconBitmap {
        width,
        height,
        rgba: image.into_raw(),
    })
}

fn fit(width: u32, height: u32, image: image::RgbaImage) -> (u32, u32, image::RgbaImage) {
    let longest = width.max(height);
    if longest <= ICON_PX {
        return (width, height, image);
    }
    let scale = ICON_PX as f32 / longest as f32;
    let target_width = (width as f32 * scale).round().max(1.0) as u32;
    let target_height = (height as f32 * scale).round().max(1.0) as u32;
    let resized = image::imageops::resize(
        &image,
        target_width,
        target_height,
        image::imageops::FilterType::Triangle,
    );
    (target_width, target_height, resized)
}

pub fn placeholder(color: [u8; 4]) -> IconBitmap {
    let mut rgba = vec![0; 16 * 16 * 4];
    for texel in rgba.chunks_exact_mut(4) {
        texel.copy_from_slice(&color);
    }
    IconBitmap {
        width: 16,
        height: 16,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([1, 2, 3, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn only_png_is_accepted() {
        let error = load_icon_bytes(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap_err();
        assert!(error.contains("PNG"), "{error}");
    }

    #[test]
    fn library_resolves_by_id_and_name() {
        let mut library = IconLibrary::new();
        let id = library
            .add_bytes("陆战图标库/坦克".to_string(), &png(16, 8))
            .unwrap();
        assert_eq!(library.index_of("陆战图标库/坦克"), Some(id));
        assert_eq!(library.entry(id).unwrap().width, 16);
        assert_eq!(library.entry(id).unwrap().height, 8);
    }

    #[test]
    fn png_fit_keeps_aspect_ratio() {
        let bitmap = load_icon_bytes(&png(256, 128)).unwrap();
        assert_eq!(bitmap.width, ICON_PX);
        assert_eq!(bitmap.height, ICON_PX / 2);
    }
    #[test]
    fn directory_uses_stable_library_ids() {
        let root = std::env::temp_dir().join(format!("ew_gis_icon_dir_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("02##007##空中图标库##战斗机.png"), png(8, 8)).unwrap();
        let mut library = IconLibrary::new();
        assert_eq!(library.add_dir(&root), 1);
        assert_eq!(
            library.index_of("空中图标库/战斗机"),
            Some(IconAssetId::new(2, 7))
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn library_starts_with_the_64px_default_sphere() {
        let library = IconLibrary::new();
        let entry = library.entry(DEFAULT_ICON_ASSET_ID).expect("default icon");
        assert_eq!((entry.width, entry.height), (64, 64));
        assert_eq!(library.default_id(), DEFAULT_ICON_ASSET_ID);
    }
}
