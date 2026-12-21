//! Local PNG icon catalog for EW GIS.
//!
//! The file system is the source of truth. Each PNG file encodes its library
//! and icon number in the name:
//!
//! ```text
//! <icon root>/<library_no>##<icon_no>##<library_name>##<icon_name>.png
//! ```
//!
//! Example:
//!
//! ```text
//! 01##001##陆战图标库##坦克.png
//! ```
//!
//! [`IconManager`] scans the root, validates the PNG headers, groups icons by
//! library and publishes an immutable [`IconCatalogSnapshot`]. Other modules
//! can consume the snapshot without touching the file system.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::ImageFormat;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, IconError>;

type IconWinner = (PathBuf, IconFileName, Arc<[u8]>, u32, u32);

/// Reserved built-in asset id. Library number 0 is never produced by the
/// filename convention, so it cannot collide with a managed library.
pub const DEFAULT_ICON_ASSET_ID: IconAssetId = IconAssetId::new(0, 0);
/// Human readable name used by the built-in default icon.
pub const DEFAULT_ICON_NAME: &str = "默认图标";
/// 64x64 PNG sphere bundled as the fallback for unbound plot icons.
pub const DEFAULT_ICON_PNG: &[u8] = include_bytes!("../assets/default_icon.png");
/// Default on-screen size for the bundled sphere, in logical pixels.
pub const DEFAULT_ICON_DISPLAY_PX: f32 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IconAssetId {
    pub library_no: u32,
    pub icon_no: u32,
}

impl IconAssetId {
    pub const fn new(library_no: u32, icon_no: u32) -> Self {
        Self {
            library_no,
            icon_no,
        }
    }
}

impl fmt::Display for IconAssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.library_no, self.icon_no)
    }
}

impl std::str::FromStr for IconAssetId {
    type Err = IconError;

