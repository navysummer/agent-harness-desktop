//! App-level provider book: `providers.toml` under the config root.
//!
//! Providers are the application's own list (one table for every kernel).
//! Older releases stored one `providers/<kernel>.toml` per kernel; the first
//! load merges those files into the book so existing entries survive.

use std::path::{Path, PathBuf};

use ah_domain::{ProviderBook, Result};
use ah_ports::ProviderBookStore;

use crate::fs_util::{read_toml, write_toml_atomic};

pub struct TomlProviderBookStore {
    path: PathBuf,
}

impl TomlProviderBookStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Folder that held the legacy per-kernel files (`<config>/providers/`).
    fn legacy_dir(&self) -> Option<PathBuf> {
        let stem = self.path.file_stem()?.to_string_lossy().into_owned();
        let dir = self.path.with_file_name(stem);
        dir.is_dir().then_some(dir)
    }

    /// Merges `providers/<kernel>.toml` files into one book (dedupe by id,
    /// first active profile wins).
    fn migrate_legacy(&self) -> ProviderBook {
        let mut book = ProviderBook::default();
        let Some(dir) = self.legacy_dir() else {
            return book;
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return book;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect();
        files.sort();
        for file in files {
            let Ok(Some(set)) = read_toml::<ah_domain::KernelProviders>(&file) else {
                continue;
            };
            for mut profile in set.profiles {
                if book.find(&profile.id).is_some() {
                    continue;
                }
                // The book has one active profile; the first one found wins.
                if profile.active && book.active().is_some() {
                    profile.active = false;
                }
                book.profiles.push(profile);
            }
        }
        if !book.profiles.is_empty() {
            tracing::info!(
                count = book.profiles.len(),
                dir = %dir.display(),
                "migrated legacy per-kernel providers into the app provider book"
            );
        }
        book
    }
}

impl ProviderBookStore for TomlProviderBookStore {
    fn load_book(&self) -> Result<ProviderBook> {
        match read_toml::<ProviderBook>(&self.path) {
            Ok(Some(book)) => Ok(book),
            Ok(None) => {
                let book = self.migrate_legacy();
                if !book.profiles.is_empty() {
                    self.save_book(&book)?;
                }
                Ok(book)
            }
            Err(e) => {
                tracing::warn!(error = %e, path = %self.path.display(), "unreadable provider book");
                Ok(ProviderBook::default())
            }
        }
    }

    fn save_book(&self, book: &ProviderBook) -> Result<()> {
        write_toml_atomic(&self.path, book)
            .map_err(|e| ah_domain::Error::Storage(format!("writing provider book: {e}")))
    }
}

/// Path of the provider book inside a config root.
#[must_use]
pub fn provider_book_path(config_root: &Path) -> PathBuf {
    config_root.join("providers.toml")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{KernelProviders, ProviderProfile};

    fn profile(id: &str, active: bool) -> ProviderProfile {
        ProviderProfile {
            updated_at: None,
            id: id.into(),
            name: id.into(),
            base_url: "https://api.example.com".into(),
            api_key_ref: format!("ah/app/{id}"),
            api_key_expr: String::new(),
            model: "m".into(),
            notes: String::new(),
            active,
        }
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-book-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn book_round_trips() {
        let root = temp_root("roundtrip");
        let store = TomlProviderBookStore::new(provider_book_path(&root));
        let book = ProviderBook {
            profiles: vec![profile("a", true), profile("b", false)],
            ..ProviderBook::default()
        };
        store.save_book(&book).expect("save");
        let loaded = store.load_book().expect("load");
        assert_eq!(loaded, book);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_per_kernel_files_are_merged() {
        let root = temp_root("legacy");
        let dir = root.join("providers");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let pi = KernelProviders {
            kernel: "pi".into(),
            profiles: vec![profile("shared", true), profile("pi-only", false)],
        };
        let claude = KernelProviders {
            kernel: "claude-code".into(),
            profiles: vec![profile("shared", false), profile("claude-only", true)],
        };
        write_toml_atomic(&dir.join("pi.toml"), &pi).expect("write");
        write_toml_atomic(&dir.join("claude-code.toml"), &claude).expect("write");

        let store = TomlProviderBookStore::new(provider_book_path(&root));
        let book = store.load_book().expect("load");
        assert_eq!(book.profiles.len(), 3, "duplicates collapse by id");
        // Legacy files are merged in name order, so the first active profile
        // encountered (claude-code's) becomes the book's single active entry.
        assert_eq!(book.active().map(|p| p.id.as_str()), Some("claude-only"));
        assert!(provider_book_path(&root).is_file(), "migration persists");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_book_is_empty() {
        let store = TomlProviderBookStore::new(provider_book_path(&temp_root("empty")));
        assert_eq!(store.load_book().expect("load").profiles, Vec::new());
    }
}
