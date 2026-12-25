//! Provider profiles, cc-switch style: named endpoints that can be switched
//! into a kernel's native config files in one click.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::kernel::KernelId;

/// A named provider configuration for one kernel (e.g. "official", "relay-A").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderProfile {
    pub id: String,
    pub name: String,
    /// API base URL, e.g. `https://api.anthropic.com`.
    pub base_url: String,
    /// Reference into the OS keyring; the secret itself never lives in JSON.
    pub api_key_ref: String,
    /// Non-secret key expression to write verbatim (e.g. `!command` or
    /// `$ENV` forms). Empty when the key lives in the keyring.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub api_key_expr: String,
    /// Model identifier the kernel should use when this profile is active.
    pub model: String,
    /// Free-form notes shown in the provider list.
    pub notes: String,
    /// Whether this profile is the currently active one for its kernel.
    pub active: bool,
    /// Millisecond epoch of the last add/update; drives the 更新时间 column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

impl ProviderProfile {
    /// Validates user-supplied fields at creation/edit time; switching and
    /// persistence assume a profile that passed this check.
    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(Error::InvalidProfile("id must not be empty".into()));
        }
        if self.name.trim().is_empty() {
            return Err(Error::InvalidProfile("name must not be empty".into()));
        }
        if !self.base_url.is_empty()
            && !self.base_url.starts_with("http://")
            && !self.base_url.starts_with("https://")
        {
            return Err(Error::InvalidProfile(format!(
                "base_url must be an http(s) URL, got `{}`",
                self.base_url
            )));
        }
        Ok(())
    }
}

/// The set of profiles persisted for one kernel, plus which one is active.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct KernelProviders {
    pub kernel: String,
    pub profiles: Vec<ProviderProfile>,
}

impl KernelProviders {
    pub fn new(kernel: impl Into<String>) -> Self {
        Self {
            kernel: kernel.into(),
            profiles: Vec::new(),
        }
    }

    /// Defense-in-depth rule: the persisted set must describe the kernel it
    /// is filed under, and every profile must pass validation.
    pub fn validate_for_kernel(&self, kernel: &KernelId) -> Result<()> {
        if self.kernel != kernel.0 {
            return Err(Error::InvalidProfile(format!(
                "provider set declares kernel `{}` but is stored under `{}`",
                self.kernel, kernel
            )));
        }
        let mut ids = std::collections::HashSet::new();
        for p in &self.profiles {
            p.validate()?;
            if !ids.insert(p.id.as_str()) {
                return Err(Error::InvalidProfile(format!(
                    "duplicate profile id `{}`",
                    p.id
                )));
            }
        }
        Ok(())
    }

    pub fn active(&self) -> Option<&ProviderProfile> {
        self.profiles.iter().find(|p| p.active)
    }

    /// Mark `id` as the only active profile (cc-switch "one-click switch").
    ///
    /// Pure rule with unit tests: unknown ids are rejected, activation is
    /// exclusive, and validation of the target profile runs first.
    pub fn activate(&mut self, id: &str) -> Result<()> {
        let target = self
            .profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::UnknownProvider(id.to_string(), self.kernel.clone()))?;
        target.validate()?;
        for p in &mut self.profiles {
            p.active = p.id == id;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::KernelId;

    fn profile(id: &str) -> ProviderProfile {
        ProviderProfile {
            updated_at: None,
            id: id.to_string(),
            name: id.to_string(),
            base_url: "https://api.example.com".into(),
            api_key_ref: format!("keyring:{id}"),
            api_key_expr: String::new(),
            model: "default".into(),
            notes: String::new(),
            active: false,
        }
    }

    #[test]
    fn activate_is_exclusive() {
        let mut set = KernelProviders::new("pi");
        set.profiles = vec![profile("a"), profile("b")];
        set.activate("b").expect("activation must succeed");
        assert_eq!(set.active().map(|p| p.id.as_str()), Some("b"));
        set.activate("a").expect("re-activation must succeed");
        assert_eq!(set.active().map(|p| p.id.as_str()), Some("a"));
        assert_eq!(set.profiles.iter().filter(|p| p.active).count(), 1);
    }

    #[test]
    fn activate_rejects_unknown_id() {
        let mut set = KernelProviders::new("pi");
        set.profiles = vec![profile("a")];
        assert!(matches!(
            set.activate("nope"),
            Err(Error::UnknownProvider(_, _))
        ));
    }

    #[test]
    fn validate_rejects_bad_base_url() {
        let mut p = profile("a");
        p.base_url = "ftp://nope".into();
        assert!(matches!(p.validate(), Err(Error::InvalidProfile(_))));
        p.base_url = String::new();
        assert!(
            p.validate().is_ok(),
            "empty base_url stays allowed (direct connection)"
        );
    }

    #[test]
    fn validate_for_kernel_requires_matching_kernel_name() {
        let set = KernelProviders::new("claude-code");
        assert!(set.validate_for_kernel(&KernelId::new("pi")).is_err());
        assert!(
            set.validate_for_kernel(&KernelId::new("claude-code"))
                .is_ok()
        );
    }

    #[test]
    fn validate_for_kernel_rejects_duplicate_ids() {
        let mut set = KernelProviders::new("pi");
        set.profiles = vec![profile("a"), profile("a")];
        assert!(matches!(
            set.validate_for_kernel(&KernelId::new("pi")),
            Err(Error::InvalidProfile(_))
        ));
    }
}
