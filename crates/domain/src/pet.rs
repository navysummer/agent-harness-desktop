//! Desktop-pet packs (docs/ui-spec.md §3): data-only resource bundles.
//!
//! A pack is a folder with a `pet.toml` manifest and a sprite sheet PNG.
//! Only images and a manifest are allowed — a pack can never ship code, so
//! importing one cannot execute anything. Parsing and file I/O live in
//! infra; the shape and the validation rules live here.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Animation states a pack can provide; every state is optional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PetState {
    Idle,
    Thinking,
    Working,
    Waiting,
    Done,
    Error,
}

impl PetState {
    /// Every state, in the order the settings page lists them.
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::Thinking,
        Self::Working,
        Self::Waiting,
        Self::Done,
        Self::Error,
    ];

    /// Manifest key (`[states.idle]`).
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Done => "done",
            Self::Error => "error",
        }
    }

    /// Parses a manifest key; `None` for unknown states.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.key() == key)
    }
}

/// One animation row of the sprite sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetFrames {
    /// Row index inside the sheet.
    pub row: u32,
    /// Number of frames in that row.
    pub frames: u32,
    /// Playback speed.
    #[serde(default = "default_fps")]
    pub fps: u32,
    /// `false` = play once and hold the last frame.
    #[serde(default = "default_true", rename = "loop")]
    pub looping: bool,
}

fn default_fps() -> u32 {
    6
}

fn default_true() -> bool {
    true
}

fn default_sheet() -> String {
    "sheet.png".to_owned()
}

fn default_frame_size() -> u32 {
    128
}

/// Pet window geometry and behaviour (settings > 桌宠).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetWindow {
    #[serde(default = "default_frame_size")]
    pub width: u32,
    #[serde(default = "default_frame_size")]
    pub height: u32,
    /// Always-on-top so the pet floats over other apps.
    #[serde(default = "default_true")]
    pub always_on_top: bool,
    /// Show a speech bubble with the latest status line.
    #[serde(default = "default_true")]
    pub speech_bubble: bool,
}

impl Default for PetWindow {
    fn default() -> Self {
        Self {
            width: default_frame_size(),
            height: default_frame_size(),
            always_on_top: true,
            speech_bubble: true,
        }
    }
}

/// `pet.toml` of one pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    /// Sprite sheet file name, relative to the pack folder.
    #[serde(default = "default_sheet")]
    pub sheet: String,
    /// Size of one frame inside the sheet.
    #[serde(default = "default_frame_size")]
    pub frame_width: u32,
    #[serde(default = "default_frame_size")]
    pub frame_height: u32,
    #[serde(default)]
    pub window: PetWindow,
    /// Animation rows keyed by [`PetState::key`].
    #[serde(default)]
    pub states: BTreeMap<String, PetFrames>,
}

impl PetManifest {
    /// Frames of one state, if the pack provides it.
    #[must_use]
    pub fn frames(&self, state: PetState) -> Option<PetFrames> {
        self.states.get(state.key()).copied()
    }

    /// Rows the sheet must have to cover every declared state.
    #[must_use]
    pub fn required_rows(&self) -> u32 {
        self.states
            .values()
            .map(|frames| frames.row.saturating_add(1))
            .max()
            .unwrap_or(0)
    }

    /// Columns the sheet must have to cover the longest animation.
    #[must_use]
    pub fn required_columns(&self) -> u32 {
        self.states
            .values()
            .map(|frames| frames.frames)
            .max()
            .unwrap_or(0)
    }
}

/// An installed pack on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetPack {
    pub manifest: PetManifest,
    /// Pack folder (`pets/<id>`).
    pub dir: PathBuf,
    /// Sprite sheet resolved inside the folder.
    pub sheet: PathBuf,
    /// Optional `preview.png` shown in the pack list; falls back to the sheet.
    pub preview: Option<PathBuf>,
}

impl PetPack {
    /// Frames of one state.
    #[must_use]
    pub fn frames(&self, state: PetState) -> Option<PetFrames> {
        self.manifest.frames(state)
    }

    /// Image the pack list renders.
    #[must_use]
    pub fn preview_image(&self) -> &std::path::Path {
        self.preview.as_deref().unwrap_or(&self.sheet)
    }
}

/// Pack ids become directory names: ascii alphanumerics, `-` and `_` only.
#[must_use]
pub fn is_valid_pet_id(id: &str) -> bool {
    let id = id.trim();
    if id.is_empty() || id.len() > 64 || id == "." || id == ".." {
        return false;
    }
    id.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Validates a manifest before it is installed or used.
///
/// Rules (docs/ui-spec.md §3): safe id, display name, positive frame size,
/// at least one state, known state keys only, and a sheet file name that
/// stays inside the pack folder.
pub fn validate_manifest(manifest: &PetManifest) -> Result<(), String> {
    if !is_valid_pet_id(&manifest.id) {
        return Err(format!(
            "invalid pet id `{}`: use ascii letters, digits, `-` or `_`",
            manifest.id
        ));
    }
    if manifest.name.trim().is_empty() {
        return Err(format!("pet `{}` has no name", manifest.id));
    }
    if manifest.frame_width == 0
        || manifest.frame_height == 0
        || manifest.frame_width > 1024
        || manifest.frame_height > 1024
    {
        return Err(format!(
            "pet `{}`: frame size must be 1..=1024 px, got {}x{}",
            manifest.id, manifest.frame_width, manifest.frame_height
        ));
    }
    if manifest.window.width == 0 || manifest.window.height == 0 {
        return Err(format!(
            "pet `{}`: window size must be positive",
            manifest.id
        ));
    }
    let sheet = manifest.sheet.trim();
    if sheet.is_empty()
        || sheet.contains("..")
        || sheet.contains('/')
        || sheet.contains('\\')
        || !sheet.to_ascii_lowercase().ends_with(".png")
    {
        return Err(format!(
            "pet `{}`: sheet `{sheet}` must be a plain .png file name",
            manifest.id
        ));
    }
    if manifest.states.is_empty() {
        return Err(format!(
            "pet `{}` declares no animation states",
            manifest.id
        ));
    }
    for key in manifest.states.keys() {
        if PetState::from_key(key).is_none() {
            return Err(format!(
                "pet `{}`: unknown state `{key}` (allowed: idle, thinking, working, waiting, done, error)",
                manifest.id
            ));
        }
    }
    for (key, frames) in &manifest.states {
        if frames.frames == 0 || frames.frames > 64 {
            return Err(format!(
                "pet `{}`: state `{key}` needs 1..=64 frames, got {}",
                manifest.id, frames.frames
            ));
        }
        if frames.fps == 0 || frames.fps > 60 {
            return Err(format!(
                "pet `{}`: state `{key}` fps must be 1..=60, got {}",
                manifest.id, frames.fps
            ));
        }
    }
    Ok(())
}

/// Reads a PNG's pixel size from its IHDR chunk; `None` for non-PNG data.
///
/// Pure byte inspection (no image decoding) keeps `ah-domain` I/O free and
/// makes the check cheap enough to run on import.
#[must_use]
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((width, height))
}

