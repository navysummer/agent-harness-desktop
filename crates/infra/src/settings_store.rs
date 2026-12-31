//! TOML-file-backed UI settings (`settings.toml` under the config root).

use std::path::PathBuf;

use ah_domain::Result;
use ah_ports::UiSettingsStore;

use crate::fs_util::{read_legacy_json, read_toml, write_toml_atomic};

#[derive(serde::Deserialize, serde::Serialize)]
#[allow(clippy::struct_excessive_bools)] // appearance toggles are flat by design
struct Settings {
    #[serde(default)]
    language: String,
    #[serde(default)]
    tools_allowlist: String,
    #[serde(default)]
    remote_roots: String,
    #[serde(default)]
    budget_usd: f64,
    #[serde(default)]
    my_name: String,
    #[serde(default = "default_accent_index")]
    accent_index: u32,
    #[serde(default = "default_theme")]
    theme: String,
    #[serde(default = "default_skin")]
    skin_id: String,
    #[serde(default = "default_contrast")]
    contrast: u8,
    #[serde(default = "default_true")]
    nav_show_console: bool,
    #[serde(default = "default_true")]
    nav_show_models: bool,
    #[serde(default = "default_true")]
    nav_show_prompts: bool,
    #[serde(default = "default_true")]
    nav_show_agents: bool,
    #[serde(default = "default_tools_preset")]
    default_tools_preset: String,
    #[serde(default)]
    last_project: String,
    #[serde(default)]
    app_icon: u32,
    #[serde(default)]
    glow_app: bool,
    #[serde(default)]
    glow_screen: bool,
    #[serde(default)]
    glow_input: bool,
    #[serde(default)]
    assistant_name: String,
    #[serde(default)]
    dark_theme: bool,
    #[serde(default)]
    voice_enabled: bool,
    #[serde(default = "default_voice_service")]
    voice_service: String,
    #[serde(default)]
    voice_account: String,
    #[serde(default)]
    voice_base_url: String,
    #[serde(default)]
    voice_model: String,
    #[serde(default)]
    voice_timbre: String,
    #[serde(default = "default_voice_protocol")]
    voice_protocol: String,
    #[serde(default)]
    voice_api_key: String,
    #[serde(default)]
    shortcuts_config: String,
    #[serde(default)]
    pet_pack: String,
    #[serde(default = "default_true")]
    pet_visible: bool,
    #[serde(default)]
    pet_position: String,
    #[serde(default)]
    kernel_paths: String,
    #[serde(default)]
    model_meta: String,
    #[serde(default = "default_true")]
    sound_enabled: bool,
    #[serde(default)]
    theme_pack: String,
}

fn default_voice_service() -> String {
    "OpenAI Realtime".to_owned()
}

fn default_voice_protocol() -> String {
    "Realtime GA".to_owned()
}

/// Sentinel for `accent_index`: follow the active theme mode's own accent
/// instead of one of the palette swatches.
pub const FOLLOW_THEME: u32 = 255;

fn default_accent_index() -> u32 {
    FOLLOW_THEME
}

fn default_true() -> bool {
    true
}

/// The active app theme (pi-harness `APP_THEMES`); `dark` is the default.
fn default_theme() -> String {
    "dark".to_owned()
}

/// 对比度（0-100）默认 50（电视对比度中间值）。
fn default_contrast() -> u8 {
    50
}

fn default_skin() -> String {
    "none".to_owned()
}

fn default_tools_preset() -> String {
    "all".to_owned()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "zh".to_owned(),
            tools_allowlist: String::new(),
            remote_roots: String::new(),
            budget_usd: 0.0,
            my_name: "navysummer".to_owned(),
            accent_index: FOLLOW_THEME,
            theme: "dark".to_owned(),
            skin_id: "none".to_owned(),
            contrast: default_contrast(),
            nav_show_console: true,
            nav_show_models: true,
            nav_show_prompts: true,
            nav_show_agents: true,
            default_tools_preset: "all".to_owned(),
            last_project: String::new(),
            app_icon: 0,
            glow_app: false,
            glow_screen: false,
            glow_input: false,
            assistant_name: "AI".to_owned(),
            dark_theme: true,
            voice_enabled: false,
            voice_service: default_voice_service(),
            voice_account: String::new(),
            voice_base_url: String::new(),
            voice_model: String::new(),
            voice_timbre: String::new(),
            voice_protocol: default_voice_protocol(),
            voice_api_key: String::new(),
            shortcuts_config: String::new(),
            pet_pack: String::new(),
            pet_visible: true,
            pet_position: String::new(),
            kernel_paths: String::new(),
            model_meta: String::new(),
            sound_enabled: true,
            theme_pack: String::new(),
        }
    }
}

