//! UI preferences port (M5 i18n): currently the language choice.

use ah_domain::Result;

pub trait UiSettingsStore: Send + Sync {
    /// BCP-47-ish language tag; `"zh"` is the default.
    fn language(&self) -> String;
    fn set_language(&self, language: &str) -> Result<()>;

    /// Comma-separated tool allowlist handed to the kernel at session
    /// start (`--tools`); empty means no restriction.
    fn tools_allowlist(&self) -> String {
        String::new()
    }
    fn set_tools_allowlist(&self, _allowlist: &str) -> Result<()> {
        Ok(())
    }

    /// Directories the local remote service may serve (设置 → 远程);
    /// empty means unrestricted.
    fn remote_roots(&self) -> String {
        String::new()
    }
    fn set_remote_roots(&self, _roots: &str) -> Result<()> {
        Ok(())
    }

    /// Directory the app opened in its last run; empty means none.
    fn last_project(&self) -> String {
        String::new()
    }
    fn set_last_project(&self, _dir: &str) -> Result<()> {
        Ok(())
    }

    /// Appearance extras (界面态 defaults, persisted with the app settings).
    fn app_icon(&self) -> u32 {
        0
    }
    fn set_app_icon(&self, _index: u32) -> Result<()> {
        Ok(())
    }
    fn glow_app(&self) -> bool {
        false
    }
    fn set_glow_app(&self, _on: bool) -> Result<()> {
        Ok(())
    }
    fn glow_screen(&self) -> bool {
        false
    }
    fn set_glow_screen(&self, _on: bool) -> Result<()> {
        Ok(())
    }
    fn glow_input(&self) -> bool {
        false
    }
    fn set_glow_input(&self, _on: bool) -> Result<()> {
        Ok(())
    }

    /// Accent palette index for the theme page.
    fn accent_index(&self) -> u32 {
        0
    }
    fn set_accent_index(&self, _index: u32) -> Result<()> {
        Ok(())
    }

    /// Active app theme (pi-harness `APP_THEMES`), e.g. `"dark"` / `"pink"`.
    fn theme(&self) -> String {
        "dark".to_owned()
    }
    fn set_theme(&self, _theme: &str) -> Result<()> {
        Ok(())
    }
    /// Active visual skin id ("none" = 无主题).
    fn skin_id(&self) -> String {
        "none".to_owned()
    }
    fn set_skin_id(&self, _id: &str) -> Result<()> {
        Ok(())
    }

    /// 对比度（0-100），默认 50。
    fn contrast(&self) -> u8 {
        50
    }
    fn set_contrast(&self, _value: u8) -> Result<()> {
        Ok(())
    }

    /// Rail visibility toggles (menu order page).
    fn nav_show_console(&self) -> bool {
        true
    }
    fn set_nav_show_console(&self, _show: bool) -> Result<()> {
        Ok(())
    }
    fn nav_show_models(&self) -> bool {
        true
    }
    fn set_nav_show_models(&self, _show: bool) -> Result<()> {
        Ok(())
    }
    fn nav_show_prompts(&self) -> bool {
        true
    }
    fn set_nav_show_prompts(&self, _show: bool) -> Result<()> {
        Ok(())
    }
    fn nav_show_agents(&self) -> bool {
        true
    }
    fn set_nav_show_agents(&self, _show: bool) -> Result<()> {
        Ok(())
    }

    /// New-session tool preset: `"all"` (no restriction) or `"allowlist"`.
    fn default_tools_preset(&self) -> String {
        "all".to_owned()
    }
    fn set_default_tools_preset(&self, _preset: &str) -> Result<()> {
        Ok(())
    }

    /// Per-session spend ceiling in USD; `0.0` disables the limit.
    fn budget_usd(&self) -> f64 {
        0.0
    }
    fn set_budget_usd(&self, _budget_usd: f64) -> Result<()> {
        Ok(())
    }

