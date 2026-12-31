//! Resource-market use cases: list the local catalog and install from it.
//!
//! Installation reuses the theme/pet import path, so a market install is the
//! same operation as importing a folder by hand (validate → atomic write →
//! activate) and inherits the built-in-id protection.

use std::path::PathBuf;
use std::sync::Arc;

use ah_domain::{MarketItem, MarketKind, Result};
use ah_ports::MarketStore;

use crate::{PetService, ThemeService};

pub struct MarketService {
    store: Arc<dyn MarketStore>,
    themes: Arc<ThemeService>,
    pets: Arc<PetService>,
}

impl MarketService {
    #[must_use]
    pub fn new(
        store: Arc<dyn MarketStore>,
        themes: Arc<ThemeService>,
        pets: Arc<PetService>,
    ) -> Self {
        Self {
            store,
            themes,
            pets,
        }
    }

    /// Base catalog folder (all kernels live under it).
    #[must_use]
    pub fn base_root(&self) -> PathBuf {
        self.store.root().to_path_buf()
    }

    /// Catalog folder of `kernel`, shown in the UI ("drop packs here").
    #[must_use]
    pub fn root(&self, kernel: &str) -> PathBuf {
        self.store.kernel_root(kernel)
    }

    /// Capability profile of `kernel` (official entry, checklist).
    #[must_use]
    pub fn capabilities(&self, kernel: &str) -> ah_domain::KernelCapabilities {
        ah_domain::capabilities_for(kernel)
    }

