//! Per-kernel configuration the generic CLIs keep in their own files: MCP
//! servers and subagent definitions.
//!
//! Only the kernels whose formats are known are wired (`mcp_config`,
//! `agents_dir`); the others keep the trait defaults, which report the
//! feature as unsupported instead of pretending to write a config.

use std::path::{Path, PathBuf};

use ah_domain::{AgentDef, Error, McpServer, Result, ScannedMcp, parse_agent_markdown};

/// How a kernel's MCP configuration file is formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpFlavor {
    /// JSON object with an `mcpServers` map (`claude.json`, `settings.json`).
    Json,
    /// TOML table (`config.toml` → `[mcp_servers.<name>]`).
    Toml,
}

/// Where a kernel keeps its MCP servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpConfig {
    /// Home-relative path of the file.
    pub file: &'static str,
    /// Key holding the server map.
    pub key: &'static str,
    pub flavor: McpFlavor,
}

/// MCP configuration of `id`, when its format is known.
#[must_use]
pub fn mcp_config(id: &str) -> Option<McpConfig> {
    match id {
        "claude-code" => Some(McpConfig {
            file: "~/.claude.json",
            key: "mcpServers",
            flavor: McpFlavor::Json,
        }),
        "gemini-cli" => Some(McpConfig {
            file: "~/.gemini/settings.json",
            key: "mcpServers",
            flavor: McpFlavor::Json,
        }),
        "codex" => Some(McpConfig {
            file: "~/.codex/config.toml",
            key: "mcp_servers",
            flavor: McpFlavor::Toml,
        }),
        _ => None,
    }
}

/// Project-scoped MCP file of `id` (Claude Code reads `.mcp.json` from the
/// project root). `None` means the kernel has no project scope.
#[must_use]
pub fn project_mcp_file(id: &str) -> Option<&'static str> {
    match id {
        "claude-code" => Some(".mcp.json"),
        _ => None,
    }
}

/// Directory (home-relative) holding `*.md` subagent definitions.
#[must_use]
pub fn agents_dir(id: &str) -> Option<&'static str> {
    match id {
        "claude-code" => Some("~/.claude/agents"),
        _ => None,
    }
}

/// Reads the MCP servers of one file.
pub fn read_servers(path: &Path, config: &McpConfig) -> Result<Vec<McpServer>> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Storage(format!("{} is not UTF-8", path.display())))?;
    let root: serde_json::Value = match config.flavor {
        McpFlavor::Json => serde_json::from_str(&text)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?,
        McpFlavor::Toml => {
            let table: toml::Table = toml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            serde_json::to_value(table)
                .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))?
        }
    };
    let Some(map) = root.get(config.key).and_then(serde_json::Value::as_object) else {
        return Ok(Vec::new());
    };
    Ok(map
        .iter()
        .map(|(name, entry)| McpServer {
            name: name.clone(),
            command: entry
                .get("command")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            args: entry
                .get("args")
                .and_then(serde_json::Value::as_array)
                .map_or_else(Vec::new, |args| {
                    args.iter()
                        .filter_map(|arg| arg.as_str().map(str::to_owned))
                        .collect()
                }),
            url: entry
                .get("url")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        })
        .collect())
}

/// Adds or replaces one server, preserving every other key in the file.
pub fn write_server(path: &Path, config: &McpConfig, server: &McpServer) -> Result<()> {
    server.validate().map_err(Error::InvalidProfile)?;
    let mut root = read_root(path, config)?;
    // Omit absent fields: TOML has no `null`, and both formats are happier
    // without empty noise.
    let mut entry = serde_json::Map::new();
    if let Some(command) = &server.command {
        entry.insert("command".into(), serde_json::json!(command));
    }
    if !server.args.is_empty() {
        entry.insert("args".into(), serde_json::json!(server.args));
    }
    if let Some(url) = &server.url {
        entry.insert("url".into(), serde_json::json!(url));
    }
    let entry = serde_json::Value::Object(entry);
    let map = root
        .as_object_mut()
        .ok_or_else(|| Error::InvalidProfile(format!("{}: expected an object", path.display())))?
        .entry(config.key.to_owned())
        .or_insert_with(|| serde_json::json!({}));
    let map = map.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!(
            "{}: `{}` is not a table",
            path.display(),
            config.key
        ))
    })?;
    map.insert(server.name.clone(), entry);
    write_root(path, config, &root)
}

/// Removes one server; unknown names are a no-op.
pub fn remove_server(path: &Path, config: &McpConfig, name: &str) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut root = read_root(path, config)?;
    if let Some(map) = root
        .get_mut(config.key)
        .and_then(serde_json::Value::as_object_mut)
    {
        map.remove(name);
    }
    write_root(path, config, &root)
}