    fn from_str(value: &str) -> Result<Self> {
        let (library, icon) = value
            .split_once(':')
            .ok_or_else(|| IconError::InvalidId(value.to_string()))?;
        Ok(Self {
            library_no: library
                .parse()
                .map_err(|_| IconError::InvalidId(value.to_string()))?,
            icon_no: icon
                .parse()
                .map_err(|_| IconError::InvalidId(value.to_string()))?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct IconRootConfig {
    pub root: PathBuf,
    pub recursive: bool,
    pub max_file_bytes: u64,
    pub max_pixels: u32,
}

impl IconRootConfig {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            recursive: true,
            max_file_bytes: 10 * 1024 * 1024,
            max_pixels: 4096,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconFileName {
    pub library_no: u32,
    pub icon_no: u32,
    pub library_name: String,
    pub icon_name: String,
}

impl IconFileName {
    pub fn parse(file_name: &str) -> Result<Self> {
        let lower = file_name.to_lowercase();
        if !lower.ends_with(".png") {
            return Err(IconError::NotPng(file_name.to_string()));
        }
        let stem = &file_name[..file_name.len() - 4];
        let parts: Vec<&str> = stem.split("##").collect();
        if parts.len() != 4 {
            return Err(IconError::BadName {
                name: file_name.to_string(),
                reason: "expected four ## separated segments",
            });
        }
        let library_no = parts[0].parse::<u32>().map_err(|_| IconError::BadName {
            name: file_name.to_string(),
            reason: "library number is not a positive integer",
        })?;
        let icon_no = parts[1].parse::<u32>().map_err(|_| IconError::BadName {
            name: file_name.to_string(),
            reason: "icon number is not a positive integer",
        })?;
        if library_no == 0 || icon_no == 0 {
            return Err(IconError::BadName {
                name: file_name.to_string(),
                reason: "library and icon numbers must be positive",
            });
        }
        let library_name = parts[2].trim();
        let icon_name = parts[3].trim();
        if library_name.is_empty() || icon_name.is_empty() {
            return Err(IconError::BadName {
                name: file_name.to_string(),
                reason: "library name and icon name must not be empty",
            });
        }
        if library_name.contains("##")
            || icon_name.contains("##")
            || library_name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
            || icon_name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        {
            return Err(IconError::BadName {
                name: file_name.to_string(),
                reason: "names contain forbidden path characters",
            });
        }
        Ok(Self {
            library_no,
            icon_no,
            library_name: library_name.to_string(),
            icon_name: icon_name.to_string(),
        })
    }

    pub fn asset_id(&self) -> IconAssetId {
        IconAssetId::new(self.library_no, self.icon_no)
    }

    pub fn file_name(&self) -> String {
        format!(
            "{:02}##{:03}##{}##{}.png",
            self.library_no, self.icon_no, self.library_name, self.icon_name
        )
    }
}

#[derive(Clone, Debug)]
pub struct IconAsset {
    pub id: IconAssetId,
    pub library_no: u32,
    pub library_name: String,
    pub icon_no: u32,
    pub icon_name: String,
    pub source_path: PathBuf,
    pub relative_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub png_bytes: Arc<[u8]>,
}

impl IconAsset {
    pub fn aspect_ratio(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }
}

#[derive(Clone, Debug, Default)]
pub struct IconLibrary {
    pub library_no: u32,
    pub name: String,
    pub icons: BTreeMap<u32, IconAssetId>,
}

#[derive(Clone, Debug, Default)]
pub struct IconCatalogSnapshot {
    generation: u64,
    libraries: BTreeMap<u32, IconLibrary>,
    icons: BTreeMap<IconAssetId, IconAsset>,
}

impl IconCatalogSnapshot {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn libraries(&self) -> impl Iterator<Item = &IconLibrary> {
        self.libraries.values()
    }

    pub fn library(&self, library_no: u32) -> Option<&IconLibrary> {
        self.libraries.get(&library_no)
    }

    pub fn icons(&self) -> impl Iterator<Item = &IconAsset> {
        self.icons.values()
    }

    pub fn icons_in_library(&self, library_no: u32) -> impl Iterator<Item = &IconAsset> {
        self.libraries
            .get(&library_no)
            .into_iter()
            .flat_map(|library| library.icons.values())
            .filter_map(|id| self.icons.get(id))
    }

    pub fn get(&self, id: IconAssetId) -> Option<&IconAsset> {
        self.icons.get(&id)
    }

    pub fn find_by_name(&self, library_name: &str, icon_name: &str) -> Option<&IconAsset> {
        self.icons
            .values()
            .find(|icon| icon.library_name == library_name && icon.icon_name == icon_name)
    }

    pub fn search(&self, keyword: &str) -> Vec<&IconAsset> {
        let keyword = keyword.to_lowercase();
        self.icons
            .values()
            .filter(|icon| {
                icon.library_name.to_lowercase().contains(&keyword)
                    || icon.icon_name.to_lowercase().contains(&keyword)
                    || icon.id.to_string().contains(&keyword)
            })
            .collect()
    }

    pub fn png_bytes(&self, id: IconAssetId) -> Option<Arc<[u8]>> {
        self.icons.get(&id).map(|icon| icon.png_bytes.clone())
    }

    pub fn len(&self) -> usize {
        self.icons.len()
    }

    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct IconManager {
    config: IconRootConfig,
    snapshot: Arc<IconCatalogSnapshot>,
    generation: u64,
}

impl IconManager {
    pub fn new(config: IconRootConfig) -> Self {
        Self {
            config,
            snapshot: Arc::new(IconCatalogSnapshot::default()),
            generation: 0,
        }
    }

    pub fn config(&self) -> &IconRootConfig {
        &self.config
    }

    pub fn snapshot(&self) -> Arc<IconCatalogSnapshot> {
        self.snapshot.clone()
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn scan(&mut self) -> IconScanReport {
        let mut report = IconScanReport::default();
        let mut winners: BTreeMap<IconAssetId, IconWinner> = BTreeMap::new();
        let mut paths = Vec::new();
        collect_pngs(&self.config.root, self.config.recursive, &mut paths);
        paths.sort();

        for path in paths {
            let Some(status) = self.read_one(&path, &mut report) else {
                continue;
            };
            let (name, bytes, width, height) = status;
            let id = name.asset_id();
            if let Some((winner, _, _, _, _)) = winners.get(&id) {
                report.errors.push(IconIssue {
                    path: path.clone(),
                    kind: IconIssueKind::Duplicate {
                        keeper: winner.clone(),
                    },
                });
                continue;
            }
            winners.insert(id, (path, name, bytes, width, height));
        }

        let mut libraries: BTreeMap<u32, IconLibrary> = BTreeMap::new();
        let mut icons = BTreeMap::new();
        for (id, (path, name, bytes, width, height)) in winners {
            let entry = icons.entry(id);
            let relative_path = path
                .strip_prefix(&self.config.root)
                .unwrap_or(&path)
                .to_path_buf();
            let icon = IconAsset {
                id,
                library_no: name.library_no,
                library_name: name.library_name.clone(),
                icon_no: name.icon_no,
                icon_name: name.icon_name,
                source_path: path,
                relative_path,
                width,
                height,
                png_bytes: bytes,
            };
            entry.or_insert(icon);
            let library = libraries
                .entry(id.library_no)
                .or_insert_with(|| IconLibrary {
                    library_no: id.library_no,
                    name: name.library_name.clone(),
                    icons: BTreeMap::new(),
                });
            if library.name != name.library_name {
                report.warnings.push(IconIssue {
                    path: icons
                        .get(&id)
                        .map(|icon: &IconAsset| icon.source_path.clone())
                        .unwrap_or_default(),
                    kind: IconIssueKind::LibraryNameConflict {
                        library_no: id.library_no,
                        expected: library.name.clone(),
                        actual: name.library_name.clone(),
                    },
                });
            }
            library.icons.insert(id.icon_no, id);
        }

        self.generation = self.generation.wrapping_add(1);
        let snapshot = IconCatalogSnapshot {
            generation: self.generation,
            libraries,
            icons,
        };
        report.libraries = snapshot.libraries.len();
        report.icons = snapshot.icons.len();
        report.generation = self.generation;
        self.snapshot = Arc::new(snapshot);
        report
    }

    fn read_one(
        &self,
        path: &Path,
        report: &mut IconScanReport,
    ) -> Option<(IconFileName, Arc<[u8]>, u32, u32)> {
        let file_name = path.file_name()?.to_string_lossy();
        let parsed = match IconFileName::parse(&file_name) {
            Ok(parsed) => parsed,
            Err(error) => {
                report.errors.push(IconIssue {
                    path: path.to_path_buf(),
                    kind: IconIssueKind::Name(error),
                });
                return None;
            }
        };
        let metadata = match std::fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) => {
                report.errors.push(IconIssue {
                    path: path.to_path_buf(),
                    kind: IconIssueKind::Io(error.to_string()),
                });
                return None;
            }
        };
        if metadata.len() > self.config.max_file_bytes {
            report.errors.push(IconIssue {
                path: path.to_path_buf(),
                kind: IconIssueKind::TooLarge,
            });
            return None;
        }
        let bytes: Arc<[u8]> = match std::fs::read(path) {
            Ok(bytes) => Arc::from(bytes),
            Err(error) => {
                report.errors.push(IconIssue {
                    path: path.to_path_buf(),
                    kind: IconIssueKind::Io(error.to_string()),
                });
                return None;
            }
        };
        if image::guess_format(&bytes).ok() != Some(ImageFormat::Png) {
            report.errors.push(IconIssue {
                path: path.to_path_buf(),
                kind: IconIssueKind::NotPng,
            });
            return None;
        }
        let image = match image::load_from_memory(&bytes) {
            Ok(image) => image,
            Err(error) => {
                report.errors.push(IconIssue {
                    path: path.to_path_buf(),
                    kind: IconIssueKind::Decode(error.to_string()),
                });
                return None;
            }
        };
        let (width, height) = (image.width(), image.height());
        if width > self.config.max_pixels || height > self.config.max_pixels {
            report.errors.push(IconIssue {
                path: path.to_path_buf(),
                kind: IconIssueKind::TooLarge,
            });
            return None;
        }
        Some((parsed, bytes, width, height))
    }

    pub fn import_png(
        &mut self,
        source: &Path,
        library_no: u32,
        icon_no: u32,
        library_name: &str,
        icon_name: &str,
    ) -> Result<IconAssetId> {
        let name = IconFileName {
            library_no,
            icon_no,
            library_name: library_name.to_string(),
            icon_name: icon_name.to_string(),
        };
        let file_name = name.file_name();
        IconFileName::parse(&file_name)?;
        let target = self.config.root.join(&file_name);
        if target.exists() {
            return Err(IconError::AlreadyExists(target));
        }
        let bytes = std::fs::read(source).map_err(|error| IconError::Io(error.to_string()))?;
        if image::guess_format(&bytes).ok() != Some(ImageFormat::Png) {
            return Err(IconError::NotPng(source.to_string_lossy().to_string()));
        }
        std::fs::create_dir_all(&self.config.root)
            .map_err(|error| IconError::Io(error.to_string()))?;
        let temporary = target.with_extension("png.tmp");
        std::fs::write(&temporary, &bytes).map_err(|error| IconError::Io(error.to_string()))?;
        std::fs::rename(&temporary, &target).map_err(|error| IconError::Io(error.to_string()))?;
        self.scan();
        Ok(name.asset_id())
    }
}

fn collect_pngs(root: &Path, recursive: bool, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                collect_pngs(&path, recursive, paths);
            }
            continue;
        }
        if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        {
            paths.push(path);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct IconScanReport {
    pub libraries: usize,
    pub icons: usize,
    pub warnings: Vec<IconIssue>,
    pub errors: Vec<IconIssue>,
    pub generation: u64,
}

#[derive(Clone, Debug)]
pub struct IconIssue {
    pub path: PathBuf,
    pub kind: IconIssueKind,
}

#[derive(Clone, Debug)]
pub enum IconIssueKind {
    Name(IconError),
    NotPng,
    TooLarge,
    Io(String),
    Decode(String),
    Duplicate {
        keeper: PathBuf,
    },
    LibraryNameConflict {
        library_no: u32,
        expected: String,
        actual: String,
    },
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum IconError {
    #[error("invalid icon id: {0}")]
    InvalidId(String),
    #[error("icon file is not a .png: {0}")]
    NotPng(String),
    #[error("bad icon file name {name}: {reason}")]
    BadName { name: String, reason: &'static str },
    #[error("icon already exists: {0}")]
    AlreadyExists(PathBuf),
    #[error("icon file error: {0}")]
    Io(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([255, 0, 0, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn parses_required_file_name() {
        let name = IconFileName::parse("01##001##陆战图标库##坦克.png").unwrap();
        assert_eq!(name.library_no, 1);
        assert_eq!(name.icon_no, 1);
        assert_eq!(name.library_name, "陆战图标库");
        assert_eq!(name.icon_name, "坦克");
    }

    #[test]
    fn rejects_bad_names() {
        for name in [
            "01#001##库##图标.png",
            "01##001##库.png",
            "01##abc##库##图标.png",
            "00##001##库##图标.png",
            "01##000##库##图标.png",
            "01##001##库##图标.jpg",
        ] {
            assert!(IconFileName::parse(name).is_err(), "{name}");
        }
    }

    #[test]
    fn scans_and_groups_png_icons() {
        let root = std::env::temp_dir().join(format!("ew_gis_icons_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("02##001##空中图标库##战斗机.png"),
            png_bytes(32, 32),
        )
        .unwrap();
        std::fs::write(
            root.join("01##001##陆战图标库##坦克.png"),
            png_bytes(24, 24),
        )
        .unwrap();
        let mut manager = IconManager::new(IconRootConfig::new(&root));
        let report = manager.scan();
        assert_eq!(report.icons, 2);
        assert_eq!(report.libraries, 2);
        let snapshot = manager.snapshot();
        assert!(snapshot.get(IconAssetId::new(1, 1)).is_some());
        assert_eq!(
            snapshot.find_by_name("空中图标库", "战斗机").unwrap().width,
            32
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn duplicate_icon_numbers_are_reported_not_overwritten() {
        let root = std::env::temp_dir().join(format!("ew_gis_icons_dup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("01##001##库##甲.png"), png_bytes(8, 8)).unwrap();
        std::fs::write(root.join("01##001##库##乙.png"), png_bytes(8, 8)).unwrap();
        let mut manager = IconManager::new(IconRootConfig::new(&root));
        let report = manager.scan();
        assert_eq!(report.icons, 1);
        assert!(
            report
                .errors
                .iter()
                .any(|issue| matches!(issue.kind, IconIssueKind::Duplicate { .. }))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn import_png_uses_canonical_name() {
        let root = std::env::temp_dir().join(format!("ew_gis_icons_import_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.png");
        std::fs::write(&source, png_bytes(16, 16)).unwrap();
        let icon_root = root.join("icons");
        let mut manager = IconManager::new(IconRootConfig::new(&icon_root));
        let id = manager
            .import_png(&source, 3, 7, "测试库", "测试图标")
            .unwrap();
        assert_eq!(id, IconAssetId::new(3, 7));
        assert!(icon_root.join("03##007##测试库##测试图标.png").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn bundled_default_icon_is_a_64px_png() {
        assert_eq!(
            image::guess_format(DEFAULT_ICON_PNG).ok(),
            Some(ImageFormat::Png)
        );
        let image = image::load_from_memory(DEFAULT_ICON_PNG).unwrap();
        assert_eq!((image.width(), image.height()), (64, 64));
        assert_eq!(DEFAULT_ICON_ASSET_ID, IconAssetId::new(0, 0));
    }
}
