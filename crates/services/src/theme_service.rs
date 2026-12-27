//! Theme use cases: which pack is active, install, switch, delete.
//!
//! The store owns the files; this layer owns the "one active pack" rule,
//! persisted in `settings.toml` (`theme_pack`) and always falling back to the
//! built-in pack so the UI can never end up with no tokens at all.

use std::path::Path;
use std::sync::Arc;

use ah_domain::{Error, Result, ThemeSpec};
use ah_ports::{ThemeStore, UiSettingsStore};

pub struct ThemeService {
    store: Arc<dyn ThemeStore>,
    settings: Arc<dyn UiSettingsStore>,
    builtin: ThemeSpec,
}

impl ThemeService {
    #[must_use]
    pub fn new(
        store: Arc<dyn ThemeStore>,
        settings: Arc<dyn UiSettingsStore>,
        builtin: ThemeSpec,
    ) -> Self {
        Self {
            store,
            settings,
            builtin,
        }
    }

    /// Id of the pack the user picked; the built-in id when unset.
    #[must_use]
    pub fn selected_id(&self) -> String {
        let id = self.settings.theme_pack();
        let id = id.trim();
        if id.is_empty() {
            self.builtin.id.clone()
        } else {
            id.to_owned()
        }
    }

    /// The active pack; falls back to the built-in when the selected one was
    /// deleted or failed to load.
    #[must_use]
    pub fn active(&self) -> ThemeSpec {
        let id = self.selected_id();
        self.store
            .find(&id)
            .ok()
            .flatten()
            .unwrap_or_else(|| self.builtin.clone())
    }

    /// Every installed pack (built-ins included).
    #[must_use]
    pub fn list(&self) -> Vec<ThemeSpec> {
        self.store.list().unwrap_or_else(|e| {
            tracing::warn!(error = %e, "theme list unavailable; showing the built-in pack");
            vec![self.builtin.clone()]
        })
    }

    /// Activates an installed pack and persists the choice.
    pub fn select(&self, id: &str) -> Result<()> {
        if self.store.find(id)?.is_none() {
            return Err(Error::Storage(format!("主题 `{id}` 未安装")));
        }
        self.settings.set_theme_pack(id)
    }

    /// Imports a pack folder and activates it (import is an explicit "use it").
    pub fn import_dir(&self, dir: &Path) -> Result<ThemeSpec> {
        let spec = self.store.import_dir(dir)?;
        self.settings.set_theme_pack(&spec.id)?;
        Ok(spec)
    }

    /// Deletes an installed pack; the selection returns to the built-in when
    /// the removed pack was active.
    pub fn remove(&self, id: &str) -> Result<()> {
        self.store.remove(id)?;
        if self.settings.theme_pack().trim() == id {
            self.settings.set_theme_pack(&self.builtin.id)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{ThemeAccent, ThemeColors, ThemeFonts, ThemeModes, ThemeRadius};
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

    fn spec(id: &str) -> ThemeSpec {
        ThemeSpec {
            id: id.into(),
            name: id.into(),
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
            fonts: Some(ThemeFonts::default()),
        }
    }

    #[derive(Default)]
    struct FakeStore {
        packs: Mutex<Vec<ThemeSpec>>,
    }

    impl ThemeStore for FakeStore {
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
            let mut packs = self.packs.lock().expect("lock");
            packs.retain(|existing| existing.id != spec.id);
            packs.push(spec.clone());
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
            let spec = spec(&dir.to_string_lossy());
            self.install(&spec)?;
            Ok(spec)
        }
    }

    #[derive(Default)]
    struct FakeSettings {
        theme_pack: Mutex<String>,
    }

    impl UiSettingsStore for FakeSettings {
        fn language(&self) -> String {
            "zh".into()
        }

        fn set_language(&self, _language: &str) -> Result<()> {
            Ok(())
        }

        fn theme_pack(&self) -> String {
            self.theme_pack.lock().expect("lock").clone()
        }

        fn set_theme_pack(&self, id: &str) -> Result<()> {
            *self.theme_pack.lock().expect("lock") = id.to_owned();
            Ok(())
        }
    }

    #[test]
    fn active_falls_back_to_the_builtin() {
        let service = ThemeService::new(
            Arc::new(FakeStore::default()),
            Arc::new(FakeSettings::default()),
            spec("plum"),
        );
        assert_eq!(service.selected_id(), "plum");
        assert_eq!(service.active().id, "plum");

        service.settings.set_theme_pack("gone").expect("set");
        assert_eq!(service.active().id, "plum", "missing pack falls back");
    }

    #[test]
    fn select_requires_an_installed_pack() {
        let store = Arc::new(FakeStore::default());
        store.install(&spec("ink")).expect("install");
        let service = ThemeService::new(store, Arc::new(FakeSettings::default()), spec("plum"));
        service.select("ink").expect("select");
        assert_eq!(service.active().id, "ink");
        assert!(service.select("nope").is_err());
    }

    #[test]
    fn removing_the_active_pack_resets_to_the_builtin() {
        let store = Arc::new(FakeStore::default());
        store.install(&spec("ink")).expect("install");
        let service = ThemeService::new(store, Arc::new(FakeSettings::default()), spec("plum"));
        service.select("ink").expect("select");
        service.remove("ink").expect("remove");
        assert_eq!(service.selected_id(), "plum");
        assert_eq!(service.active().id, "plum");
    }

    #[test]
    fn import_activates_the_new_pack() {
        let service = ThemeService::new(
            Arc::new(FakeStore::default()),
            Arc::new(FakeSettings::default()),
            spec("plum"),
        );
        let imported = service
            .import_dir(Path::new("/tmp/my-theme"))
            .expect("import");
        assert_eq!(service.active().id, imported.id);
    }
}
