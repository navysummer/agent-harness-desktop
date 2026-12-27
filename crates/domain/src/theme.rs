//! Theme packs (docs/ui-spec.md §2): data-only token documents.
//!
//! A pack is a `theme.toml` with two colour tables (light/dark), an accent
//! palette, radii and optional font families. Components never hardcode a
//! colour; the app projects the active pack onto the Slint `Theme` global
//! (ADR-0007). Everything here is pure: parsing happens in infra, the rules
//! live in this module so they can be unit tested without any I/O.

use serde::{Deserialize, Serialize};

/// Which colour table of a pack to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    /// Stable key used by the UI settings and the pack loader.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// Colour tokens of one mode; every value is a `#rgb` / `#rrggbb` /
/// `#rrggbbaa` string (validated by [`validate_theme`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub background: String,
    pub panel: String,
    pub panel_raised: String,
    pub border: String,
    pub text: String,
    pub text_dim: String,
    pub success: String,
    pub warning: String,
    pub danger: String,
    pub nav_active: String,
    pub code_bg: String,
    pub code_fg: String,
    /// Icon colour (line icons); empty = fall back to `text_dim`, so packs
    /// written before icons existed keep loading.
    #[serde(default)]
    pub icon: String,
    /// Active icon colour; empty = fall back to the current accent.
    #[serde(default)]
    pub icon_active: String,
    /// Modal scrim behind dialogs; empty = `#00000066`.
    #[serde(default)]
    pub scrim: String,
    /// Drop-shadow colour of floating cards; empty = `#00000018`.
    #[serde(default)]
    pub shadow: String,
    /// Screen-glow tint (settings > 屏幕光圈); empty = the soft accent.
    #[serde(default)]
    pub glow_screen: String,
}

impl ThemeColors {
    /// `(token name, value)` pairs, so validation covers every token at once
    /// and a new token cannot be forgotten in the checker.
    #[must_use]
    pub fn tokens(&self) -> [(&'static str, &str); 12] {
        [
            ("background", &self.background),
            ("panel", &self.panel),
            ("panel_raised", &self.panel_raised),
            ("border", &self.border),
            ("text", &self.text),
            ("text_dim", &self.text_dim),
            ("success", &self.success),
            ("warning", &self.warning),
            ("danger", &self.danger),
            ("nav_active", &self.nav_active),
            ("code_bg", &self.code_bg),
            ("code_fg", &self.code_fg),
        ]
    }

    /// Optional tokens: an empty value means "derive from the required ones"
    /// (`icon` -> `text_dim`, `icon_active` -> accent), which keeps theme
    /// packs written before these tokens existed loadable.
    #[must_use]
    pub fn optional_tokens(&self) -> [(&'static str, &str); 5] {
        [
            ("icon", &self.icon),
            ("icon_active", &self.icon_active),
            ("scrim", &self.scrim),
            ("shadow", &self.shadow),
            ("glow_screen", &self.glow_screen),
        ]
    }

    /// Icon colour with its documented fallback applied.
    #[must_use]
    pub fn icon_or_default(&self) -> &str {
        if self.icon.is_empty() {
            &self.text_dim
        } else {
            &self.icon
        }
    }
}

/// One accent hue family: the solid accent and its soft surface per mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeAccent {
    /// Display label ("藕紫", "蓝", …); the pack owns the wording.
    #[serde(default)]
    pub name: String,
    pub light: String,
    pub light_soft: String,
    pub dark: String,
    pub dark_soft: String,
}

impl ThemeAccent {
    /// Solid accent colour of `mode`.
    #[must_use]
    pub fn solid(&self, mode: ThemeMode) -> &str {
        match mode {
            ThemeMode::Light => &self.light,
            ThemeMode::Dark => &self.dark,
        }
    }

    /// Soft (tinted surface) colour of `mode`.
    #[must_use]
    pub fn soft(&self, mode: ThemeMode) -> &str {
        match mode {
            ThemeMode::Light => &self.light_soft,
            ThemeMode::Dark => &self.dark_soft,
        }
    }
}

/// Both colour tables of a pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeModes {
    pub light: ThemeColors,
    pub dark: ThemeColors,
}

