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
    Skin,
}

impl MarketKind {
    /// Stable key used by the UI tabs and callbacks.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Pet => "pet",
            Self::Skin => "skin",
        }
    }

    /// Parses the UI key; `None` for unknown kinds.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "theme" | "themes" => Some(Self::Theme),
            "pet" | "pets" => Some(Self::Pet),
            "skin" | "skins" => Some(Self::Skin),
            _ => None,
        }
    }

    /// Sub-folder of the catalog this kind lives in.
    #[must_use]
    pub fn folder(self) -> &'static str {
        match self {
            Self::Theme => "themes",
            Self::Pet => "pets",
            Self::Skin => "skins",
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

/// A theme bundled with a visual skin. A skin is a set of themes: the card
/// info (name/description), a theme list (shown in 通用/主题页), an 强调色
/// palette and 组件色 tokens (原主题包). These are required — a skin without
/// a theme list fails to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinTheme {
    pub id: String,
    pub name: String,
    pub appearance: String,
    pub background: String,
    pub panel: String,
    pub accent: String,
    pub accent_soft: String,
    pub accents: Vec<String>,
    pub component: std::collections::BTreeMap<String, String>,
}

/// A visual skin (整体主题): card info + a theme list + scene. Installed from
/// the 能力平台; "none" disables it (无主题).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualSkin {
    pub id: String,
    pub name: String,
    pub description: String,
    pub appearance: String,
    pub scene: SkinScene,
    /// 对比度（0-100）：皮肤自带的组件/表面对比度。
    pub contrast: u8,
    /// 软件背景色（空 = 用当前主题背景）。
    pub background_color: String,
    /// 软件背景图片（相对皮肤目录的路径，空 = 无）。
    pub background_image: String,
    /// 软件边框粗细（px，0 = 无边框）。
    pub border_width: u32,
    /// 软件边框圆角（px）。
    pub border_radius: u32,
    /// 软件边框颜色（空 = 用当前主题边框色）。
    pub border_color: String,
    /// 组件图标覆盖：图标名 → 相对皮肤目录的图片/SVG 路径。
    pub icons: std::collections::BTreeMap<String, String>,
    /// Theme list bundled with this skin (replaces the built-in 13 when active).
    pub themes: Vec<SkinTheme>,
}

/// Built-in visual skins shipped with the app; more come from the 能力平台.
/// 古风皮肤：墨色山水 + 金线朱砂（配色参考琴韵古风播放器）。
#[must_use]
pub fn builtin_skins() -> Vec<VisualSkin> {
    vec![VisualSkin {
        id: "gufeng".to_owned(),
        name: "古风".to_owned(),
        description: "水墨金玉古风界面：墨色山水、金线朱砂、青玉点缀".to_owned(),
        appearance: "dark".to_owned(),
        scene: SkinScene::GuFeng,
        contrast: 50,
        // 背景色留空：两个皮肤主题（墨夜 / 宣纸）各用自己的 background。
        background_color: String::new(),
        background_image: String::new(),
        border_width: 1,
        border_radius: 14,
        border_color: "#8a6b35".to_owned(),
        // 组件图标留空：沿用内置 NavIcon 线性图标。
        icons: std::collections::BTreeMap::new(),
        themes: gufeng_themes(),
    }]
}

/// 古风皮肤自带两个主题：墨夜（深色墨底金线）与宣纸（浅色纸底墨字）。
fn gufeng_themes() -> Vec<SkinTheme> {
    let night_component = std::collections::BTreeMap::from([
        ("window".to_owned(), "#0f0d0a".to_owned()),
        ("titlebar".to_owned(), "#17130d".to_owned()),
        ("sidebar".to_owned(), "#17130d".to_owned()),
        ("workspace".to_owned(), "#17130d".to_owned()),
        ("surface".to_owned(), "#201a11".to_owned()),
        ("surfaceRaised".to_owned(), "#2a2115".to_owned()),
        ("textPrimary".to_owned(), "#f0e6d2".to_owned()),
        ("textSecondary".to_owned(), "#b8a98c".to_owned()),
        ("textTertiary".to_owned(), "#8a7c63".to_owned()),
        ("borderSubtle".to_owned(), "#2e2417".to_owned()),
        ("borderDefault".to_owned(), "#4a3a22".to_owned()),
    ]);
    let paper_component = std::collections::BTreeMap::from([
        ("window".to_owned(), "#f3ede1".to_owned()),
        ("titlebar".to_owned(), "#ece3d2".to_owned()),
        ("sidebar".to_owned(), "#efe7d6".to_owned()),
        ("workspace".to_owned(), "#f3ede1".to_owned()),
        ("surface".to_owned(), "#fffaf0".to_owned()),
        ("surfaceRaised".to_owned(), "#f7f1e5".to_owned()),
        ("textPrimary".to_owned(), "#2e2a22".to_owned()),
        ("textSecondary".to_owned(), "#5c5242".to_owned()),
        ("textTertiary".to_owned(), "#857c6b".to_owned()),
        ("borderSubtle".to_owned(), "#e2d8c3".to_owned()),
        ("borderDefault".to_owned(), "#cbbfa5".to_owned()),
    ]);
    vec![
        SkinTheme {
            id: "gufeng-night".to_owned(),
            name: "墨夜".to_owned(),
            appearance: "dark".to_owned(),
            background: "#0f0d0a".to_owned(),
            panel: "#201a11".to_owned(),
            accent: "#c9a25f".to_owned(),
            accent_soft: "#3a2e1a".to_owned(),
            accents: vec![
                "#c9a25f".to_owned(),
                "#a57a3d".to_owned(),
                "#d8b97f".to_owned(),
                "#6f9b8a".to_owned(),
                "#b0564a".to_owned(),
            ],
            component: night_component,
        },
        SkinTheme {
            id: "gufeng-paper".to_owned(),
            name: "宣纸".to_owned(),
            appearance: "light".to_owned(),
            background: "#f3ede1".to_owned(),
            panel: "#fffaf0".to_owned(),
            accent: "#a57a3d".to_owned(),
            accent_soft: "#f1e6c8".to_owned(),
            accents: vec![
                "#a57a3d".to_owned(),
                "#c9a25f".to_owned(),
                "#6f9b8a".to_owned(),
                "#b0564a".to_owned(),
                "#8a6b35".to_owned(),
            ],
            component: paper_component,
        },
    ]
}

/// The concrete scene a visual skin renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkinScene {
    #[default]
    None,
    GuFeng,
}
