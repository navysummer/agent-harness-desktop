//! Voice (实时语音) configuration.
//!
//! The schema mirrors pi-harness's voice settings: one **adapter** (which AI
//! voice service to talk to), an optional **protocol** (`realtime-ga` /
//! `realtime-compat-v1`, `OpenAI Realtime` only), an endpoint, a model, a voice
//! (音色) and an optional service account. Everything here is pure data and
//! validation so the UI and the persistence layer agree on what a valid
//! configuration is.

use serde::{Deserialize, Serialize};

/// One selectable voice adapter (AI voice service).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceAdapter {
    pub id: &'static str,
    pub label: &'static str,
    /// Default endpoint when the user has not typed one.
    pub default_endpoint: &'static str,
    /// Default model when the user has not typed one.
    pub default_model: &'static str,
    /// Default voice (音色) when the user has not typed one.
    pub default_voice: &'static str,
    /// Whether this adapter needs the `OpenAI Realtime` `profile` field.
    pub needs_profile: bool,
}

/// The adapters pi-harness exposes, in UI order.
pub const VOICE_ADAPTERS: &[VoiceAdapter] = &[
    VoiceAdapter {
        id: "openai-realtime",
        label: "OpenAI Realtime",
        default_endpoint: "https://api.openai.com/v1",
        default_model: "gpt-realtime",
        default_voice: "marin",
        needs_profile: true,
    },
    VoiceAdapter {
        id: "gemini-live",
        label: "Gemini Live",
        default_endpoint: "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent",
        default_model: "gemini-3.8-live",
        default_voice: "Kore",
        needs_profile: false,
    },
    VoiceAdapter {
        id: "codex-live",
        label: "Codex Live",
        default_endpoint: "",
        default_model: "",
        default_voice: "",
        needs_profile: false,
    },
    VoiceAdapter {
        id: "doubao-realtime",
        label: "Doubao Realtime",
        default_endpoint: "https://openspeech.bytedance.com/api/v3",
        default_model: "1.3.0.0",
        default_voice: "zh_female_vv_jupiter_bigtts",
        needs_profile: false,
    },
];

/// One selectable `OpenAI Realtime` protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceProfile {
    pub id: &'static str,
    pub label: &'static str,
}

/// The two `OpenAI Realtime` protocols pi-harness supports.
pub const VOICE_PROFILES: &[VoiceProfile] = &[
    VoiceProfile {
        id: "realtime-ga",
        label: "Realtime GA",
    },
    VoiceProfile {
        id: "realtime-compat-v1",
        label: "Realtime Compat v1",
    },
];

/// Looks up an adapter by id.
#[must_use]
pub fn voice_adapter(id: &str) -> Option<&'static VoiceAdapter> {
    VOICE_ADAPTERS.iter().find(|adapter| adapter.id == id)
}

/// Looks up a protocol by id.
#[must_use]
pub fn voice_profile(id: &str) -> Option<&'static VoiceProfile> {
    VOICE_PROFILES.iter().find(|profile| profile.id == id)
}

/// The voice configuration persisted in `settings.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSettings {
    pub enabled: bool,
    /// Adapter id; empty means `openai-realtime` (pi-harness's default).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub adapter: String,
    /// Service account reference (optional).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_key: String,
    /// API base URL; empty means the adapter's default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub endpoint: String,
    /// Model id; empty means the adapter's default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Voice (音色); empty means the adapter's default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub voice: String,
    /// `OpenAI Realtime` protocol; empty when not applicable.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub profile: String,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            adapter: "openai-realtime".to_owned(),
            provider_key: String::new(),
            endpoint: String::new(),
            model: String::new(),
            voice: String::new(),
            profile: "realtime-ga".to_owned(),
        }
    }
}