impl ThemeModes {
    #[must_use]
    pub fn get(&self, mode: ThemeMode) -> &ThemeColors {
        match mode {
            ThemeMode::Light => &self.light,
            ThemeMode::Dark => &self.dark,
        }
    }
}

/// Corner radii (logical pixels) projected onto the UI tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeRadius {
    pub base: u32,
    pub lg: u32,
    pub card: u32,
}

impl Default for ThemeRadius {
    fn default() -> Self {
        Self {
            base: 8,
            lg: 12,
            card: 16,
        }
    }
}

/// Optional font overrides; empty fields keep the platform default chosen by
/// the composition root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeFonts {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub mono: String,
}

impl ThemeFonts {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.mono.is_empty()
    }
}

/// One installed theme pack (`themes/<id>/theme.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub colors: ThemeModes,
    /// Accent palette; at least one entry is required (the UI clamps the
    /// selected index into it).
    #[serde(default)]
    pub accents: Vec<ThemeAccent>,
    #[serde(default)]
    pub radius: ThemeRadius,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fonts: Option<ThemeFonts>,
}

impl ThemeSpec {
    /// Colour table of `mode`.
    #[must_use]
    pub fn colors(&self, mode: ThemeMode) -> &ThemeColors {
        self.colors.get(mode)
    }

    /// Accent entry at `index`, clamped into the palette (never `None` for a
    /// validated pack, which always has at least one accent).
    #[must_use]
    pub fn accent(&self, index: usize) -> Option<&ThemeAccent> {
        self.accents.get(index).or_else(|| self.accents.first())
    }
}

/// `#rgb`, `#rrggbb` or `#rrggbbaa` (leading `#` required, hex only).
#[must_use]
pub fn is_hex_color(value: &str) -> bool {
    let Some(rest) = value.trim().strip_prefix('#') else {
        return false;
    };
    matches!(rest.len(), 3 | 6 | 8) && rest.chars().all(|c| c.is_ascii_hexdigit())
}

