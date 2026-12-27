//! Desktop-pet pack store: `pets/<id>/pet.toml` + the sprite sheet.
//!
//! Import copies the manifest and images into the store (atomic write, `.bak`
//! backup) after validating both, so a pack folder can never execute code or
//! point outside itself (docs/ui-spec.md §3).

use std::path::{Path, PathBuf};

use ah_domain::{PetManifest, PetPack, Result, is_valid_pet_id, validate_manifest, validate_sheet};
use ah_ports::PetStore;

use crate::fs_util::{atomic_write_with_backup, read_toml, write_toml_atomic};

/// Optional preview image shown in the pack list (falls back to the sheet).
pub const PREVIEW_FILE: &str = "preview.png";

fn storage(message: impl std::fmt::Display) -> ah_domain::Error {
    ah_domain::Error::Storage(message.to_string())
}

pub struct FsPetStore {
    dir: PathBuf,
}

impl FsPetStore {
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn pack_dir(&self, id: &str) -> PathBuf {
        self.dir.join(id)
    }

    fn manifest_path(&self, id: &str) -> PathBuf {
        self.pack_dir(id).join("pet.toml")
    }

    fn read_pack(&self, id: &str) -> Option<PetPack> {
        let dir = self.pack_dir(id);
        let manifest: PetManifest = match read_toml(&self.manifest_path(id)) {
            Ok(Some(manifest)) => manifest,
            Ok(None) => return None,
            Err(e) => {
                tracing::warn!(pet = %id, error = %e, "unreadable pet pack");
                return None;
            }
        };
        if let Err(e) = validate_manifest(&manifest) {
            tracing::warn!(pet = %id, error = %e, "skipping invalid pet pack");
            return None;
        }
        if manifest.id != id {
            tracing::warn!(
                folder = %id,
                declared = %manifest.id,
                "pet pack id does not match its folder; skipping"
            );
            return None;
        }
        let sheet = dir.join(&manifest.sheet);
        if !sheet.is_file() {
            tracing::warn!(pet = %id, sheet = %sheet.display(), "pet sheet missing");
            return None;
        }
        let preview = dir.join(PREVIEW_FILE);
        Some(PetPack {
            manifest,
            dir,
            sheet,
            preview: preview.is_file().then_some(preview),
        })
    }
}

