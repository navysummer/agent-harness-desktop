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
}