/// Pack ids become directory names, so they are restricted to a safe set:
/// ascii alphanumerics, `-` and `_`, at most 64 characters, not `.`/`..`.
#[must_use]
pub fn is_valid_pack_id(id: &str) -> bool {
    let id = id.trim();
    if id.is_empty() || id.len() > 64 || id == "." || id == ".." {
        return false;
    }
    id.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Validates a pack before it is written or activated.
///
/// Rules (docs/ui-spec.md §2): a safe id, a display name, every colour token
/// a valid hex value in both modes, at least one accent, and radii within the
/// token range the UI supports (0..=48 px).
pub fn validate_theme(spec: &ThemeSpec) -> Result<(), String> {
    if !is_valid_pack_id(&spec.id) {
        return Err(format!(
            "invalid theme id `{}`: use ascii letters, digits, `-` or `_`",
            spec.id
        ));
    }
    if spec.name.trim().is_empty() {
        return Err(format!("theme `{}` has no name", spec.id));
    }
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for (token, value) in spec.colors(mode).tokens() {
            if !is_hex_color(value) {
                return Err(format!(
                    "theme `{}`: {} colour `{token}` = `{value}` is not a hex colour",
                    spec.id,
                    mode.key()
                ));
            }
        }
    }
    if spec.accents.is_empty() {
        return Err(format!(
            "theme `{}` needs at least one accent colour",
            spec.id
        ));
    }
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for (token, value) in spec.colors(mode).optional_tokens() {
            if !value.is_empty() && !is_hex_color(value) {
                return Err(format!(
                    "theme `{}`: {} colour `{token}` = `{value}` is not a hex colour",
                    spec.id,
                    mode.key()
                ));
            }
        }
    }
    for (index, accent) in spec.accents.iter().enumerate() {
        for (field, value) in [
            ("light", &accent.light),
            ("light_soft", &accent.light_soft),
            ("dark", &accent.dark),
            ("dark_soft", &accent.dark_soft),
        ] {
            if !is_hex_color(value) {
                return Err(format!(
                    "theme `{}`: accent #{index} {field} = `{value}` is not a hex colour",
                    spec.id
                ));
            }
        }
    }
    for (token, value) in [
        ("base", spec.radius.base),
        ("lg", spec.radius.lg),
        ("card", spec.radius.card),
    ] {
        if value > 48 {
            return Err(format!(
                "theme `{}`: radius {token} = {value} exceeds 48px",
                spec.id
            ));
        }
    }
    if spec.radius.base > spec.radius.lg || spec.radius.lg > spec.radius.card {
        return Err(format!(
            "theme `{}`: radii must grow base <= lg <= card",
            spec.id
        ));
    }
    if let Some(fonts) = &spec.fonts
        && (fonts.title.contains('\n') || fonts.mono.contains('\n'))
    {
        return Err(format!(
            "theme `{}`: font families must be one line",
            spec.id
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn accent() -> ThemeAccent {
        ThemeAccent {
            name: "藕紫".into(),
            light: "#6f5d78".into(),
            light_soft: "#ede6ef".into(),
            dark: "#b9a6c4".into(),
            dark_soft: "#3a3440".into(),
        }
    }

    fn spec() -> ThemeSpec {
        ThemeSpec {
            id: "plum".into(),
            name: "藕紫".into(),
            author: String::new(),
            description: String::new(),
            colors: ThemeModes {
                light: colors(),
                dark: colors(),
            },
            accents: vec![accent()],
            radius: ThemeRadius::default(),
            fonts: None,
        }
    }

    #[test]
    fn hex_colour_rules() {
        for ok in ["#fff", "#FFFFFF", "#11223344", " #abcdef "] {
            assert!(is_hex_color(ok), "{ok} must be accepted");
        }
        for bad in ["fff", "#ff", "#ggg", "#12345", "", "#1234567"] {
            assert!(!is_hex_color(bad), "{bad} must be rejected");
        }
    }

    #[test]
    fn pack_ids_reject_path_hostile_values() {
        assert!(is_valid_pack_id("plum-2"));
        assert!(is_valid_pack_id("ink_gold"));
        for bad in ["", ".", "..", "../x", "a/b", "a b", "主题"] {
            assert!(!is_valid_pack_id(bad), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn valid_pack_passes() {
        validate_theme(&spec()).expect("valid pack");
    }

    #[test]
    fn invalid_colour_is_rejected_with_token_name() {
        let mut bad = spec();
        bad.colors.dark.text = "black".into();
        let error = validate_theme(&bad).expect_err("must reject");
        assert!(error.contains("dark") && error.contains("text"), "{error}");
    }

    #[test]
    fn empty_accents_and_huge_radii_are_rejected() {
        let mut no_accent = spec();
        no_accent.accents.clear();
        assert!(validate_theme(&no_accent).is_err());

        let mut huge = spec();
        huge.radius.card = 100;
        assert!(validate_theme(&huge).is_err());
    }

    #[test]
    fn accent_lookup_clamps_to_palette() {
        let pack = spec();
        assert_eq!(pack.accent(7).map(|a| a.name.as_str()), Some("藕紫"));
        assert_eq!(pack.colors(ThemeMode::Dark).text, "#26242a");
    }

    #[test]
    fn icon_tokens_are_optional_but_validated() {
        let mut pack = spec();
        pack.colors.light.icon = "#86838f".into();
        validate_theme(&pack).expect("hex icons are fine");
        assert_eq!(pack.colors(ThemeMode::Light).icon_or_default(), "#86838f");

        let mut broken = spec();
        broken.colors.dark.icon_active = "gold".into();
        let error = validate_theme(&broken).expect_err("must reject");
        assert!(error.contains("icon_active"), "{error}");

        // Older packs have no icon tokens at all: they fall back to text_dim.
        let old = spec();
        assert_eq!(old.colors(ThemeMode::Dark).icon_or_default(), "#86838f");
    }

    #[test]
    fn packs_round_trip_through_toml() {
        let text = toml::to_string_pretty(&spec()).expect("serialize");
        let parsed: ThemeSpec = toml::from_str(&text).expect("parse");
        assert_eq!(parsed, spec());
    }
}