impl PetStore for FsPetStore {
    fn list(&self) -> Result<Vec<PetPack>> {
        let mut packs = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                if !entry.path().is_dir() {
                    continue;
                }
                let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                if !is_valid_pet_id(&name) {
                    continue;
                }
                if let Some(pack) = self.read_pack(&name) {
                    packs.push(pack);
                }
            }
        }
        packs.sort_by(|a, b| {
            a.manifest
                .name
                .cmp(&b.manifest.name)
                .then_with(|| a.manifest.id.cmp(&b.manifest.id))
        });
        Ok(packs)
    }

    fn find(&self, id: &str) -> Result<Option<PetPack>> {
        if !is_valid_pet_id(id) {
            return Ok(None);
        }
        Ok(self.read_pack(id))
    }

    fn install(&self, pack: &PetPack) -> Result<()> {
        validate_manifest(&pack.manifest).map_err(storage)?;
        let bytes = std::fs::read(&pack.sheet)
            .map_err(|e| storage(format!("reading pet sheet {}: {e}", pack.sheet.display())))?;
        validate_sheet(&bytes, &pack.manifest).map_err(storage)?;

        let dir = self.pack_dir(&pack.manifest.id);
        std::fs::create_dir_all(&dir)
            .map_err(|e| storage(format!("creating pet dir {}: {e}", dir.display())))?;
        atomic_write_with_backup(&dir.join(&pack.manifest.sheet), &bytes)
            .map_err(|e| storage(format!("writing pet sheet: {e}")))?;
        if let Some(preview) = &pack.preview {
            let preview_bytes = std::fs::read(preview)
                .map_err(|e| storage(format!("reading preview {}: {e}", preview.display())))?;
            atomic_write_with_backup(&dir.join(PREVIEW_FILE), &preview_bytes)
                .map_err(|e| storage(format!("writing pet preview: {e}")))?;
        }
        write_toml_atomic(&self.manifest_path(&pack.manifest.id), &pack.manifest)
            .map_err(|e| storage(format!("writing pet manifest: {e}")))
    }

    fn remove(&self, id: &str) -> Result<()> {
        if !is_valid_pet_id(id) {
            return Err(storage(format!("invalid pet id `{id}`")));
        }
        let dir = self.pack_dir(id);
        if dir.is_dir() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| storage(format!("removing pet `{id}`: {e}")))?;
        }
        Ok(())
    }

    fn import_dir(&self, dir: &Path) -> Result<PetPack> {
        let folder = if dir.is_dir() {
            dir
        } else {
            dir.parent().unwrap_or(dir)
        };
        let manifest_path = folder.join("pet.toml");
        let Some(manifest) = read_toml::<PetManifest>(&manifest_path).map_err(storage)? else {
            return Err(storage(format!(
                "`{}` has no pet.toml; a pack is a folder with pet.toml and its sheet",
                folder.display()
            )));
        };
        validate_manifest(&manifest).map_err(storage)?;
        let sheet = folder.join(&manifest.sheet);
        let bytes = std::fs::read(&sheet)
            .map_err(|e| storage(format!("reading pet sheet {}: {e}", sheet.display())))?;
        validate_sheet(&bytes, &manifest).map_err(storage)?;
        let preview = folder.join(PREVIEW_FILE);
        let pack = PetPack {
            manifest,
            dir: folder.to_path_buf(),
            sheet,
            preview: preview.is_file().then_some(preview),
        };
        self.install(&pack)?;
        self.read_pack(&pack.manifest.id)
            .ok_or_else(|| storage("installed pet pack disappeared"))
    }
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

    fn manifest(id: &str) -> PetManifest {
        PetManifest {
            id: id.to_owned(),
            name: "大肥鱼".to_owned(),
            author: "navysummer".to_owned(),
            description: String::new(),
            sheet: "sheet.png".to_owned(),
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
        let dir = std::env::temp_dir().join(format!("ah-pets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Writes a pack folder the user would hand to "import".
    fn pack_folder(root: &Path, id: &str, width: u32) -> PathBuf {
        let folder = root.join("incoming").join(id);
        std::fs::create_dir_all(&folder).expect("mkdir");
        std::fs::write(folder.join("sheet.png"), png(width, 64)).expect("sheet");
        write_toml_atomic(&folder.join("pet.toml"), &manifest(id)).expect("manifest");
        folder
    }

    #[test]
    fn import_list_select_and_remove() {
        let root = temp_dir("import");
        let store = FsPetStore::new(root.join("pets"));
        let folder = pack_folder(&root, "dafish", 256);

        let pack = store.import_dir(&folder).expect("import");
        assert_eq!(pack.manifest.id, "dafish");
        assert!(pack.sheet.is_file());

        let listed = store.list().expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].manifest.name, "大肥鱼");

        store.remove("dafish").expect("remove");
        assert_eq!(store.list().expect("list"), Vec::new());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn import_rejects_bad_sheets_and_hostile_ids() {
        let root = temp_dir("reject");
        let store = FsPetStore::new(root.join("pets"));

        let too_small = pack_folder(&root, "tiny", 64);
        assert!(
            store.import_dir(&too_small).is_err(),
            "1 column for 4 frames"
        );

        let hostile = root.join("incoming").join("hostile");
        std::fs::create_dir_all(&hostile).expect("mkdir");
        std::fs::write(hostile.join("sheet.png"), png(256, 64)).expect("sheet");
        let mut bad = manifest("dafish");
        bad.id = "../escape".into();
        write_toml_atomic(&hostile.join("pet.toml"), &bad).expect("manifest");
        assert!(store.import_dir(&hostile).is_err());

        assert_eq!(store.list().expect("list"), Vec::new());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_folder_is_reported() {
        let root = temp_dir("missing");
        let store = FsPetStore::new(root.join("pets"));
        let error = store.import_dir(&root.join("nope")).expect_err("must fail");
        assert!(error.to_string().contains("pet.toml"), "{error}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
