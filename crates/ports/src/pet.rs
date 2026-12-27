//! Port: installed desktop-pet packs (docs/ui-spec.md §3).

use std::path::Path;

use ah_domain::{PetPack, Result};

pub trait PetStore: Send + Sync {
    /// Every installed pack, ordered by id. Invalid packs are skipped with a
    /// warning rather than failing the whole list.
    fn list(&self) -> Result<Vec<PetPack>>;

    /// One pack by id; `Ok(None)` when it is not installed.
    fn find(&self, id: &str) -> Result<Option<PetPack>>;

    /// Copies a validated pack into the store and returns it.
    fn install(&self, pack: &PetPack) -> Result<()>;

    /// Deletes an installed pack folder.
    fn remove(&self, id: &str) -> Result<()>;

    /// Imports a pack folder (a directory holding `pet.toml` + the sheet) and
    /// returns the installed pack.
    fn import_dir(&self, dir: &Path) -> Result<PetPack>;
}
