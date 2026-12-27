//! Desktop-pet use cases: install from a folder, pick the active pack, delete.
//!
//! The selected pack id lives in `settings.toml` (`pet_pack`); an id whose
//! pack is gone simply reports "no pet" instead of erroring, so deleting a
//! pack never leaves the app in a broken state.

use std::path::Path;
use std::sync::Arc;

use ah_domain::{Error, PetPack, Result};
use ah_ports::{PetStore, UiSettingsStore};

pub struct PetService {
    store: Arc<dyn PetStore>,
    settings: Arc<dyn UiSettingsStore>,
}

impl PetService {
    #[must_use]
    pub fn new(store: Arc<dyn PetStore>, settings: Arc<dyn UiSettingsStore>) -> Self {
        Self { store, settings }
    }

    /// Every installed pack.
    #[must_use]
    pub fn list(&self) -> Vec<PetPack> {
        self.store.list().unwrap_or_else(|e| {
            tracing::warn!(error = %e, "pet pack list unavailable");
            Vec::new()
        })
    }

    /// Id of the active pack, only when it is still installed.
    #[must_use]
    pub fn selected(&self) -> Option<String> {
        let id = self.settings.pet_pack();
        let id = id.trim();
        if id.is_empty() {
            return None;
        }
        self.store
            .find(id)
            .ok()
            .flatten()
            .map(|pack| pack.manifest.id)
    }

    /// The active pack itself.
    #[must_use]
    pub fn active(&self) -> Option<PetPack> {
        let id = self.selected()?;
        self.store.find(&id).ok().flatten()
    }

    /// Activates an installed pack and persists the choice.
    pub fn select(&self, id: &str) -> Result<()> {
        if self.store.find(id)?.is_none() {
            return Err(Error::Storage(format!("桌宠 `{id}` 未安装")));
        }
        self.settings.set_pet_pack(id)
    }

    /// Imports a pack folder and activates it.
    pub fn import_dir(&self, dir: &Path) -> Result<PetPack> {
        let pack = self.store.import_dir(dir)?;
        self.settings.set_pet_pack(&pack.manifest.id)?;
        Ok(pack)
    }

    /// Deletes an installed pack; clears the selection when it was active.
    pub fn remove(&self, id: &str) -> Result<()> {
        self.store.remove(id)?;
        if self.settings.pet_pack().trim() == id {
            self.settings.set_pet_pack("")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{PetFrames, PetManifest, PetWindow};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::Mutex;

    fn pack(id: &str) -> PetPack {
        PetPack {
            manifest: PetManifest {
                id: id.into(),
                name: id.into(),
                author: String::new(),
                description: String::new(),
                sheet: "sheet.png".into(),
                frame_width: 64,
                frame_height: 64,
                window: PetWindow::default(),
                states: BTreeMap::from([(
                    "idle".to_owned(),
                    PetFrames {
                        row: 0,
                        frames: 1,
                        fps: 6,
                        looping: true,
                    },
                )]),
            },
            dir: PathBuf::from(format!("/pets/{id}")),
            sheet: PathBuf::from(format!("/pets/{id}/sheet.png")),
            preview: None,
        }
    }

    #[derive(Default)]
    struct FakeStore {
        packs: Mutex<Vec<PetPack>>,
    }

    impl PetStore for FakeStore {
        fn list(&self) -> Result<Vec<PetPack>> {
            Ok(self.packs.lock().expect("lock").clone())
        }

        fn find(&self, id: &str) -> Result<Option<PetPack>> {
            Ok(self
                .packs
                .lock()
                .expect("lock")
                .iter()
                .find(|pack| pack.manifest.id == id)
                .cloned())
        }

        fn install(&self, pack: &PetPack) -> Result<()> {
            let mut packs = self.packs.lock().expect("lock");
            packs.retain(|existing| existing.manifest.id != pack.manifest.id);
            packs.push(pack.clone());
            Ok(())
        }

        fn remove(&self, id: &str) -> Result<()> {
            self.packs
                .lock()
                .expect("lock")
                .retain(|pack| pack.manifest.id != id);
            Ok(())
        }

        fn import_dir(&self, dir: &Path) -> Result<PetPack> {
            let pack = pack(&dir.to_string_lossy());
            self.install(&pack)?;
            Ok(pack)
        }
    }

    #[derive(Default)]
    struct FakeSettings {
        pet_pack: Mutex<String>,
    }

    impl UiSettingsStore for FakeSettings {
        fn language(&self) -> String {
            "zh".into()
        }

        fn set_language(&self, _language: &str) -> Result<()> {
            Ok(())
        }

        fn pet_pack(&self) -> String {
            self.pet_pack.lock().expect("lock").clone()
        }

        fn set_pet_pack(&self, id: &str) -> Result<()> {
            *self.pet_pack.lock().expect("lock") = id.to_owned();
            Ok(())
        }
    }

    #[test]
    fn select_import_and_remove() {
        let store = Arc::new(FakeStore::default());
        store.install(&pack("dafish")).expect("install");
        let service = PetService::new(store, Arc::new(FakeSettings::default()));

        assert_eq!(service.selected(), None);
        service.select("dafish").expect("select");
        assert_eq!(service.selected().as_deref(), Some("dafish"));
        assert_eq!(
            service.active().map(|p| p.manifest.name),
            Some("dafish".into())
        );

        service.remove("dafish").expect("remove");
        assert_eq!(service.selected(), None);
    }

    #[test]
    fn selecting_a_missing_pack_fails() {
        let service = PetService::new(
            Arc::new(FakeStore::default()),
            Arc::new(FakeSettings::default()),
        );
        assert!(service.select("nope").is_err());
    }

    #[test]
    fn import_activates_the_pack() {
        let service = PetService::new(
            Arc::new(FakeStore::default()),
            Arc::new(FakeSettings::default()),
        );
        let imported = service.import_dir(Path::new("dafish")).expect("import");
        assert_eq!(service.selected(), Some(imported.manifest.id));
    }
}