/// Checks a sprite sheet against its manifest: the image must be a PNG whose
/// size is an exact multiple of the frame size and large enough for every
/// declared animation row.
pub fn validate_sheet(bytes: &[u8], manifest: &PetManifest) -> Result<(), String> {
    let Some((width, height)) = png_size(bytes) else {
        return Err(format!(
            "pet `{}`: `{}` is not a readable PNG",
            manifest.id, manifest.sheet
        ));
    };
    if width == 0 || height == 0 {
        return Err(format!("pet `{}`: sheet has no pixels", manifest.id));
    }
    if width % manifest.frame_width != 0 || height % manifest.frame_height != 0 {
        return Err(format!(
            "pet `{}`: sheet {width}x{height} is not a multiple of the frame size {}x{}",
            manifest.id, manifest.frame_width, manifest.frame_height
        ));
    }
    let columns = width / manifest.frame_width;
    let rows = height / manifest.frame_height;
    if manifest.required_rows() > rows {
        return Err(format!(
            "pet `{}`: sheet has {rows} rows but the manifest needs {}",
            manifest.id,
            manifest.required_rows()
        ));
    }
    if manifest.required_columns() > columns {
        return Err(format!(
            "pet `{}`: sheet has {columns} columns but an animation needs {}",
            manifest.id,
            manifest.required_columns()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal 1x1 PNG header (IHDR only); enough for the size check.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes
    }

    fn manifest() -> PetManifest {
        PetManifest {
            id: "dafish".into(),
            name: "大肥鱼".into(),
            author: "navysummer".into(),
            description: String::new(),
            sheet: "sheet.png".into(),
            frame_width: 64,
            frame_height: 64,
            window: PetWindow::default(),
            states: BTreeMap::from([
                (
                    "idle".to_owned(),
                    PetFrames {
                        row: 0,
                        frames: 4,
                        fps: 6,
                        looping: true,
                    },
                ),
                (
                    "thinking".to_owned(),
                    PetFrames {
                        row: 1,
                        frames: 2,
                        fps: 8,
                        looping: true,
                    },
                ),
            ]),
        }
    }

    #[test]
    fn manifest_rules() {
        let ok = manifest();
        validate_manifest(&ok).expect("valid manifest");

        let mut bad_id = ok.clone();
        bad_id.id = "../escape".into();
        assert!(validate_manifest(&bad_id).is_err());

        let mut bad_sheet = ok.clone();
        bad_sheet.sheet = "../sheet.png".into();
        assert!(validate_manifest(&bad_sheet).is_err());

        let mut unknown_state = ok.clone();
        unknown_state.states.insert(
            "dancing".into(),
            PetFrames {
                row: 2,
                frames: 1,
                fps: 6,
                looping: true,
            },
        );
        assert!(validate_manifest(&unknown_state).is_err());

        let mut no_states = ok;
        no_states.states.clear();
        assert!(validate_manifest(&no_states).is_err());
    }

    #[test]
    fn png_size_reads_ihdr() {
        assert_eq!(png_size(&png(256, 128)), Some((256, 128)));
        assert_eq!(png_size(b"not a png"), None);
    }

    #[test]
    fn sheet_must_cover_every_row() {
        let manifest = manifest();
        validate_sheet(&png(256, 128), &manifest).expect("4 cols x 2 rows fits");

        let error = validate_sheet(&png(256, 64), &manifest).expect_err("only one row");
        assert!(error.contains("rows"), "{error}");

        let error = validate_sheet(&png(128, 128), &manifest).expect_err("too few columns");
        assert!(error.contains("columns"), "{error}");

        let error = validate_sheet(&png(200, 128), &manifest).expect_err("not a multiple");
        assert!(error.contains("multiple"), "{error}");
    }

    #[test]
    fn frames_lookup_uses_state_keys() {
        let manifest = manifest();
        assert_eq!(manifest.frames(PetState::Idle).map(|f| f.frames), Some(4));
        assert!(manifest.frames(PetState::Done).is_none());
        assert_eq!(manifest.required_rows(), 2);
        assert_eq!(manifest.required_columns(), 4);
    }

    #[test]
    fn manifests_round_trip_through_toml() {
        let text = toml::to_string_pretty(&manifest()).expect("serialize");
        let parsed: PetManifest = toml::from_str(&text).expect("parse");
        assert_eq!(parsed, manifest());
    }
}
