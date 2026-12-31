//! Theme pack store: `themes/<id>/theme.toml` under the app config root.
//!
//! Built-in packs are shipped in code and materialised on first run so the
//! user can read/copy them; they are re-created when missing and can never
//! be deleted or overwritten through the import path (ADR-0007).

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use ah_domain::{
    Result, ThemeAccent, ThemeColors, ThemeFonts, ThemeMode, ThemeModes, ThemeRadius, ThemeSpec,
    is_valid_pack_id, validate_theme,
};
use ah_ports::ThemeStore;

use crate::fs_util::{read_toml, write_toml_atomic};

/// Id of the default pack (docs/ui-spec.md §2.1: soft light plum).
pub const DEFAULT_THEME_ID: &str = "plum";

// One positional argument per colour token keeps the built-in packs below
// readable as tables (twelve values, one per token, in `ThemeColors` order).
#[allow(clippy::too_many_arguments, clippy::similar_names)]
fn colors(
    background: &str,
    panel: &str,
    panel_raised: &str,
    border: &str,
    text: &str,
    text_dim: &str,
    success: &str,
    warning: &str,
    danger: &str,
    nav_active: &str,
    code_bg: &str,
    code_fg: &str,
) -> ThemeColors {
    ThemeColors {
        background: background.into(),
        panel: panel.into(),
        panel_raised: panel_raised.into(),
        border: border.into(),
        text: text.into(),
        text_dim: text_dim.into(),
        success: success.into(),
        warning: warning.into(),
        danger: danger.into(),
        nav_active: nav_active.into(),
        code_bg: code_bg.into(),
        code_fg: code_fg.into(),
        // Filled by `with_icons`; empty means "derive from text_dim/accent".
        icon: String::new(),
        icon_active: String::new(),
        scrim: String::new(),
        shadow: String::new(),
        glow_screen: String::new(),
    }
}

/// Adds the optional icon tokens to a colour table (docs/ui-spec.md §2.2).
fn with_icons(
    mut colors: ThemeColors,
    icon: &str,
    icon_active: &str,
    glow_screen: &str,
) -> ThemeColors {
    icon.clone_into(&mut colors.icon);
    icon_active.clone_into(&mut colors.icon_active);
    glow_screen.clone_into(&mut colors.glow_screen);
    colors
}

fn accent(name: &str, light: &str, light_soft: &str, dark: &str, dark_soft: &str) -> ThemeAccent {
    ThemeAccent {
        name: name.into(),
        light: light.into(),
        light_soft: light_soft.into(),
        dark: dark.into(),
        dark_soft: dark_soft.into(),
    }
}

/// The five-hue accent family shared by the built-in packs.
fn plum_accents() -> Vec<ThemeAccent> {
    vec![
        accent("藕紫", "#6f5d78", "#ede6ef", "#b9a6c4", "#3a3440"),
        accent("蓝", "#3b6ea5", "#e3ebf5", "#86b4e0", "#26374a"),
        accent("绿", "#3f7d5a", "#e3f0e7", "#86c8a2", "#22362b"),
        accent("橙", "#a86a3c", "#f6ebe1", "#e0a878", "#3d2e21"),
        accent("玫红", "#9c5570", "#f4e6ec", "#dba0b6", "#3b2830"),
        accent("青", "#3e8a7a", "#e0f0ec", "#82c5b4", "#22342f"),
        accent("靛蓝", "#5a5fae", "#e6e6f5", "#9ea4e0", "#2a2c45"),
        accent("棕", "#8a6a4f", "#f0e8e0", "#c9a887", "#382e24"),
    ]
}

/// Soft light pack with a plum accent (the app default).
fn plum() -> ThemeSpec {
    ThemeSpec {
        id: DEFAULT_THEME_ID.to_owned(),
        name: "藕紫".to_owned(),
        author: "agent-harness".to_owned(),
        description: "柔和浅色的默认主题：白卡片、细边框、柔紫强调色。".to_owned(),
        colors: ThemeModes {
            light: with_icons(
                colors(
                    "#f4f3f6", "#ffffff", "#f7f6f9", "#e6e4ea", "#26242a", "#86838f", "#3d7a4e",
                    "#8f6614", "#a33a30", "#efe9f1", "#f6f4f8", "#3a373f",
                ),
                "#86838f",
                "#6f5d78",
                "#f3e8ee",
            ),
            dark: with_icons(
                colors(
                    "#1e1c22", "#26232b", "#2d2a33", "#3a3640", "#ece9f0", "#a09ba8", "#6fbf8a",
                    "#e0b25c", "#e08b80", "#332f3a", "#221f27", "#ddd8e4",
                ),
                "#a09ba8",
                "#b9a6c4",
                "#2a1f28",
            ),
        },
        accents: plum_accents(),
        radius: ThemeRadius::default(),
        fonts: None,
    }
}