pub struct TomlSettingsStore {
    path: PathBuf,
}

impl TomlSettingsStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Loads `settings.toml`, falling back to a legacy `settings.json`.
    fn read(&self) -> Settings {
        if let Ok(Some(settings)) = read_toml(&self.path) {
            return settings;
        }
        read_legacy_json(&self.path).unwrap_or_default()
    }

    fn write(&self, settings: &Settings) -> Result<()> {
        write_toml_atomic(&self.path, settings)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

impl UiSettingsStore for TomlSettingsStore {
    fn language(&self) -> String {
        // Empty means "follow system"; consumers resolve it.
        self.read().language
    }

    fn set_language(&self, language: &str) -> Result<()> {
        let mut settings = self.read();
        language.clone_into(&mut settings.language);
        self.write(&settings)
    }

    fn last_project(&self) -> String {
        self.read().last_project
    }

    fn set_last_project(&self, dir: &str) -> Result<()> {
        let mut settings = self.read();
        dir.to_owned().clone_into(&mut settings.last_project);
        self.write(&settings)
    }

    fn app_icon(&self) -> u32 {
        self.read().app_icon
    }

    fn set_app_icon(&self, index: u32) -> Result<()> {
        let mut settings = self.read();
        settings.app_icon = index;
        self.write(&settings)
    }

    fn glow_app(&self) -> bool {
        self.read().glow_app
    }

    fn set_glow_app(&self, on: bool) -> Result<()> {
        let mut settings = self.read();
        settings.glow_app = on;
        self.write(&settings)
    }

    fn glow_screen(&self) -> bool {
        self.read().glow_screen
    }

    fn set_glow_screen(&self, on: bool) -> Result<()> {
        let mut settings = self.read();
        settings.glow_screen = on;
        self.write(&settings)
    }

    fn glow_input(&self) -> bool {
        self.read().glow_input
    }

    fn set_glow_input(&self, on: bool) -> Result<()> {
        let mut settings = self.read();
        settings.glow_input = on;
        self.write(&settings)
    }

    fn accent_index(&self) -> u32 {
        self.read().accent_index
    }

    fn set_accent_index(&self, index: u32) -> Result<()> {
        let mut settings = self.read();
        settings.accent_index = index;
        self.write(&settings)
    }

    fn theme(&self) -> String {
        self.read().theme
    }

    fn set_theme(&self, theme: &str) -> Result<()> {
        let mut settings = self.read();
        settings.theme = theme.trim().to_owned();
        self.write(&settings)
    }

    fn skin_id(&self) -> String {
        self.read().skin_id
    }

    fn set_skin_id(&self, id: &str) -> Result<()> {
        let mut settings = self.read();
        settings.skin_id = id.trim().to_owned();
        self.write(&settings)
    }

    fn contrast(&self) -> u8 {
        self.read().contrast
    }

    fn set_contrast(&self, value: u8) -> Result<()> {
        let mut settings = self.read();
        settings.contrast = value.clamp(0, 100);
        self.write(&settings)
    }

    fn nav_show_console(&self) -> bool {
        self.read().nav_show_console
    }

    fn set_nav_show_console(&self, show: bool) -> Result<()> {
        let mut settings = self.read();
        settings.nav_show_console = show;
        self.write(&settings)
    }

    fn nav_show_models(&self) -> bool {
        self.read().nav_show_models
    }

    fn set_nav_show_models(&self, show: bool) -> Result<()> {
        let mut settings = self.read();
        settings.nav_show_models = show;
        self.write(&settings)
    }

    fn nav_show_prompts(&self) -> bool {
        self.read().nav_show_prompts
    }

    fn set_nav_show_prompts(&self, show: bool) -> Result<()> {
        let mut settings = self.read();
        settings.nav_show_prompts = show;
        self.write(&settings)
    }

    fn nav_show_agents(&self) -> bool {
        self.read().nav_show_agents
    }

    fn set_nav_show_agents(&self, show: bool) -> Result<()> {
        let mut settings = self.read();
        settings.nav_show_agents = show;
        self.write(&settings)
    }

    fn default_tools_preset(&self) -> String {
        self.read().default_tools_preset
    }

    fn set_default_tools_preset(&self, preset: &str) -> Result<()> {
        let mut settings = self.read();
        preset
            .trim()
            .to_owned()
            .clone_into(&mut settings.default_tools_preset);
        self.write(&settings)
    }

    fn tools_allowlist(&self) -> String {
        self.read().tools_allowlist
    }

    fn remote_roots(&self) -> String {
        self.read().remote_roots
    }

    fn set_remote_roots(&self, roots: &str) -> Result<()> {
        let mut settings = self.read();
        roots
            .trim()
            .to_owned()
            .clone_into(&mut settings.remote_roots);
        self.write(&settings)
    }

    fn budget_usd(&self) -> f64 {
        self.read().budget_usd
    }

    fn set_budget_usd(&self, budget_usd: f64) -> Result<()> {
        let mut settings = self.read();
        settings.budget_usd = budget_usd;
        self.write(&settings)
    }

    fn set_tools_allowlist(&self, allowlist: &str) -> Result<()> {
        let mut settings = self.read();
        allowlist
            .trim()
            .to_owned()
            .clone_into(&mut settings.tools_allowlist);
        self.write(&settings)
    }

    fn my_name(&self) -> String {
        self.read().my_name
    }

    fn set_my_name(&self, name: &str) -> Result<()> {
        let mut settings = self.read();
        name.trim().to_owned().clone_into(&mut settings.my_name);
        self.write(&settings)
    }

    fn assistant_name(&self) -> String {
        let name = self.read().assistant_name;
        if name.is_empty() {
            "AI".to_owned()
        } else {
            name
        }
    }

    fn set_assistant_name(&self, name: &str) -> Result<()> {
        let mut settings = self.read();
        name.trim()
            .to_owned()
            .clone_into(&mut settings.assistant_name);
        self.write(&settings)
    }

    fn dark_theme(&self) -> bool {
        self.read().dark_theme
    }

    fn set_dark_theme(&self, dark: bool) -> Result<()> {
        let mut settings = self.read();
        settings.dark_theme = dark;
        self.write(&settings)
    }

    fn voice_enabled(&self) -> bool {
        self.read().voice_enabled
    }

    fn set_voice_enabled(&self, on: bool) -> Result<()> {
        let mut settings = self.read();
        settings.voice_enabled = on;
        self.write(&settings)
    }

    fn voice_service(&self) -> String {
        self.read().voice_service
    }

    fn set_voice_service(&self, service: &str) -> Result<()> {
        let mut settings = self.read();
        service.clone_into(&mut settings.voice_service);
        self.write(&settings)
    }

    fn voice_account(&self) -> String {
        self.read().voice_account
    }

    fn set_voice_account(&self, account: &str) -> Result<()> {
        let mut settings = self.read();
        account.clone_into(&mut settings.voice_account);
        self.write(&settings)
    }

    fn voice_base_url(&self) -> String {
        self.read().voice_base_url
    }

    fn set_voice_base_url(&self, url: &str) -> Result<()> {
        let mut settings = self.read();
        url.clone_into(&mut settings.voice_base_url);
        self.write(&settings)
    }

    fn voice_model(&self) -> String {
        self.read().voice_model
    }

    fn set_voice_model(&self, model: &str) -> Result<()> {
        let mut settings = self.read();
        model.clone_into(&mut settings.voice_model);
        self.write(&settings)
    }

    fn voice_timbre(&self) -> String {
        self.read().voice_timbre
    }

    fn set_voice_timbre(&self, timbre: &str) -> Result<()> {
        let mut settings = self.read();
        timbre.clone_into(&mut settings.voice_timbre);
        self.write(&settings)
    }

    fn voice_protocol(&self) -> String {
        self.read().voice_protocol
    }

    fn set_voice_protocol(&self, protocol: &str) -> Result<()> {
        let mut settings = self.read();
        protocol.clone_into(&mut settings.voice_protocol);
        self.write(&settings)
    }

    fn voice_api_key(&self) -> String {
        self.read().voice_api_key
    }

    fn set_voice_api_key(&self, key: &str) -> Result<()> {
        let mut settings = self.read();
        key.clone_into(&mut settings.voice_api_key);
        self.write(&settings)
    }

    fn theme_pack(&self) -> String {
        self.read().theme_pack
    }

    fn set_theme_pack(&self, id: &str) -> Result<()> {
        let mut settings = self.read();
        id.trim().to_owned().clone_into(&mut settings.theme_pack);
        self.write(&settings)
    }

    fn pet_pack(&self) -> String {
        self.read().pet_pack
    }

    fn set_pet_pack(&self, id: &str) -> Result<()> {
        let mut settings = self.read();
        id.trim().to_owned().clone_into(&mut settings.pet_pack);
        self.write(&settings)
    }

    fn sound_enabled(&self) -> bool {
        self.read().sound_enabled
    }

    fn set_sound_enabled(&self, enabled: bool) -> Result<()> {
        let mut settings = self.read();
        settings.sound_enabled = enabled;
        self.write(&settings)
    }

    fn model_meta(&self) -> String {
        self.read().model_meta
    }

    fn set_model_meta(&self, meta: &str) -> Result<()> {
        let mut settings = self.read();
        meta.clone_into(&mut settings.model_meta);
        self.write(&settings)
    }

    fn kernel_paths(&self) -> String {
        self.read().kernel_paths
    }

    fn set_kernel_paths(&self, paths: &str) -> Result<()> {
        let mut settings = self.read();
        paths.clone_into(&mut settings.kernel_paths);
        self.write(&settings)
    }

    fn pet_position(&self) -> String {
        self.read().pet_position
    }

    fn set_pet_position(&self, position: &str) -> Result<()> {
        let mut settings = self.read();
        position.clone_into(&mut settings.pet_position);
        self.write(&settings)
    }

    fn pet_visible(&self) -> bool {
        self.read().pet_visible
    }

    fn set_pet_visible(&self, visible: bool) -> Result<()> {
        let mut settings = self.read();
        settings.pet_visible = visible;
        self.write(&settings)
    }

    fn shortcuts_config(&self) -> String {
        self.read().shortcuts_config
    }

    fn set_shortcuts_config(&self, config: &str) -> Result<()> {
        let mut settings = self.read();
        config.clone_into(&mut settings.shortcuts_config);
        self.write(&settings)
    }
}

#[test]
fn language_round_trips() {
    let dir = std::env::temp_dir().join(format!("ah-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = TomlSettingsStore::new(dir.join("settings.toml"));
    assert_eq!(store.language(), ""); // empty = follow system
    store.set_language("en").unwrap();
    assert_eq!(store.language(), "en");
    assert_eq!(store.tools_allowlist(), "");
    store.set_tools_allowlist("read,edit").unwrap();
    assert_eq!(store.tools_allowlist(), "read,edit");
    assert!(!store.dark_theme(), "light theme is the default");
    store.set_dark_theme(false).unwrap();
    assert!(!store.dark_theme());
    store.set_my_name("我").unwrap();
    assert_eq!(store.my_name(), "我");
    assert_eq!(store.assistant_name(), "Pi");
    assert_eq!(store.last_project(), "");
    store.set_last_project("/tmp/demo").unwrap();
    assert_eq!(store.last_project(), "/tmp/demo");
    let _ = std::fs::remove_dir_all(&dir);
}
