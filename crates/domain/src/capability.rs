//! Per-kernel capability profile.
//!
//! The cockpit adapts to the kernel it is driving: the capability center lists
//! that kernel's official entry and local catalog, and settings only offer the
//! sections the kernel can actually honour (MCP config, subagents, model
//! catalogue, native config writing). The table here is metadata; the live
//! truth still comes from the adapter (`supports_mcp`, `catalog_models`, …).

/// What the app may offer while `id` is the active kernel.
///
/// The capability flags are deliberately flat booleans: they map 1:1 onto the
/// settings sections the UI gates, and grouping them would only add noise.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelCapabilities {
    pub id: String,
    pub display: String,
    /// Official market / portal of this kernel; empty when it has none.
    pub official_market: String,
    /// Docs or repository used by "了解该内核".
    pub docs: String,
    /// Sub-folder of the local catalog that belongs to this kernel.
    pub market_folder: String,
    /// The kernel exposes an MCP configuration the app can edit.
    pub supports_mcp: bool,
    /// The kernel loads subagent definitions the app can edit.
    pub supports_agents: bool,
    /// The kernel can list its model catalogue over a control session.
    pub supports_model_catalog: bool,
    /// Provider switching writes the kernel's own config file.
    pub supports_native_config: bool,
}

impl KernelCapabilities {
    /// Whether the settings sub-page `section` applies to this kernel.
    ///
    /// App-level sections (language, appearance, themes, pets, market,
    /// prompts, workspace) always apply; kernel-level ones depend on the
    /// flags above.
    #[must_use]
    pub fn supports_section(&self, section: &str) -> bool {
        match section {
            "mcp" => self.supports_mcp,
            "agents" => self.supports_agents,
            "models" => self.supports_model_catalog,
            _ => true,
        }
    }

    /// Capability checklist shown on the capability-center page.
    #[must_use]
    pub fn checklist(&self) -> Vec<(&'static str, bool)> {
        vec![
            ("mcp", self.supports_mcp),
            ("agents", self.supports_agents),
            ("models", self.supports_model_catalog),
            ("native_config", self.supports_native_config),
        ]
    }
}

/// Sanitises a kernel id into a directory name (`claude-code` stays as is).
fn folder_for(id: &str) -> String {
    // Non-safe characters collapse into single dashes so hostile ids cannot
    // produce empty path segments (`a/../b` -> `a-b`).
    let mut cleaned = String::new();
    for c in id.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            cleaned.push(c);
        } else if !cleaned.ends_with('-') {
            cleaned.push('-');
        }
    }
    let cleaned = cleaned.trim_matches('-').to_owned();
    if cleaned.is_empty() {
        "unknown".to_owned()
    } else {
        cleaned
    }
}

