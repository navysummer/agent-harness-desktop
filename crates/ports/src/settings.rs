//! UI preferences port (M5 i18n): currently the language choice.

use ah_domain::Result;

pub trait UiSettingsStore: Send + Sync {
    /// BCP-47-ish language tag; `"zh"` is the default.
    fn language(&self) -> String;
    fn set_language(&self, language: &str) -> Result<()>;
}