impl VoiceSettings {
    /// The adapter this configuration targets (unknown/empty ids fall back
    /// to `openai-realtime`, matching pi-harness's default).
    #[must_use]
    pub fn adapter(&self) -> &'static VoiceAdapter {
        voice_adapter(&self.adapter)
            .or_else(|| voice_adapter("openai-realtime"))
            .expect("openai-realtime is a built-in adapter")
    }

    /// Endpoint actually used (falls back to the adapter's default).
    #[must_use]
    pub fn resolved_endpoint(&self) -> &str {
        if self.endpoint.trim().is_empty() {
            self.adapter().default_endpoint
        } else {
            self.endpoint.trim()
        }
    }

    /// Model actually used (falls back to the adapter's default).
    #[must_use]
    pub fn resolved_model(&self) -> &str {
        if self.model.trim().is_empty() {
            self.adapter().default_model
        } else {
            self.model.trim()
        }
    }

    /// Voice (音色) actually used (falls back to the adapter's default).
    #[must_use]
    pub fn resolved_voice(&self) -> &str {
        if self.voice.trim().is_empty() {
            self.adapter().default_voice
        } else {
            self.voice.trim()
        }
    }

    /// Sample rate the adapter's realtime protocol expects: 24 kHz for
    /// `OpenAI Realtime`, 16 kHz for Gemini Live and Doubao (pi-harness
    /// downsamples for those two).
    #[must_use]
    pub fn pcm_rate(&self) -> u32 {
        if matches!(self.adapter().id, "gemini-live" | "doubao-realtime") {
            16_000
        } else {
            24_000
        }
    }

    /// Validates the configuration the way pi-harness does: an unknown
    /// adapter or protocol is rejected, the protocol only applies to
    /// `OpenAI Realtime` (and is required for it).
    pub fn validate(&self) -> Result<(), String> {
        let adapter = self.adapter();
        if !self.adapter.trim().is_empty() && voice_adapter(self.adapter.trim()).is_none() {
            return Err(format!("unknown voice adapter `{}`", self.adapter));
        }
        let profile = self.profile.trim();
        if !profile.is_empty() && voice_profile(profile).is_none() {
            return Err(format!("unknown voice protocol `{profile}`"));
        }
        if adapter.needs_profile {
            if profile.is_empty() {
                return Err("choose a protocol for OpenAI Realtime".into());
            }
        } else if !profile.is_empty() && adapter.id != "codex-live" {
            return Err("the protocol field applies to OpenAI Realtime only".into());
        }
        if self.enabled && self.resolved_endpoint().trim().is_empty() {
            return Err("a voice endpoint is required when voice is enabled".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapters_and_profiles_match_pi_harness() {
        let ids: Vec<&str> = VOICE_ADAPTERS.iter().map(|a| a.id).collect();
        assert_eq!(
            ids,
            vec![
                "openai-realtime",
                "gemini-live",
                "codex-live",
                "doubao-realtime"
            ]
        );
        let profiles: Vec<&str> = VOICE_PROFILES.iter().map(|p| p.id).collect();
        assert_eq!(profiles, vec!["realtime-ga", "realtime-compat-v1"]);
        assert_eq!(
            voice_adapter("openai-realtime").map(|a| (a.default_model, a.default_voice)),
            Some(("gpt-realtime", "marin"))
        );
        assert_eq!(
            voice_adapter("openai-realtime").map(|a| a.default_endpoint),
            Some("https://api.openai.com/v1")
        );
        assert_eq!(
            voice_adapter("doubao-realtime").map(|a| a.default_endpoint),
            Some("https://openspeech.bytedance.com/api/v3")
        );
        assert!(voice_adapter("nope").is_none());
        assert!(voice_profile("realtime-ga").is_some());
    }

    #[test]
    fn defaults_fill_in_when_fields_are_empty() {
        let settings = VoiceSettings::default();
        assert_eq!(settings.adapter().id, "openai-realtime");
        assert_eq!(settings.resolved_endpoint(), "https://api.openai.com/v1");
        assert_eq!(settings.resolved_model(), "gpt-realtime");
        assert_eq!(settings.resolved_voice(), "marin");
        let gemini = VoiceSettings {
            adapter: "gemini-live".into(),
            ..VoiceSettings::default()
        };
        assert_eq!(
            gemini.resolved_endpoint(),
            "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent"
        );
        // Explicit values win over the defaults.
        let custom = VoiceSettings {
            endpoint: " https://proxy.example/v1 ".into(),
            ..VoiceSettings::default()
        };
        assert_eq!(custom.resolved_endpoint(), "https://proxy.example/v1");
    }

    #[test]
    fn validation_mirrors_pi_harness_rules() {
        // The protocol applies to OpenAI Realtime only.
        let doubao = VoiceSettings {
            adapter: "doubao-realtime".into(),
            profile: "realtime-ga".into(),
            ..VoiceSettings::default()
        };
        assert!(doubao.validate().is_err());
        let doubao_ok = VoiceSettings {
            adapter: "doubao-realtime".into(),
            profile: String::new(),
            ..VoiceSettings::default()
        };
        assert!(doubao_ok.validate().is_ok());
        // OpenAI Realtime needs a protocol.
        let missing_profile = VoiceSettings {
            profile: String::new(),
            ..VoiceSettings::default()
        };
        assert!(missing_profile.validate().is_err());
        assert!(VoiceSettings::default().validate().is_ok());
        // Unknown adapter / protocol.
        assert!(
            VoiceSettings {
                adapter: "nope".into(),
                ..VoiceSettings::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            VoiceSettings {
                profile: "nope".into(),
                ..VoiceSettings::default()
            }
            .validate()
            .is_err()
        );
        // Enabling voice requires an endpoint (codex-live has no default).
        let codex = VoiceSettings {
            enabled: true,
            adapter: "codex-live".into(),
            profile: String::new(),
            ..VoiceSettings::default()
        };
        assert!(codex.validate().is_err());
    }
}
