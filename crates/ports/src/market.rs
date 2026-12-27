//! Port: local resource catalog (themes and desktop pets).

use std::path::Path;

use ah_domain::{MarketItem, Result};

pub trait MarketStore: Send + Sync {
    /// Catalog root; shown in the UI so users know where to drop packs.
    fn root(&self) -> &Path;

    /// Catalog folder belonging to `kernel` (each kernel has its own market).
    fn kernel_root(&self, kernel: &str) -> std::path::PathBuf;

    /// Packs found in `kernel`'s catalog, ordered by kind then name. Invalid
    /// packs are skipped with a warning instead of failing the scan.
    fn scan(&self, kernel: &str) -> Result<Vec<MarketItem>>;
}