/// Reads the file as a JSON value (empty object when missing).
fn read_root(path: &Path, config: &McpConfig) -> Result<serde_json::Value> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(serde_json::json!({}));
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Storage(format!("{} is not UTF-8", path.display())))?;
    match config.flavor {
        McpFlavor::Json => serde_json::from_str(&text)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display()))),
        McpFlavor::Toml => {
            let table: toml::Table = toml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            serde_json::to_value(table)
                .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))
        }
    }
}

/// Writes the root back in the file's own format (atomic + backup).
fn write_root(path: &Path, config: &McpConfig, root: &serde_json::Value) -> Result<()> {
    let text = match config.flavor {
        McpFlavor::Json => serde_json::to_string_pretty(root)
            .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?,
        McpFlavor::Toml => {
            let table: toml::Table = serde_json::from_value(root.clone())
                .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))?;
            toml::to_string_pretty(&table)
                .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
        }
    };
    ah_infra::atomic_write_with_backup(path, text.as_bytes()).map_err(|e| read_io(&e))
}

/// MCP servers configured by other tools on this machine (the import
/// dialog's scan): the same sources the Pi adapter scans, plus the CLIs whose
/// configs this module can read.
#[must_use]
pub fn scan_external_mcp() -> Vec<ScannedMcp> {
    let Some(home) = ah_infra::home_dir() else {
        return Vec::new();
    };
    scan_external_mcp_from(&home)
}

/// The injectable core of [`scan_external_mcp`]: every candidate that exists
/// and parses contributes its servers, first tool wins on name clashes.
#[must_use]
pub fn scan_external_mcp_from(home: &Path) -> Vec<ScannedMcp> {
    #[cfg(target_os = "macos")]
    let app_support = home.join("Library").join("Application Support");
    #[cfg(not(target_os = "macos"))]
    let app_support = home.join(".config");
    let json = McpFlavor::Json;
    let candidates: Vec<(String, PathBuf, &'static str, McpFlavor)> = vec![
        (
            "Claude Desktop".to_owned(),
            app_support
                .join("Claude")
                .join("claude_desktop_config.json"),
            "mcpServers",
            json,
        ),
        (
            "Cursor".to_owned(),
            home.join(".cursor").join("mcp.json"),
            "mcpServers",
            json,
        ),
        (
            "Windsurf".to_owned(),
            home.join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
            "mcpServers",
            json,
        ),
        (
            "VS Code".to_owned(),
            app_support.join("Code").join("User").join("mcp.json"),
            "servers",
            json,
        ),
        (
            "Pi".to_owned(),
            home.join(".pi").join("agent").join("mcp.json"),
            "mcpServers",
            json,
        ),
        (
            "Claude Code".to_owned(),
            home.join(".claude.json"),
            "mcpServers",
            json,
        ),
        (
            "Codex".to_owned(),
            home.join(".codex").join("config.toml"),
            "mcp_servers",
            McpFlavor::Toml,
        ),
        (
            "Gemini CLI".to_owned(),
            home.join(".gemini").join("settings.json"),
            "mcpServers",
            json,
        ),
    ];
    let mut found: Vec<ScannedMcp> = Vec::new();
    for (label, path, key, flavor) in candidates {
        let config = McpConfig {
            file: "",
            key,
            flavor,
        };
        for server in read_servers(&path, &config).unwrap_or_default() {
            if found.iter().any(|s| s.server.name == server.name) {
                continue;
            }
            found.push(ScannedMcp {
                source: label.clone(),
                server,
            });
        }
    }
    found
}

/// Reads a kernel's primary config file as a JSON value (TOML files are
/// converted; a missing file reads as `{}`).
pub fn read_settings(path: &Path) -> Result<serde_json::Value> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(serde_json::json!({}));
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Storage(format!("{} is not UTF-8", path.display())))?;
    if is_toml(path) {
        let table: toml::Table = toml::from_str(&text)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
        serde_json::to_value(table)
            .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))
    } else {
        serde_json::from_str(&text)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))
    }
}