/// Warm "ink paper" pack: serif headings, gold accent.
fn ink() -> ThemeSpec {
    ThemeSpec {
        id: "ink".to_owned(),
        name: "墨金".to_owned(),
        author: "agent-harness".to_owned(),
        description: "宣纸底色配墨金强调色，标题使用衬线字体。".to_owned(),
        colors: ThemeModes {
            light: with_icons(
                colors(
                    "#f3ede1", "#fffaf0", "#f7f1e5", "#e2d8c3", "#2e2a22", "#857c6b", "#4a7c59",
                    "#a97a1f", "#a33a30", "#efe5d2", "#f6efe1", "#3a3227",
                ),
                "#857c6b",
                "#a8842f",
                "#f1e3c8",
            ),
            dark: with_icons(
                colors(
                    "#1b1915", "#24211b", "#2c2820", "#3d382d", "#f1e9d8", "#a89e88", "#79b389",
                    "#dcb263", "#e08b80", "#332e24", "#1f1c17", "#e9e0cc",
                ),
                "#a89e88",
                "#d8b866",
                "#2c2418",
            ),
        },
        accents: vec![
            accent("墨金", "#a8842f", "#f1e6c8", "#d8b866", "#3a3222"),
            accent("青瓷", "#4c7a72", "#e2eeeb", "#8fc2b8", "#25332f"),
            accent("朱砂", "#a8402f", "#f6e3df", "#dc9384", "#3a2622"),
            accent("黛蓝", "#3d5b83", "#e4ebf4", "#8fabce", "#26313f"),
            accent("松绿", "#4f7540", "#e8f0e1", "#9cc287", "#2a3324"),
        ],
        radius: ThemeRadius {
            base: 6,
            lg: 10,
            card: 14,
        },
        fonts: Some(ThemeFonts {
            title: "Songti SC, STSong, SimSun, Noto Serif CJK SC, serif".to_owned(),
            mono: String::new(),
        }),
    }
}

/// Packs shipped with the app (order = display order).
#[must_use]
pub fn builtin_themes() -> Vec<ThemeSpec> {
    vec![plum(), ink()]
}

/// Lazily built built-in pack list, for callers that only need to read it.
pub static BUILTIN_THEMES: LazyLock<Vec<ThemeSpec>> = LazyLock::new(builtin_themes);

/// The default pack, used whenever the selected id is unknown.
#[must_use]
pub fn builtin_theme() -> ThemeSpec {
    plum()
}

/// Whether `id` names a pack the app ships (reserved: cannot be removed or
/// overwritten by an import).
#[must_use]
pub fn is_builtin_theme(id: &str) -> bool {
    BUILTIN_THEMES.iter().any(|spec| spec.id == id)
}

fn storage(message: impl std::fmt::Display) -> ah_domain::Error {
    ah_domain::Error::Storage(message.to_string())
}

pub struct FsThemeStore {
    dir: PathBuf,
}

impl FsThemeStore {
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn pack_path(&self, id: &str) -> PathBuf {
        self.dir.join(id).join("theme.toml")
    }

    /// Re-materialises every built-in pack whose on-disk copy drifts from the
    /// shipped one (idempotent). Built-ins are read-only (install/remove forbid
    /// overwriting them), so rewriting when the shipped spec changes is safe —
    /// e.g. when a build ships more accent entries than the materialised file.
    pub fn ensure_builtins(&self) {
        for spec in BUILTIN_THEMES.iter() {
            let path = self.pack_path(&spec.id);
            let synced = self
                .read_pack(&spec.id)
                .is_some_and(|existing| &existing == spec);
            if synced {
                continue;
            }
            if let Err(e) = write_toml_atomic(&path, spec) {
                tracing::warn!(theme = %spec.id, error = %e, "could not materialise built-in theme");
            }
        }
    }

    fn read_pack(&self, id: &str) -> Option<ThemeSpec> {
        match read_toml::<ThemeSpec>(&self.pack_path(id)) {
            Ok(Some(spec)) => match validate_theme(&spec) {
                Ok(()) => Some(spec),
                Err(e) => {
                    tracing::warn!(theme = %id, error = %e, "skipping invalid theme pack");
                    None
                }
            },
            Ok(None) => None,
            Err(e) => {
                tracing::warn!(theme = %id, error = %e, "unreadable theme pack");
                None
            }
        }
    }
}