/// Capability profile of `id`; unknown kernels get the generic profile.
///
/// Official URLs were verified when the table was written (2026-12); they are
/// metadata and may drift, so the UI never hard-fails on them.
#[must_use]
pub fn capabilities_for(id: &str) -> KernelCapabilities {
    let (display, official_market, docs) = match id {
        "pi" => (
            "Pi",
            "https://pi.dev",
            "https://github.com/earendil-works/pi",
        ),
        "claude-code" => (
            "Claude Code",
            "https://docs.claude.com/en/docs/claude-code",
            "https://docs.claude.com/en/docs/claude-code",
        ),
        "codex" => (
            "Codex",
            "https://github.com/openai/codex",
            "https://github.com/openai/codex",
        ),
        "gemini-cli" => (
            "Gemini CLI",
            "https://github.com/google-gemini/gemini-cli",
            "https://github.com/google-gemini/gemini-cli",
        ),
        "grok-build" => ("Grok Build", "https://x.ai", "https://x.ai"),
        "opencode" => ("OpenCode", "https://opencode.ai", "https://opencode.ai"),
        "kimi-code" => (
            "Kimi Code",
            "https://github.com/MoonshotAI/kimi-cli",
            "https://github.com/MoonshotAI/kimi-cli",
        ),
        "minimax-code" => (
            "MiniMax Code",
            "https://www.minimax.io",
            "https://www.minimax.io",
        ),
        "deepseek-harness" => (
            "DeepSeek Harness",
            "https://www.deepseek.com",
            "https://www.deepseek.com",
        ),
        "antigravity" => (
            "Antigravity",
            "https://antigravity.google",
            "https://antigravity.google",
        ),
        "oh-my-pi" => (
            "Oh My Pi",
            "https://github.com/earendil-works/pi",
            "https://github.com/earendil-works/pi",
        ),
        "openclaw" => ("OpenClaw", "", "https://github.com/openclaw/openclaw"),
        "hermes" => ("Hermes", "", "https://github.com/NousResearch/Hermes"),
        "zcode" => ("ZCode", "", ""),
        "stepcode" => ("StepCode", "https://www.stepfun.com", ""),
        other => (other, "", ""),
    };

    // Pi exposes all four kernel-level capabilities. The generic CLI adapters
    // stream events and manage their provider credentials via environment
    // variables (no native config write); MCP and subagent definitions are
    // supported for the kernels whose file formats are known (see
    // `ah_kernel_generic::config`).
    let is_pi = id == "pi";
    let supports_mcp = is_pi
        || matches!(
            id,
            "claude-code"
                | "codex"
                | "gemini-cli"
                | "kimi-code"
                | "opencode"
                | "stepcode"
                | "minimax-code"
                | "hermes"
                | "grok-build"
                | "antigravity"
                | "oh-my-pi"
                | "openclaw"
                | "deepseek-harness"
                | "zcode"
        );
    let supports_agents = is_pi || matches!(id, "claude-code" | "zcode");
    // Every kernel exposes a model catalogue now: the generic adapters read
    // the kernel's own `model` setting instead of a separate registry.
    let supports_model_catalog = true;
    // Provider switching writes the kernel's own config for the kernels whose
    // provider file the app knows (the others receive credentials via env).
    let supports_native_config = is_pi || matches!(id, "claude-code" | "codex" | "gemini-cli");
    KernelCapabilities {
        id: id.to_owned(),
        display: display.to_owned(),
        official_market: official_market.to_owned(),
        docs: docs.to_owned(),
        market_folder: folder_for(id),
        supports_mcp,
        supports_agents,
        supports_model_catalog,
        supports_native_config,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_has_the_full_profile() {
        let caps = capabilities_for("pi");
        assert_eq!(caps.official_market, "https://pi.dev");
        assert_eq!(caps.market_folder, "pi");
        for section in ["mcp", "agents", "models", "providers"] {
            assert!(caps.supports_section(section), "{section} must apply to pi");
        }
        assert!(caps.checklist().iter().all(|(_, ok)| *ok));
    }

    #[test]
    fn generic_kernels_are_limited_to_the_shared_core() {
        // Claude Code: MCP + subagent definitions are wired.
        let claude = capabilities_for("claude-code");
        assert_eq!(claude.display, "Claude Code");
        assert!(claude.supports_mcp);
        assert!(claude.supports_agents);
        assert!(claude.supports_section("mcp"));
        assert!(claude.supports_section("agents"));
        assert!(
            claude.supports_section("themes"),
            "app-level sections always apply"
        );
        assert!(claude.supports_section("providers"));
        assert!(
            claude.supports_section("models"),
            "every kernel has a model catalogue"
        );
        assert!(
            claude.supports_native_config,
            "provider writes ~/.claude/settings.json"
        );

        // Codex / Gemini CLI: MCP plus a native provider file the app writes.
        for id in ["codex", "gemini-cli"] {
            let caps = capabilities_for(id);
            assert!(
                caps.supports_mcp,
                "{id} keeps its MCP servers in a known file"
            );
            assert!(
                caps.supports_native_config,
                "{id} keeps a native provider file the app writes"
            );
            assert!(!caps.supports_agents, "{id} has no agent definitions");
        }
        // Kimi Code / OpenCode / MiniMax Code: MCP only, credentials via env.
        for id in ["kimi-code", "opencode", "minimax-code"] {
            let caps = capabilities_for(id);
            assert!(
                caps.supports_mcp,
                "{id} keeps its MCP servers in a known file"
            );
            assert!(!caps.supports_agents, "{id} has no agent definitions");
            assert!(
                !caps.supports_native_config,
                "{id} receives credentials via env, not a native file"
            );
        }
        // Hermes keeps its MCP servers in YAML (`config.yaml` `mcp_servers`).
        let hermes = capabilities_for("hermes");
        assert!(
            hermes.supports_mcp,
            "hermes keeps its MCP servers in config.yaml"
        );
        assert!(!hermes.supports_agents, "hermes has no agent definitions");
        // Grok Build / Antigravity / Oh My Pi / OpenClaw / DeepSeek Harness
        // keep their MCP servers in known files (TOML `mcp_servers`,
        // `serverUrl` JSON, agent-dir JSON, nested `mcp.servers`, and the
        // active profile's `cordis.patch.yml` loader list respectively).
        for id in [
            "grok-build",
            "antigravity",
            "oh-my-pi",
            "openclaw",
            "deepseek-harness",
        ] {
            let caps = capabilities_for(id);
            assert!(
                caps.supports_mcp,
                "{id} keeps its MCP servers in a known file"
            );
            assert!(!caps.supports_agents, "{id} has no agent definitions");
        }
        // ZCode keeps MCP servers in `~/.zcode/cli/config.json` under
        // `mcp.servers` (entries carry an explicit `type`) and subagent
        // definitions in `~/.zcode/agents/*.md`.
        let zcode = capabilities_for("zcode");
        assert!(
            zcode.supports_mcp,
            "zcode keeps its MCP servers in `mcp.servers`"
        );
        assert!(zcode.supports_agents, "zcode reads `~/.zcode/agents/*.md`");
        assert!(
            zcode.supports_model_catalog,
            "the model setting is read generically"
        );
    }

    #[test]
    fn unknown_kernel_falls_back_and_ids_become_folders() {
        let caps = capabilities_for("weird/../id");
        assert_eq!(caps.market_folder, "weird-id");
        assert_eq!(caps.official_market, "");
        assert_eq!(caps.docs, "");
    }
}
