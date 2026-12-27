//! Resource-market entries: theme and pet packs found in a local catalog.
//!
//! The market has no network backend: the catalog is a folder
//! (`<config>/market/{themes,pets}/<id>/`) the user (or a script) drops pack
//! folders into. Scanning reuses the same validators as direct imports, so a
//! pack that lists in the market is guaranteed to install.

use std::path::PathBuf;

/// Which store a catalog entry belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarketKind {
    Theme,
    Pet,
}

impl MarketKind {
    /// Stable key used by the UI tabs and callbacks.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Pet => "pet",
        }
    }

    /// Parses the UI key; `None` for unknown kinds.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "theme" | "themes" => Some(Self::Theme),
            "pet" | "pets" => Some(Self::Pet),
            _ => None,
        }
    }

    /// Sub-folder of the catalog this kind lives in.
    #[must_use]
    pub fn folder(self) -> &'static str {
        match self {
            Self::Theme => "themes",
            Self::Pet => "pets",
        }
    }
}

/// One pack offered by the local catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketItem {
    pub kind: MarketKind,
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    /// Pack folder inside the catalog.
    pub dir: PathBuf,
    /// Whether a pack with the same id is already installed.
    pub installed: bool,
}

impl MarketItem {
    /// Display author, falling back to the id.
    #[must_use]
    pub fn author_or_id(&self) -> &str {
        if self.author.is_empty() {
            &self.id
        } else {
            &self.author
        }
    }
}