    /// Catalog entries of `kernel` with their installed flag filled in.
    #[must_use]
    pub fn list(&self, kernel: &str) -> Vec<MarketItem> {
        let mut items = self.store.scan(kernel).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "resource catalog unavailable");
            Vec::new()
        });
        let installed_themes: Vec<String> =
            self.themes.list().into_iter().map(|spec| spec.id).collect();
        let installed_pets: Vec<String> = self
            .pets
            .list()
            .into_iter()
            .map(|pack| pack.manifest.id)
            .collect();
        for item in &mut items {
            item.installed = match item.kind {
                MarketKind::Theme => installed_themes.contains(&item.id),
                MarketKind::Pet => installed_pets.contains(&item.id),
                MarketKind::Skin => true,
            };
        }
        items.extend(ah_domain::builtin_skins().into_iter().map(|s| MarketItem {
            kind: MarketKind::Skin,
            id: s.id,
            name: s.name,
            author: "内置".to_owned(),
            description: s.description,
            dir: PathBuf::new(),
            installed: true,
        }));
        items
    }

    /// Everything currently installed (themes and pets), regardless of
    /// whether it is still in the catalog — the "已安装" tab lists these.
    #[must_use]
    pub fn installed(&self) -> Vec<MarketItem> {
        let mut items: Vec<MarketItem> = self
            .themes
            .list()
            .into_iter()
            .map(|spec| MarketItem {
                kind: MarketKind::Theme,
                id: spec.id,
                name: spec.name,
                author: spec.author,
                description: spec.description,
                dir: PathBuf::new(),
                installed: true,
            })
            .collect();
        items.extend(self.pets.list().into_iter().map(|pack| MarketItem {
            kind: MarketKind::Pet,
            id: pack.manifest.id,
            name: pack.manifest.name,
            author: pack.manifest.author,
            description: pack.manifest.description,
            dir: pack.dir,
            installed: true,
        }));
        items.extend(ah_domain::builtin_skins().into_iter().map(|s| MarketItem {
            kind: MarketKind::Skin,
            id: s.id,
            name: s.name,
            author: "内置".to_owned(),
            description: s.description,
            dir: PathBuf::new(),
            installed: true,
        }));
        items.sort_by(|a, b| {
            let kind = |kind: MarketKind| u8::from(kind == MarketKind::Pet);
            kind(a.kind)
                .cmp(&kind(b.kind))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    /// Removes an installed pack; built-in themes refuse (see `ThemeStore`).
    pub fn uninstall(&self, kind: MarketKind, id: &str) -> Result<String> {
        match kind {
            MarketKind::Theme => self.themes.remove(id).map(|()| id.to_owned()),
            MarketKind::Pet => self.pets.remove(id).map(|()| id.to_owned()),
            MarketKind::Skin => Ok(id.to_owned()),
        }
    }

    /// Installs (and activates) one catalog entry, returning its display name.
    pub fn install(&self, item: &MarketItem) -> Result<String> {
        match item.kind {
            MarketKind::Theme => self.themes.import_dir(&item.dir).map(|spec| spec.name),
            MarketKind::Pet => self
                .pets
                .import_dir(&item.dir)
                .map(|pack| pack.manifest.name),
            MarketKind::Skin => Ok(item.name.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{
        PetFrames, PetManifest, PetPack, PetWindow, ThemeAccent, ThemeColors, ThemeModes,
        ThemeRadius, ThemeSpec,
    };
    use ah_ports::{PetStore, ThemeStore, UiSettingsStore};
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Mutex;

    fn colors() -> ThemeColors {
        ThemeColors {
            background: "#f4f3f6".into(),
            panel: "#ffffff".into(),
            panel_raised: "#f7f6f9".into(),
            border: "#e6e4ea".into(),
            text: "#26242a".into(),
            text_dim: "#86838f".into(),
            success: "#3d7a4e".into(),
            warning: "#8f6614".into(),
            danger: "#a33a30".into(),
            nav_active: "#efe9f1".into(),
            code_bg: "#f6f4f8".into(),
            code_fg: "#3a373f".into(),
            icon: String::new(),
            icon_active: String::new(),
            scrim: String::new(),
            shadow: String::new(),
            glow_screen: String::new(),
        }
    }

    fn theme_spec(id: &str) -> ThemeSpec {
        ThemeSpec {
            id: id.into(),
            name: format!("{id}-name"),
            author: String::new(),
            description: String::new(),
            colors: ThemeModes {
                light: colors(),
                dark: colors(),
            },
            accents: vec![ThemeAccent {
                name: "a".into(),
                light: "#6f5d78".into(),
                light_soft: "#ede6ef".into(),
                dark: "#b9a6c4".into(),
                dark_soft: "#3a3440".into(),
            }],
            radius: ThemeRadius::default(),
            fonts: None,
        }
    }

    fn pet_pack(id: &str) -> PetPack {
        PetPack {
            manifest: PetManifest {
                id: id.into(),
                name: format!("{id}-name"),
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
    struct FakeThemes {
        packs: Mutex<Vec<ThemeSpec>>,
    }

    impl ThemeStore for FakeThemes {
        fn list(&self) -> Result<Vec<ThemeSpec>> {
            Ok(self.packs.lock().expect("lock").clone())
        }

        fn find(&self, id: &str) -> Result<Option<ThemeSpec>> {
            Ok(self
                .packs
                .lock()
                .expect("lock")
                .iter()
                .find(|spec| spec.id == id)
                .cloned())
        }

        fn install(&self, spec: &ThemeSpec) -> Result<()> {
            self.packs.lock().expect("lock").push(spec.clone());
            Ok(())
        }

        fn remove(&self, id: &str) -> Result<()> {
            self.packs
                .lock()
                .expect("lock")
                .retain(|spec| spec.id != id);
            Ok(())
        }

        fn import_dir(&self, dir: &Path) -> Result<ThemeSpec> {
            let spec = theme_spec(dir.file_name().expect("name").to_str().expect("utf8"));
            self.install(&spec)?;
            Ok(spec)
        }
    }

    #[derive(Default)]
    struct FakePets {
        packs: Mutex<Vec<PetPack>>,
    }

    impl PetStore for FakePets {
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
            self.packs.lock().expect("lock").push(pack.clone());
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
            let pack = pet_pack(dir.file_name().expect("name").to_str().expect("utf8"));
            self.install(&pack)?;
            Ok(pack)
        }
    }

    #[derive(Default)]
    struct FakeSettings;

    impl UiSettingsStore for FakeSettings {
        fn language(&self) -> String {
            "zh".into()
        }

        fn set_language(&self, _language: &str) -> Result<()> {
            Ok(())
        }
    }

    struct FakeCatalog {
        root: PathBuf,
        items: Vec<MarketItem>,
    }

    impl MarketStore for FakeCatalog {
        fn root(&self) -> &Path {
            &self.root
        }

        fn kernel_root(&self, kernel: &str) -> PathBuf {
            self.root.join(kernel)
        }

        fn scan(&self, _kernel: &str) -> Result<Vec<MarketItem>> {
            Ok(self.items.clone())
        }
    }

    fn service(catalog: Vec<MarketItem>) -> MarketService {
        let settings: Arc<dyn UiSettingsStore> = Arc::new(FakeSettings);
        let themes = Arc::new(ThemeService::new(
            Arc::new(FakeThemes::default()),
            Arc::clone(&settings),
            theme_spec("plum"),
        ));
        let pets = Arc::new(PetService::new(
            Arc::new(FakePets::default()),
            Arc::clone(&settings),
        ));
        MarketService::new(
            Arc::new(FakeCatalog {
                root: PathBuf::from("/market"),
                items: catalog,
            }),
            themes,
            pets,
        )
    }

    fn item(kind: MarketKind, id: &str) -> MarketItem {
        MarketItem {
            kind,
            id: id.into(),
            name: format!("{id}-name"),
            author: String::new(),
            description: String::new(),
            dir: PathBuf::from("/market").join(id),
            installed: false,
        }
    }

    #[test]
    fn list_marks_installed_entries() {
        let service = service(vec![
            item(MarketKind::Theme, "ocean"),
            item(MarketKind::Pet, "dafish"),
        ]);
        assert_eq!(service.root("pi"), PathBuf::from("/market/pi"));
        assert_eq!(service.capabilities("pi").official_market, "https://pi.dev");
        let listed = service.list("pi");
        assert!(listed.iter().all(|entry| !entry.installed));

        service.install(&listed[0]).expect("install theme");
        let listed = service.list("pi");
        assert!(listed[0].installed, "theme is installed now");
        assert!(!listed[1].installed);
    }

    #[test]
    fn install_activates_the_pack_and_returns_its_name() {
        let service = service(vec![item(MarketKind::Pet, "dafish")]);
        let listed = service.list("pi");
        let name = service.install(&listed[0]).expect("install pet");
        assert_eq!(name, "dafish-name");
        assert!(service.list("pi")[0].installed);
    }

    #[test]
    fn installed_lists_both_stores_and_uninstall_removes() {
        let service = service(vec![item(MarketKind::Theme, "ocean")]);
        service
            .install(&service.list("pi")[0])
            .expect("install theme");
        let installed = service.installed();
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].kind, MarketKind::Theme);
        assert!(installed[0].installed);

        service
            .uninstall(MarketKind::Theme, "ocean")
            .expect("uninstall");
        assert_eq!(service.installed(), Vec::new());
        assert!(!service.list("pi")[0].installed);
    }

    #[test]
    fn empty_catalog_lists_nothing() {
        let service = service(Vec::new());
        assert_eq!(service.list("codex"), Vec::new());
    }
}
