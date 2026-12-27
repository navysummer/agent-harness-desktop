//! Local resource catalog: `<root>/themes/<id>/theme.toml` and
//! `<root>/pets/<id>/pet.toml`.
//!
//! There is no network backend by design (the app stays offline-first): the
//! catalog is a folder users or scripts fill with pack folders. Scanning runs
//! the same validators the import path uses, so anything listed here installs.

use std::path::{Path, PathBuf};

use ah_domain::{
    MarketItem, MarketKind, PetManifest, Result, ThemeSpec, capabilities_for, png_size,
    validate_manifest, validate_theme,
};
use ah_ports::MarketStore;

use crate::fs_util::read_toml;

/// Bytes needed to read a PNG's IHDR chunk.
const PNG_HEADER_BYTES: usize = 24;

pub struct FsMarketStore {
    root: PathBuf,
}

impl FsMarketStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn scan_themes(dir: &Path, items: &mut Vec<MarketItem>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let folder = entry.file_name().to_string_lossy().into_owned();
            let Some(spec) = read_toml::<ThemeSpec>(&path.join("theme.toml"))
                .ok()
                .flatten()
            else {
                tracing::debug!(pack = %folder, "market: unreadable theme manifest");
                continue;
            };
            if let Err(e) = validate_theme(&spec) {
                tracing::debug!(pack = %folder, error = %e, "market: invalid theme pack");
                continue;
            }
            if spec.id != folder {
                tracing::debug!(
                    folder = %folder,
                    declared = %spec.id,
                    "market: theme id does not match its folder"
                );
                continue;
            }
            items.push(MarketItem {
                kind: MarketKind::Theme,
                id: spec.id,
                name: spec.name,
                author: spec.author,
                description: spec.description,
                dir: path,
                installed: false,
            });
        }
    }

    fn scan_pets(dir: &Path, items: &mut Vec<MarketItem>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let folder = entry.file_name().to_string_lossy().into_owned();
            let Some(manifest) = read_toml::<PetManifest>(&path.join("pet.toml"))
                .ok()
                .flatten()
            else {
                tracing::debug!(pack = %folder, "market: unreadable pet manifest");
                continue;
            };
            if let Err(e) = validate_manifest(&manifest) {
                tracing::debug!(pack = %folder, error = %e, "market: invalid pet pack");
                continue;
            }
            if manifest.id != folder {
                tracing::debug!(
                    folder = %folder,
                    declared = %manifest.id,
                    "market: pet id does not match its folder"
                );
                continue;
            }
            let sheet = path.join(&manifest.sheet);
            let Some((width, height)) = read_png_header(&sheet) else {
                tracing::debug!(pack = %folder, "market: pet sheet unreadable");
                continue;
            };
            if let Err(e) = check_sheet_size(width, height, &manifest) {
                tracing::debug!(pack = %folder, error = %e, "market: pet sheet rejected");
                continue;
            }
            items.push(MarketItem {
                kind: MarketKind::Pet,
                id: manifest.id,
                name: manifest.name,
                author: manifest.author,
                description: manifest.description,
                dir: path,
                installed: false,
            });
        }
    }
}

impl MarketStore for FsMarketStore {
    fn root(&self) -> &Path {
        &self.root
    }

    fn kernel_root(&self, kernel: &str) -> PathBuf {
        self.root.join(capabilities_for(kernel).market_folder)
    }

