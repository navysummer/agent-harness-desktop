//! Port: installed theme packs (docs/ui-spec.md §2).
//!
//! The store owns the `themes/<id>/theme.toml` layout on disk; the service
//! layer adds the "which pack is active" rule on top of it.

use std::path::Path;

use ah_domain::{Result, ThemeSpec};

pub trait ThemeStore: Send + Sync {
    /// Every installed pack, ordered by id. Invalid packs are skipped with a
    /// warning rather than failing the whole list.
    fn list(&self) -> Result<Vec<ThemeSpec>>;

    /// One pack by id; `Ok(None)` when it is not installed.
    fn find(&self, id: &str) -> Result<Option<ThemeSpec>>;

    /// Writes a validated pack (atomic + backup). Replaces an installed pack
    /// with the same id.
    fn install(&self, spec: &ThemeSpec) -> Result<()>;

    /// Deletes an installed pack. Built-in packs are managed by the store
    /// itself and cannot be removed.
    fn remove(&self, id: &str) -> Result<()>;

    /// Imports a pack folder (a directory holding `theme.toml`) and returns
    /// the validated pack.
    fn import_dir(&self, dir: &Path) -> Result<ThemeSpec>;
}