/// Writes one dot-path key (`a.b.c` creates nested objects) into a kernel's
/// config file, preserving everything else (atomic + backup).
pub fn write_setting(path: &Path, key: &str, value: &serde_json::Value) -> Result<()> {
    if key.trim().is_empty() {
        return Err(Error::InvalidProfile("setting key is required".into()));
    }
    let mut root = read_settings(path)?;
    let mut node = &mut root;
    for segment in key.split('.') {
        let Some(map) = node.as_object_mut() else {
            return Err(Error::InvalidProfile(format!(
                "{}: `{}` is not an object",
                path.display(),
                key
            )));
        };
        node = map
            .entry(segment.to_owned())
            .or_insert_with(|| serde_json::json!({}));
    }
    *node = value.clone();
    let text = if is_toml(path) {
        let table: toml::Table = serde_json::from_value(root)
            .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))?;
        toml::to_string_pretty(&table)
            .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
    } else {
        serde_json::to_string_pretty(&root)
            .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
    };
    ah_infra::atomic_write_with_backup(path, text.as_bytes()).map_err(|e| read_io(&e))
}

/// Removes one dot-path key from a kernel's config file (no-op when absent).
pub fn remove_setting(path: &Path, key: &str) -> Result<()> {
    if !path.exists() || key.trim().is_empty() {
        return Ok(());
    }
    let mut root = read_settings(path)?;
    let segments: Vec<&str> = key.split('.').collect();
    let Some((last, parents)) = segments.split_last() else {
        return Ok(());
    };
    let mut node = &mut root;
    for segment in parents {
        let Some(next) = node.get_mut(*segment) else {
            return Ok(());
        };
        node = next;
    }
    if let Some(map) = node.as_object_mut() {
        map.remove(*last);
    }
    let text = if is_toml(path) {
        let table: toml::Table = serde_json::from_value(root)
            .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))?;
        toml::to_string_pretty(&table)
            .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
    } else {
        serde_json::to_string_pretty(&root)
            .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
    };
    ah_infra::atomic_write_with_backup(path, text.as_bytes()).map_err(|e| read_io(&e))
}

/// Whether a config file is TOML (by extension).
fn is_toml(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "toml")
}

/// Subagent definitions of one agent directory (`*.md` with frontmatter).
pub fn read_agent_defs(dir: &Path) -> Vec<AgentDef> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut defs: Vec<AgentDef> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .filter_map(|path| {
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            let contents = std::fs::read_to_string(&path).ok()?;
            Some(parse_agent_markdown(&stem, &contents))
        })
        .collect();
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    defs
}

/// Writes one subagent definition (`<name>.md`, atomic + backup).
pub fn write_agent_def(dir: &Path, def: &AgentDef) -> Result<()> {
    def.validate().map_err(Error::InvalidProfile)?;
    std::fs::create_dir_all(dir).map_err(|e| read_io(&e))?;
    let path: PathBuf = dir.join(format!("{}.md", def.name.trim()));
    ah_infra::atomic_write_with_backup(&path, def.to_markdown().as_bytes()).map_err(|e| read_io(&e))
}

/// Deletes one subagent definition; unknown names are a no-op.
pub fn delete_agent_def(dir: &Path, name: &str) -> Result<()> {
    let path = dir.join(format!("{}.md", name.trim()));
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(read_io(&e)),
    }
}