    fn scan(&self, kernel: &str) -> Result<Vec<MarketItem>> {
        let mut items = Vec::new();
        let dir = self.kernel_root(kernel);
        Self::scan_themes(&dir.join(MarketKind::Theme.folder()), &mut items);
        Self::scan_pets(&dir.join(MarketKind::Pet.folder()), &mut items);
        // Pi's catalog used to live at the root before it became per-kernel;
        // keep reading it so existing packs do not disappear.
        if kernel == "pi" {
            let legacy = &self.root;
            Self::scan_themes(&legacy.join(MarketKind::Theme.folder()), &mut items);
            Self::scan_pets(&legacy.join(MarketKind::Pet.folder()), &mut items);
        }
        items.sort_by(|a, b| {
            let kind = |kind: MarketKind| u8::from(kind == MarketKind::Pet);
            kind(a.kind)
                .cmp(&kind(b.kind))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        items.dedup_by(|a, b| a.kind == b.kind && a.id == b.id);
        Ok(items)
    }
}

/// Reads only the IHDR header (24 bytes) instead of the whole sheet.
fn read_png_header(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = Vec::with_capacity(PNG_HEADER_BYTES);
    file.by_ref()
        .take(PNG_HEADER_BYTES as u64)
        .read_to_end(&mut header)
        .ok()?;
    png_size(&header)
}

/// Re-runs the sheet rules against the header size (the bytes themselves are
/// validated again on install).
fn check_sheet_size(
    width: u32,
    height: u32,
    manifest: &PetManifest,
) -> std::result::Result<(), String> {
    if manifest.frame_width == 0 || manifest.frame_height == 0 {
        return Err("frame size must be positive".into());
    }
    if !width.is_multiple_of(manifest.frame_width) || !height.is_multiple_of(manifest.frame_height)
    {
        return Err(format!(
            "sheet {width}x{height} is not a multiple of {}x{}",
            manifest.frame_width, manifest.frame_height
        ));
    }
    if manifest.required_rows() > height / manifest.frame_height
        || manifest.required_columns() > width / manifest.frame_width
    {
        return Err("sheet is too small for the declared animations".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{PetFrames, PetWindow};
    use std::collections::BTreeMap;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes
    }

    fn pet_manifest(id: &str) -> PetManifest {
        PetManifest {
            id: id.into(),
            name: "大肥鱼".into(),
            author: "navysummer".into(),
            description: "空闲时摇尾巴".into(),
            sheet: "sheet.png".into(),
            frame_width: 64,
            frame_height: 64,
            window: PetWindow::default(),
            states: BTreeMap::from([(
                "idle".to_owned(),
                PetFrames {
                    row: 0,
                    frames: 4,
                    fps: 6,
                    looping: true,
                },
            )]),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-market-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write_theme(root: &Path, kernel: &str, id: &str) {
        let dir = root.join(kernel).join("themes").join(id);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let mut spec = crate::builtin_theme();
        spec.id = id.into();
        spec.name = format!("{id}-name");
        spec.author = "someone".into();
        crate::write_toml_atomic(&dir.join("theme.toml"), &spec).expect("write");
    }

    fn write_pet(root: &Path, kernel: &str, id: &str, width: u32) {
        let dir = root.join(kernel).join("pets").join(id);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("sheet.png"), png(width, 64)).expect("sheet");
        crate::write_toml_atomic(&dir.join("pet.toml"), &pet_manifest(id)).expect("write");
    }

    #[test]
    fn scans_themes_and_pets() {
        let root = temp_dir("scan");
        write_theme(&root, "pi", "ocean");
        write_pet(&root, "pi", "dafish", 256);
        let store = FsMarketStore::new(root.clone());
        let items = store.scan("pi").expect("scan");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, MarketKind::Theme);
        assert_eq!(items[0].id, "ocean");
        assert_eq!(items[0].author_or_id(), "someone");
        assert_eq!(items[1].kind, MarketKind::Pet);
        assert_eq!(items[1].name, "大肥鱼");
        assert!(items.iter().all(|item| !item.installed));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn invalid_packs_are_skipped() {
        let root = temp_dir("invalid");
        write_theme(&root, "pi", "ok");
        write_pet(&root, "pi", "tiny", 64); // one column, needs four
        // Manifest whose id disagrees with the folder.
        let dir = root.join("pi").join("themes").join("mismatch");
        std::fs::create_dir_all(&dir).expect("mkdir");
        crate::write_toml_atomic(&dir.join("theme.toml"), &crate::builtin_theme()).expect("write");

        let items = FsMarketStore::new(root.clone()).scan("pi").expect("scan");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "ok");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn catalogs_are_isolated_per_kernel() {
        let root = temp_dir("isolation");
        write_theme(&root, "pi", "pi-theme");
        write_theme(&root, "claude-code", "claude-theme");
        let store = FsMarketStore::new(root.clone());

        let pi = store.scan("pi").expect("scan pi");
        assert_eq!(
            pi.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            ["pi-theme"]
        );
        let claude = store.scan("claude-code").expect("scan claude");
        assert_eq!(
            claude
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["claude-theme"]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pi_still_reads_the_legacy_root_layout() {
        let root = temp_dir("legacy");
        let dir = root.join("themes").join("old-theme");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let mut spec = crate::builtin_theme();
        spec.id = "old-theme".into();
        spec.name = "old".into();
        crate::write_toml_atomic(&dir.join("theme.toml"), &spec).expect("write");

        let store = FsMarketStore::new(root.clone());
        let items = store.scan("pi").expect("scan");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "old-theme");
        assert_eq!(store.scan("codex").expect("scan codex"), Vec::new());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_catalog_is_empty() {
        let store = FsMarketStore::new(temp_dir("missing"));
        assert_eq!(store.scan("pi").expect("scan"), Vec::new());
        assert!(store.root().to_string_lossy().contains("missing"));
        assert!(store.kernel_root("claude-code").ends_with("claude-code"));
    }
}
