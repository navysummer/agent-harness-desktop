//! Per-kernel configuration the generic CLIs keep in their own files: MCP
//! servers and subagent definitions.
//!
//! Only the kernels whose formats are known are wired (`mcp_config`,
//! `agents_dir`); the others keep the trait defaults, which report the
//! feature as unsupported instead of pretending to write a config.

use std::path::{Path, PathBuf};

use ah_domain::{AgentDef, Error, McpServer, Result, parse_agent_markdown};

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