fn read_io(e: &std::io::Error) -> Error {
    Error::Storage(format!("io: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-generic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn known_kernels_expose_their_formats() {
        assert!(mcp_config("claude-code").is_some());
        assert!(mcp_config("codex").is_some());
        assert!(mcp_config("gemini-cli").is_some());
        assert!(mcp_config("kimi-code").is_none());
        assert_eq!(project_mcp_file("claude-code"), Some(".mcp.json"));
        assert_eq!(project_mcp_file("codex"), None);
        assert_eq!(agents_dir("claude-code"), Some("~/.claude/agents"));
        assert_eq!(agents_dir("codex"), None);
    }

    #[test]
    fn json_servers_round_trip_and_keep_other_keys() {
        let dir = temp("json");
        let path = dir.join("claude.json");
        std::fs::write(&path, r#"{"theme":"dark","mcpServers":{}}"#).expect("seed");
        let config = mcp_config("claude-code").expect("config");
        write_server(
            &path,
            &config,
            &McpServer {
                name: "fs".into(),
                command: Some("npx".into()),
                args: vec![
                    "-y".into(),
                    "@modelcontextprotocol/server-filesystem".into(),
                ],
                url: None,
            },
        )
        .expect("write");
        let servers = read_servers(&path, &config).expect("read");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "fs");
        assert_eq!(servers[0].command.as_deref(), Some("npx"));
        assert_eq!(servers[0].args.len(), 2);
        // Unrelated keys survive.
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        assert_eq!(raw["theme"], "dark");
        remove_server(&path, &config, "fs").expect("remove");
        assert_eq!(read_servers(&path, &config).expect("read").len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toml_servers_round_trip_and_keep_other_keys() {
        let dir = temp("toml");
        let path = dir.join("config.toml");
        std::fs::write(&path, "model = \"gpt-5\"\n[mcp_servers]\n").expect("seed");
        let config = mcp_config("codex").expect("config");
        write_server(
            &path,
            &config,
            &McpServer {
                name: "web".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://example.test/mcp".into()),
            },
        )
        .expect("write");
        let servers = read_servers(&path, &config).expect("read");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].url.as_deref(), Some("https://example.test/mcp"));
        let raw = std::fs::read_to_string(&path).expect("read");
        assert!(raw.contains("gpt-5"), "{raw}");
        remove_server(&path, &config, "web").expect("remove");
        assert_eq!(read_servers(&path, &config).expect("read").len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_mcp_scan_reads_other_tools_and_dedupes() {
        let home = temp("scan");
        #[cfg(target_os = "macos")]
        let claude_dir = home.join("Library/Application Support/Claude");
        #[cfg(not(target_os = "macos"))]
        let claude_dir = home.join(".config/Claude");
        std::fs::create_dir_all(&claude_dir).expect("dir");
        std::fs::write(
            claude_dir.join("claude_desktop_config.json"),
            r#"{"mcpServers":{"fs":{"command":"npx","args":["-y","fs"]}}}"#,
        )
        .expect("seed");
        // The same name in a second tool is reported once (first tool wins).
        std::fs::create_dir_all(home.join(".cursor")).expect("dir");
        std::fs::write(
            home.join(".cursor/mcp.json"),
            r#"{"mcpServers":{"fs":{"command":"other"},"web":{"url":"https://x.test"}}}"#,
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".codex")).expect("dir");
        std::fs::write(
            home.join(".codex/config.toml"),
            "[mcp_servers.toml_server]\ncommand = \"codex-mcp\"\n",
        )
        .expect("seed");

        let found = scan_external_mcp_from(&home);
        let names: Vec<&str> = found.iter().map(|s| s.server.name.as_str()).collect();
        assert!(names.contains(&"fs"));
        assert!(names.contains(&"web"));
        assert!(names.contains(&"toml_server"));
        assert_eq!(names.iter().filter(|n| **n == "fs").count(), 1, "deduped");
        let fs = found.iter().find(|s| s.server.name == "fs").expect("fs");
        assert_eq!(fs.source, "Claude Desktop");
        let toml_server = found
            .iter()
            .find(|s| s.server.name == "toml_server")
            .expect("toml server");
        assert_eq!(toml_server.source, "Codex");
        assert_eq!(toml_server.server.command.as_deref(), Some("codex-mcp"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn native_settings_read_and_write_round_trip() {
        let dir = temp("settings");
        let json = dir.join("settings.json");
        std::fs::write(&json, r#"{"theme":"dark","model":"opus"}"#).expect("seed");
        assert_eq!(read_settings(&json).expect("read")["theme"], "dark");
        // A nested dot path is created and everything else survives.
        write_setting(
            &json,
            "permissions.allow",
            &serde_json::json!(["Bash", "Read"]),
        )
        .expect("write");
        let back = read_settings(&json).expect("read");
        assert_eq!(back["permissions"]["allow"][0], "Bash");
        assert_eq!(back["model"], "opus");
        // Missing files read as an empty object.
        assert_eq!(
            read_settings(&dir.join("missing.json")).expect("read"),
            serde_json::json!({})
        );

        // TOML keeps the other keys too.
        let toml_path = dir.join("config.toml");
        std::fs::write(&toml_path, "model = \"gpt-5\"\n").expect("seed");
        write_setting(&toml_path, "approval_mode", &serde_json::json!("auto")).expect("write");
        let back = read_settings(&toml_path).expect("read");
        assert_eq!(back["approval_mode"], "auto");
        assert_eq!(back["model"], "gpt-5");
        // An empty key is rejected before touching the file.
        assert!(write_setting(&json, "  ", &serde_json::json!(1)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agent_defs_round_trip() {
        let dir = temp("agents");
        write_agent_def(
            &dir,
            &AgentDef {
                name: "reviewer".into(),
                description: "review changes".into(),
                body: "Review the diff.".into(),
            },
        )
        .expect("write");
        let defs = read_agent_defs(&dir);
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].name, "reviewer");
        assert_eq!(defs[0].description, "review changes");
        assert!(defs[0].body.contains("Review the diff."));
        delete_agent_def(&dir, "reviewer").expect("delete");
        assert_eq!(read_agent_defs(&dir).len(), 0);
        // Deleting an unknown definition is a no-op.
        delete_agent_def(&dir, "nope").expect("no-op");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
