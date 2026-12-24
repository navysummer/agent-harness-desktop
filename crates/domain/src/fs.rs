//! Filesystem browsing types (project workspace panel).

/// One entry in a directory listing, sorted dirs-first upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub path: std::path::PathBuf,
    pub is_dir: bool,
}

/// Why a read failed to produce text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadTextError {
    NotFound,
    NotUtf8,
    TooLarge { size: u64, limit: u64 },
    Io(String),
}