impl ThemeStore for FsThemeStore {
    fn list(&self) -> Result<Vec<ThemeSpec>> {
        let mut packs: Vec<ThemeSpec> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                if !entry.path().is_dir() {
                    continue;
                }
                let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                if !is_valid_pack_id(&name) {
                    continue;
                }
                if let Some(spec) = self.read_pack(&name) {
                    packs.push(spec);
                }
            }
        }
        // Built-ins always list, even if their files were deleted by hand.
        for spec in BUILTIN_THEMES.iter() {
            if !packs.iter().any(|pack| pack.id == spec.id) {
                packs.push(spec.clone());
            }
        }
        packs.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        Ok(packs)
    }

    fn find(&self, id: &str) -> Result<Option<ThemeSpec>> {
        if !is_valid_pack_id(id) {
            return Ok(None);
        }
        if let Some(spec) = self.read_pack(id) {
            return Ok(Some(spec));
        }
        Ok(BUILTIN_THEMES.iter().find(|spec| spec.id == id).cloned())
    }

    fn install(&self, spec: &ThemeSpec) -> Result<()> {
        validate_theme(spec).map_err(storage)?;
        if is_builtin_theme(&spec.id) {
            return Err(storage(format!(
                "`{}` is a built-in theme and cannot be replaced",
                spec.id
            )));
        }
        write_toml_atomic(&self.pack_path(&spec.id), spec)
            .map_err(|e| storage(format!("writing theme `{}`: {e}", spec.id)))
    }

    fn remove(&self, id: &str) -> Result<()> {
        if !is_valid_pack_id(id) {
            return Err(storage(format!("invalid theme id `{id}`")));
        }
        if is_builtin_theme(id) {
            return Err(storage(format!(
                "`{id}` is a built-in theme and cannot be removed"
            )));
        }
        let dir = self.dir.join(id);
        if dir.is_dir() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| storage(format!("removing theme `{id}`: {e}")))?;
        }
        Ok(())
    }

    fn import_dir(&self, dir: &Path) -> Result<ThemeSpec> {
        let manifest = if dir.is_file() {
            dir.to_path_buf()
        } else {
            dir.join("theme.toml")
        };
        let Some(spec) = read_toml::<ThemeSpec>(&manifest).map_err(storage)? else {
            return Err(storage(format!(
                "`{}` is not a theme folder",
                dir.display()
            )));
        };
        validate_theme(&spec).map_err(storage)?;
        if is_builtin_theme(&spec.id) {
            return Err(storage(format!(
                "`{}` is a built-in theme id; rename the pack before importing",
                spec.id
            )));
        }
        self.install(&spec)?;
        Ok(spec)
    }
}

/// Renders the default pack for callers that need a spec before any store is
/// constructed (e.g. the theme service fallback).
#[must_use]
pub fn default_theme() -> ThemeSpec {
    plum()
}

/// `true` when the pack ships both modes (checked for the built-ins only).
#[must_use]
pub fn has_both_modes(spec: &ThemeSpec) -> bool {
    spec.colors(ThemeMode::Light) != spec.colors(ThemeMode::Dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ah-themes-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn builtins_are_valid_and_listed() {
        for spec in BUILTIN_THEMES.iter() {
            validate_theme(spec).expect("built-in packs must validate");
        }
        assert_eq!(builtin_theme().id, DEFAULT_THEME_ID);

        let dir = temp_dir("builtin");
        let store = FsThemeStore::new(dir.clone());
        store.ensure_builtins();
        let listed = store.list().expect("list");
        assert_eq!(listed.len(), BUILTIN_THEMES.len());
        assert!(store.find(DEFAULT_THEME_ID).expect("find").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_import_and_remove_round_trip() {
        let dir = temp_dir("import");
        let store = FsThemeStore::new(dir.clone());

        let mut custom = plum();
        custom.id = "custom".into();
        custom.name = "自定义".into();
        store.install(&custom).expect("install");
        assert_eq!(
            store.find("custom").expect("find").map(|s| s.name),
            Some("自定义".to_owned())
        );

        // Folder import (the user copies a pack next to the config dir).
        let source = dir.join("incoming").join("imported");
        std::fs::create_dir_all(&source).expect("mkdir");
        let mut pack = plum();
        pack.id = "imported".into();
        pack.name = "导入".into();
        write_toml_atomic(&source.join("theme.toml"), &pack).expect("write pack");
        let imported = store.import_dir(&source).expect("import");
        assert_eq!(imported.id, "imported");

        store.remove("imported").expect("remove");
        assert!(store.find("imported").expect("find").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn builtins_are_protected() {
        let dir = temp_dir("protect");
        let store = FsThemeStore::new(dir.clone());
        assert!(store.remove(DEFAULT_THEME_ID).is_err());
        let mut pack = plum();
        pack.description = "hijack".into();
        assert!(store.install(&pack).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_pack_is_skipped_on_list() {
        let dir = temp_dir("invalid");
        let store = FsThemeStore::new(dir.clone());
        let path = dir.join("broken").join("theme.toml");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, "id = \"broken\"\n").expect("write");
        let listed = store.list().expect("list");
        assert!(!listed.iter().any(|spec| spec.id == "broken"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