    /// Chat profile labels shown in the transcript.
    fn my_name(&self) -> String {
        String::new()
    }
    fn set_my_name(&self, _name: &str) -> Result<()> {
        Ok(())
    }
    fn assistant_name(&self) -> String {
        String::new()
    }
    fn set_assistant_name(&self, _name: &str) -> Result<()> {
        Ok(())
    }

    /// Dark theme preference (light is the default).
    fn dark_theme(&self) -> bool {
        false
    }
    fn set_dark_theme(&self, _dark: bool) -> Result<()> {
        Ok(())
    }

    /// Realtime voice settings (settings > 实时语音), all kernel-agnostic.
    fn voice_enabled(&self) -> bool {
        false
    }
    fn set_voice_enabled(&self, _on: bool) -> Result<()> {
        Ok(())
    }
    fn voice_service(&self) -> String {
        "OpenAI Realtime".to_owned()
    }
    fn set_voice_service(&self, _service: &str) -> Result<()> {
        Ok(())
    }
    fn voice_account(&self) -> String {
        String::new()
    }
    fn set_voice_account(&self, _account: &str) -> Result<()> {
        Ok(())
    }
    fn voice_base_url(&self) -> String {
        String::new()
    }
    fn set_voice_base_url(&self, _url: &str) -> Result<()> {
        Ok(())
    }
    fn voice_model(&self) -> String {
        String::new()
    }
    fn set_voice_model(&self, _model: &str) -> Result<()> {
        Ok(())
    }
    fn voice_timbre(&self) -> String {
        String::new()
    }
    fn set_voice_timbre(&self, _timbre: &str) -> Result<()> {
        Ok(())
    }
    fn voice_protocol(&self) -> String {
        String::new()
    }
    fn set_voice_protocol(&self, _protocol: &str) -> Result<()> {
        Ok(())
    }
    /// Legacy plaintext slot from before keys moved to the keyring. Read
    /// once at startup to migrate, then always written empty.
    fn voice_api_key(&self) -> String {
        String::new()
    }
    fn set_voice_api_key(&self, _key: &str) -> Result<()> {
        Ok(())
    }

    /// Active theme pack id; empty means "first installed pack".
    fn theme_pack(&self) -> String {
        String::new()
    }
    fn set_theme_pack(&self, _id: &str) -> Result<()> {
        Ok(())
    }

    /// Active desktop-pet pack id; empty means no pet.
    fn pet_pack(&self) -> String {
        String::new()
    }
    fn set_pet_pack(&self, _id: &str) -> Result<()> {
        Ok(())
    }

    /// Whether the pet window is shown for the active pack.
    fn pet_visible(&self) -> bool {
        true
    }
    fn set_pet_visible(&self, _visible: bool) -> Result<()> {
        Ok(())
    }

    /// Play a sound when a turn finishes.
    fn sound_enabled(&self) -> bool {
        true
    }
    fn set_sound_enabled(&self, _enabled: bool) -> Result<()> {
        Ok(())
    }

    /// JSON map of `provider/id` -> `{ hidden, updated_at }` for the model
    /// table (visibility toggle + "更新时间" column).
    fn model_meta(&self) -> String {
        String::new()
    }
    fn set_model_meta(&self, _meta: &str) -> Result<()> {
        Ok(())
    }

    /// JSON map of kernel id -> manual executable path (设置 → 手动路径).
    fn kernel_paths(&self) -> String {
        String::new()
    }
    fn set_kernel_paths(&self, _paths: &str) -> Result<()> {
        Ok(())
    }

    /// Last position of the pet window as `"x,y"` (physical pixels); empty
    /// means "let the window manager place it".
    fn pet_position(&self) -> String {
        String::new()
    }
    fn set_pet_position(&self, _position: &str) -> Result<()> {
        Ok(())
    }

    /// JSON map of action -> key combo for the shortcuts page; empty means defaults.
    fn shortcuts_config(&self) -> String {
        String::new()
    }
    fn set_shortcuts_config(&self, _config: &str) -> Result<()> {
        Ok(())
    }
}
